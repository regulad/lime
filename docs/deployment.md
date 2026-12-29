# Deploying lime

<!-- LTeX: dictionary+=systemd-resolved rules-=UPPERCASE_SENTENCE_START -->

lime runs on one always-on Linux host on the same network segment as your Macs. That host needs systemd-resolved from systemd 258 or later, with mDNS on for that interface (README.md, Requirements), and the Macs need to be set up first (README.md, section 2).

lime is packaged natively, not as a container image: it seals each Mac's password to the host's TPM through systemd's credentials, and it browses mDNS through the host's systemd-resolved.

## What a release sends

A release's binary, in the archives and the packages alike, sends crash reports and usage counts to Sentry: that lime started, whether it stopped on an error, and whether each password it sent at a pre-boot unlock was taken or refused. It sends nothing about your Macs, their passwords, or the host's name. [PRIVACY.md](../PRIVACY.md) has the whole list.

To turn it off, set `DO_NOT_TRACK=1` for lime, as below. A build from source sends nothing.

## Packages

lime is packaged as a `.deb` for Ubuntu 26.04 or later and as an RPM for Fedora 44 or later, for x86-64 (at the x86-64-v3 level) and arm64. Releases after 2026.11.25_1 publish them to the `apt` and `dnf` repositories below, and attach them to [their release pages](https://github.com/regulad/lime/releases).

### Ubuntu

```sh
sudo install -d -m 0755 /etc/apt/keyrings
sudo curl -fsSL -o /etc/apt/keyrings/lime.asc https://repo.regulad.xyz/repository/keys/lime-apt.asc
gpg --show-keys /etc/apt/keyrings/lime.asc
```

The key's fingerprint is `998EB51B81A77996FD0B1028E5F48611BE66944C`. If it matches, add the repository and install lime:

```sh
sudo tee /etc/apt/sources.list.d/lime.sources <<'EOF'
Types: deb
URIs: https://repo.regulad.xyz/repository/lime-apt/
Suites: stable
Components: main
Signed-By: /etc/apt/keyrings/lime.asc
EOF
sudo apt update
sudo apt install lime
```

### Fedora

```sh
sudo tee /etc/yum.repos.d/lime.repo <<'EOF'
[lime]
name=lime
baseurl=https://repo.regulad.xyz/repository/lime-rpm/
gpgkey=https://repo.regulad.xyz/repository/keys/lime-rpm.asc
repo_gpgcheck=1
gpgcheck=0
EOF
sudo dnf install lime
```

`dnf` asks before it imports the repository's key: accept it only if the fingerprint is `07C7FC70591F948FDDAE1DE54A28556DABE3A8E2`. `gpgcheck=0` is there because the packages aren't signed themselves. The repository's signed metadata carries their checksums.

### Setting it up

```sh
sudo install -d /etc/lime
sudo install -m 0644 /usr/share/doc/lime/lime.example.toml /etc/lime/lime.toml
```

Edit `/etc/lime/lime.toml` and add each Mac's password as README.md's section 3 says, then enable the service:

```sh
sudo systemctl enable --now lime
```

To turn diagnostics off, before enabling it:

```sh
sudo systemctl edit lime       # add, under [Service]: Environment=DO_NOT_TRACK=1
```

<!-- LTeX: rules#=UPPERCASE_SENTENCE_START -->
