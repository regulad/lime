//! Tests of lime's own logic, up to the boundaries of its dependencies: the
//! schedule, the configuration, resolved's replies, and every way a Mac can
//! answer the password. The Mac in them is russh's server on the loopback
//! interface, behaving as `main.rs` and README.md's Sources say a real one does.

use std::borrow::Cow;

use russh::{
    MethodSet,
    client::Prompt,
    keys::{Algorithm, PrivateKey},
    server::{self, Auth},
};
use tokio::net::TcpListener;

use super::*;

const PASSWORD: &str = "correct horse battery staple";

fn host_key() -> PrivateKey {
    PrivateKey::random(&mut rand::rng(), Algorithm::Ed25519).unwrap()
}

/// A context for one Mac, `mymac`, pinned to `key`, with its state and its
/// password in `dir`.
fn ctx(dir: &Path, key: &PrivateKey) -> Ctx {
    std::fs::write(dir.join("lime.mymac"), format!("{PASSWORD}\n")).unwrap();
    Ctx {
        macs: Arc::new(vec![Mac {
            name: "mymac".into(),
            unlock_user: "unlocker".into(),
            host_keys: Vec::new(),
            pinned: vec![key.public_key().clone()],
        }]),
        ssh: Arc::new(client::Config::default()),
        state: dir.to_owned(),
        credentials: Some(dir.to_owned()),
        timeout: Duration::from_secs(3),
        heartbeat: 30,
        base_retry: 900,
        max_retry: 3600,
        dry_run: false,
    }
}

// --- the schedule ----------------------------------------------------------------

#[test]
fn a_mac_never_tried_is_due_at_once() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = ctx(dir.path(), &host_key());
    let schedule = load_schedule(&ctx, &ctx.macs[0]);
    assert_eq!((schedule.not_before, schedule.backoff), (0, 900));
}

#[test]
fn only_a_refusal_backs_off_and_only_a_fine_mac_resets_it() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = ctx(dir.path(), &host_key());
    let mac = &ctx.macs[0];
    let mut s = load_schedule(&ctx, mac);

    // Each refusal waits twice as long as the last, up to `max_retry`.
    for (wait, next) in [(900, 1800), (1800, 3600), (3600, 3600)] {
        assert_eq!(reschedule(&ctx, mac, &mut s, Verdict::Refused), wait);
        assert_eq!(s.backoff, next);
    }
    // A fault says nothing about the password: look again soon, keep the backoff.
    assert_eq!(reschedule(&ctx, mac, &mut s, Verdict::Fault), 30);
    assert_eq!(s.backoff, 3600);
    assert_eq!(reschedule(&ctx, mac, &mut s, Verdict::Fine), 30);
    assert_eq!(s.backoff, 900);
}

#[test]
fn the_schedule_outlives_a_restart_but_not_a_dry_run() {
    let dir = tempfile::tempdir().unwrap();
    let mut ctx = ctx(dir.path(), &host_key());

    ctx.dry_run = true;
    let mut s = load_schedule(&ctx, &ctx.macs[0]);
    reschedule(&ctx, &ctx.macs[0], &mut s, Verdict::Refused);
    assert!(!dir.path().join("mymac").exists());

    ctx.dry_run = false;
    reschedule(&ctx, &ctx.macs[0], &mut s, Verdict::Refused);
    let loaded = load_schedule(&ctx, &ctx.macs[0]);
    assert_eq!(
        (loaded.not_before, loaded.backoff),
        (s.not_before, s.backoff)
    );
    assert!(loaded.not_before > now());

    std::fs::write(dir.path().join("mymac"), "not a schedule").unwrap();
    let fresh = load_schedule(&ctx, &ctx.macs[0]);
    assert_eq!((fresh.not_before, fresh.backoff), (0, 900));
}

// --- the configuration -----------------------------------------------------------

/// Loads a configuration of `text`, with `{key}` standing for a host key.
fn load_text(text: &str) -> Result<(Vec<String>, Ctx)> {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("lime.toml");
    let key = host_key().public_key().to_openssh().unwrap();
    std::fs::write(&path, text.replace("{key}", &key)).unwrap();
    load(path.to_str().unwrap(), false)
}

const ONE_MAC: &str = r#"
[[mac]]
name = "mymac"
unlock_user = "unlocker"
host_keys = ["{key}"]
"#;

#[test]
fn the_defaults_are_the_documented_ones() {
    let (interfaces, ctx) = load_text(&format!("interfaces = [\"eth0\"]\n{ONE_MAC}")).unwrap();
    assert_eq!(interfaces, ["eth0"]);
    assert_eq!(
        (ctx.heartbeat, ctx.base_retry, ctx.max_retry),
        (30, 900, 21600)
    );
    assert_eq!(ctx.macs[0].pinned.len(), 1);
}

#[test]
fn the_backoff_cap_is_never_below_its_start() {
    let text = format!("interfaces = [\"eth0\"]\nbase_retry = 600\nmax_retry = 60\n{ONE_MAC}");
    let (_, ctx) = load_text(&text).unwrap();
    assert_eq!((ctx.base_retry, ctx.max_retry), (600, 600));
}

#[test]
fn a_configuration_that_cannot_work_is_refused() {
    let no_key = "[[mac]]\nname = \"mymac\"\nunlock_user = \"u\"\nhost_keys = []\n";
    let bad_key = "[[mac]]\nname = \"mymac\"\nunlock_user = \"u\"\nhost_keys = [\"nonsense\"]\n";
    for (text, why) in [
        (
            format!("interfaces = []\n{ONE_MAC}"),
            "at least one interface",
        ),
        (
            "interfaces = [\"eth0\"]\nmac = []\n".to_owned(),
            "at least one",
        ),
        (
            format!("interfaces = [\"eth0\"]\n{no_key}"),
            "mymac: needs at least one host key",
        ),
        (
            format!("interfaces = [\"eth0\"]\n{bad_key}"),
            "mymac: bad host key",
        ),
        (
            format!("interfaces = [\"eth0\"]\nheartbat = 5\n{ONE_MAC}"),
            "heartbat",
        ),
    ] {
        let error = format!("{:#}", load_text(&text).map(|_| ()).unwrap_err());
        assert!(error.contains(why), "{error}");
    }
}

#[test]
fn a_credential_loses_one_trailing_newline() {
    let dir = tempfile::tempdir().unwrap();
    for (written, read) in [
        ("pw", "pw"),
        ("pw\n", "pw"),
        ("pw\n\n", "pw\n"),
        (" pw ", " pw "),
    ] {
        std::fs::write(dir.path().join("lime.mymac"), written).unwrap();
        assert_eq!(credential(Some(dir.path()), "lime.mymac").unwrap(), read);
    }
    assert!(credential(Some(dir.path()), "lime.other").is_err());
    let unset = credential(None, "lime.mymac").unwrap_err().to_string();
    assert!(unset.contains("$CREDENTIALS_DIRECTORY"), "{unset}");
}

// --- resolved's replies ----------------------------------------------------------

#[test]
fn a_browse_reply_says_what_came_and_went() {
    let reply: Browsed = serde_json::from_str(
        r#"{"browserServiceData":[
            {"updateFlag":"added","family":2,"name":"MacBook-Air","type":"_ssh._tcp","domain":"local","ifindex":2},
            {"updateFlag":"removed","family":2,"name":"Mac-mini","type":"_ssh._tcp","domain":"local","ifindex":2}
        ]}"#,
    )
    .unwrap();
    let [added, removed] = &reply.browser_service_data[..] else {
        panic!("two services");
    };
    assert_eq!(
        (added.name.as_deref(), &added.update_flag),
        (Some("MacBook-Air"), &Update::Added)
    );
    assert_eq!(removed.update_flag, Update::Removed);
}

fn resolved(addresses: &[&[u8]]) -> Resolved {
    let addresses: Vec<_> = addresses
        .iter()
        .map(|a| serde_json::json!({ "ifindex": 2, "address": a }))
        .collect();
    serde_json::from_value(serde_json::json!({
        "services": [{ "port": 22, "hostname": "mac.local", "addresses": addresses }]
    }))
    .unwrap()
}

#[test]
fn ipv4_is_preferred_and_link_local_ipv6_keeps_its_interface() {
    let v6: [u8; 16] = [0xfe, 0x80, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1];
    let v4: [u8; 4] = [10, 0, 0, 5];
    assert_eq!(
        address(&resolved(&[&v6, &v4]), 2).unwrap(),
        "10.0.0.5:22".parse().unwrap()
    );
    let SocketAddr::V6(only_v6) = address(&resolved(&[&v6]), 2).unwrap() else {
        panic!("an IPv6 address");
    };
    assert_eq!((only_v6.scope_id(), only_v6.port()), (2, 22));
    assert!(address(&resolved(&[]), 2).is_err());
    let none: Resolved = serde_json::from_str(r#"{"services":[]}"#).unwrap();
    assert!(address(&none, 2).is_err());
}

// --- unlock detection ------------------------------------------------------------

fn round(instructions: &str, prompts: &[&str]) -> Kbd {
    Kbd::InfoRequest {
        name: String::new(),
        instructions: instructions.to_owned(),
        prompts: prompts
            .iter()
            .map(|p| Prompt {
                prompt: (*p).to_owned(),
                echo: false,
            })
            .collect(),
    }
}

#[test]
fn the_unlock_is_recognized_in_the_round_a_real_mac_sends() {
    let real = "System successfully unlocked.\nYou may now use SSH to authenticate normally.";
    assert!(says_unlocked(&round(real, &[])));
    assert!(says_unlocked(&round("", &[&format!("{real}\nPassword:")])));
    assert!(!says_unlocked(&round("Password:", &[])));
    assert!(!says_unlocked(&Kbd::Success));
}

// --- a Mac answering the password ------------------------------------------------

/// What the fake Mac does with a password.
#[derive(Clone, Copy)]
enum Answer {
    /// Completes the login, as a booted Mac does.
    Accepts,
    Refuses,
    /// Sends `pam_basesystem`'s success text, as at the pre-boot unlock.
    Unlocks,
    /// Sends an empty round first, then the success text.
    EmptyThenUnlocks,
    /// Drops the connection, as a Mac pivoting into macOS may.
    Drops,
    /// Says nothing more, as a Mac pivoting into macOS may.
    Hangs,
    AsksAgain,
    /// Sends PAM's text for a Mac that is making the account wait.
    Delays,
}

struct FakeMac {
    answer: Answer,
    accepts_none: bool,
    /// The passwords received.
    received: Arc<Mutex<Vec<String>>>,
    rounds: usize,
}

fn info(instructions: &'static str, prompt: Option<&'static str>) -> Auth {
    Auth::Partial {
        name: Cow::Borrowed(""),
        instructions: Cow::Borrowed(instructions),
        prompts: prompt
            .map(|p| (Cow::Borrowed(p), false))
            .into_iter()
            .collect(),
    }
}

impl server::Handler for FakeMac {
    type Error = russh::Error;

    async fn auth_none(&mut self, _: &str) -> Result<Auth, Self::Error> {
        Ok(if self.accepts_none {
            Auth::Accept
        } else {
            Auth::reject()
        })
    }

    async fn auth_keyboard_interactive<'a>(
        &'a mut self,
        _: &str,
        _: &str,
        response: Option<server::Response<'a>>,
    ) -> Result<Auth, Self::Error> {
        let Some(response) = response else {
            return Ok(info("", Some("Password:")));
        };
        self.received
            .lock()
            .unwrap()
            .extend(response.map(|r| String::from_utf8_lossy(&r).into_owned()));
        self.rounds += 1;
        Ok(match self.answer {
            Answer::Accepts => Auth::Accept,
            Answer::Refuses => Auth::reject(),
            Answer::Unlocks => info("System successfully unlocked.\n", None),
            Answer::EmptyThenUnlocks if self.rounds == 1 => info("", None),
            Answer::EmptyThenUnlocks => info("System successfully unlocked.\n", None),
            Answer::Drops => return Err(russh::Error::Disconnect),
            Answer::Hangs => std::future::pending().await,
            Answer::AsksAgain => info("", Some("Password:")),
            Answer::Delays => info("Account is temporarily unavailable.", None),
        })
    }
}

/// The methods a Mac offers at the pre-boot unlock, with no drop-in in reach.
const PRE_BOOT: &[MethodKind] = &[
    MethodKind::PublicKey,
    MethodKind::Password,
    MethodKind::KeyboardInteractive,
];
/// The one a booted Mac's drop-in leaves the unlock account.
const BOOTED: &[MethodKind] = &[MethodKind::KeyboardInteractive];

/// Visits a fake Mac that offers `methods` and answers with `answer`: what lime
/// made of it, and the passwords the Mac got.
async fn visit_fake(
    methods: &[MethodKind],
    answer: Answer,
    accepts_none: bool,
    dry_run: bool,
) -> (Result<Outcome>, Vec<String>) {
    let dir = tempfile::tempdir().unwrap();
    let key = host_key();
    let mut ctx = ctx(dir.path(), &key);
    ctx.dry_run = dry_run;

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let config = Arc::new(server::Config {
        methods: MethodSet::from(methods),
        keys: vec![key],
        auth_rejection_time: Duration::ZERO,
        auth_rejection_time_initial: Some(Duration::ZERO),
        ..Default::default()
    });
    let received = Arc::new(Mutex::new(Vec::new()));
    let mac = FakeMac {
        answer,
        accepts_none,
        received: received.clone(),
        rounds: 0,
    };
    tokio::spawn(async move {
        let (socket, _) = listener.accept().await.unwrap();
        if let Ok(session) = server::run_stream(config, socket, mac).await {
            let _ = session.await;
        }
    });

    let unlocked = Arc::new(AtomicBool::new(false));
    let (mut ssh, index) = connect(&ctx, addr, &unlocked)
        .await
        .unwrap()
        .expect("a pinned host key");
    assert_eq!(index, 0);
    let outcome = try_unlock(&mut ssh, &unlocked, &ctx, &ctx.macs[0]).await;
    let received = received.lock().unwrap().clone();
    (outcome, received)
}

#[tokio::test]
async fn every_way_the_pre_boot_unlock_takes_the_password_counts_as_unlocked() {
    for answer in [
        Answer::Unlocks,
        Answer::EmptyThenUnlocks,
        Answer::Drops,
        Answer::Hangs,
    ] {
        let (outcome, received) = visit_fake(PRE_BOOT, answer, false, false).await;
        match outcome {
            Ok(Outcome::Unlocked) => {}
            Ok(_) => panic!("not taken for an unlock"),
            Err(e) => panic!("{e:#}"),
        }
        assert_eq!(received.first().map(String::as_str), Some(PASSWORD));
    }
    // A login that completes is a booted Mac's, whatever it offered.
    let (outcome, _) = visit_fake(PRE_BOOT, Answer::Accepts, false, false).await;
    assert!(matches!(outcome, Ok(Outcome::Booted)));
}

#[tokio::test]
async fn a_booted_mac_that_takes_the_password_is_left_alone() {
    let (outcome, received) = visit_fake(BOOTED, Answer::Accepts, false, false).await;
    assert!(matches!(outcome, Ok(Outcome::Booted)));
    assert_eq!(received, [PASSWORD]);
}

#[tokio::test]
async fn a_refusal_says_why_and_at_which_stage() {
    for (methods, at_boot) in [(PRE_BOOT, false), (BOOTED, true)] {
        for (answer, expected) in [
            (Answer::Refuses, "password refused"),
            (Answer::AsksAgain, "asked for the password again"),
            (Answer::Delays, "temporarily unavailable"),
        ] {
            let (outcome, received) = visit_fake(methods, answer, false, false).await;
            let Ok(Outcome::Refused { why, booted }) = outcome else {
                panic!("not a refusal: {expected}");
            };
            assert!(why.contains(expected), "{why}");
            assert_eq!(booted, at_boot, "{why}");
            // The password is never sent a second time.
            assert_eq!(received, [PASSWORD]);
        }
    }
}

#[tokio::test]
async fn a_dry_run_sends_no_password() {
    for (methods, locked) in [(PRE_BOOT, true), (BOOTED, false)] {
        let (outcome, received) = visit_fake(methods, Answer::Accepts, false, true).await;
        match outcome {
            Ok(Outcome::Locked) => assert!(locked),
            Ok(Outcome::Booted) => assert!(!locked),
            _ => panic!("neither locked nor booted"),
        }
        assert!(received.is_empty());
    }
}

#[tokio::test]
async fn a_server_that_is_not_as_expected_gets_no_password() {
    for (methods, accepts_none) in [(BOOTED, true), (&[MethodKind::Password][..], false)] {
        let (outcome, received) = visit_fake(methods, Answer::Accepts, accepts_none, false).await;
        assert!(outcome.is_err());
        assert!(received.is_empty());
    }
}

#[tokio::test]
async fn an_unpinned_host_key_gets_only_the_handshake() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = ctx(dir.path(), &host_key());
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let config = Arc::new(server::Config {
        keys: vec![host_key()],
        ..Default::default()
    });
    let received = Arc::new(Mutex::new(Vec::new()));
    let stranger = FakeMac {
        answer: Answer::Accepts,
        accepts_none: false,
        received: received.clone(),
        rounds: 0,
    };
    tokio::spawn(async move {
        let (socket, _) = listener.accept().await.unwrap();
        if let Ok(session) = server::run_stream(config, socket, stranger).await {
            let _ = session.await;
        }
    });
    let unlocked = Arc::new(AtomicBool::new(false));
    assert!(connect(&ctx, addr, &unlocked).await.unwrap().is_none());
    assert!(received.lock().unwrap().is_empty());
}
