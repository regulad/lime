# Deploying lime

<!-- LTeX: dictionary+=systemd-resolved rules-=UPPERCASE_SENTENCE_START -->

lime runs on one always-on Linux host on the same network segment as your Macs. Either way of deploying it needs that host to run systemd-resolved from systemd 258 or later, with mDNS on for that interface (README.md, Requirements), and needs the Macs set up first (README.md, section 2).

## What a release sends

A release's binary, in the archives, the packages, and the image alike, sends crash reports and usage counts to Sentry: that lime started, whether it stopped on an error, and whether each password it sent at a pre-boot unlock was taken or refused. It sends nothing about your Macs, their passwords, or the host's name. [PRIVACY.md](../PRIVACY.md) has the whole list.

To turn it off, set `DO_NOT_TRACK=1` for lime, as each section below shows. A build from source sends nothing.

## Packages

[Releases](https://github.com/regulad/lime/releases) after 2026.11.25_1 carry `.deb` packages for Ubuntu 26.04 or later and `.rpm` packages for Fedora 44 or later, for x86-64 (at the x86-64-v3 level) and arm64. A package runs lime under systemd, which can seal its passwords to the host's TPM. The container can't.

```sh
sudo apt install ./lime-*-linux-amd64-v3.deb   # or: sudo dnf install ./lime-*.rpm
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

## Container

The image `ghcr.io/regulad/lime`, published with releases after 2026.11.25_1, uses the host's network and the host's systemd-resolved, and runs with Docker Compose on a host that meets the requirements above. It has no TPM sealing: each password is a plain file on the host, which anyone with root there, or who copies the disk, can read. Prefer a package where the host allows it.

1. Copy [`packaging/compose.yaml`](../packaging/compose.yaml) into a directory of its own, and write `lime.toml` beside it, from [`lime.example.toml`](../lime.example.toml).
2. Write each Mac's password into a file named `lime.<name>` beside them, readable by the container's user alone. For a Mac named `mymac`:

   ```sh
   (umask 077; systemd-ask-password -n "mymac unlock password:" > lime.mymac)
   sudo chown 65532:65532 lime.mymac && sudo chmod 0400 lime.mymac
   ```

   The compose file names one Mac, `mymac`: add a `secrets` entry for each of yours.
3. Start it, and follow its log:

   ```sh
   docker compose up -d
   docker compose logs -f
   ```

To turn diagnostics off, put `DO_NOT_TRACK=1` in a `.env` file beside `compose.yaml`, then run `docker compose up -d` again.

To try the configuration without sending any password, as in README.md's dry run, use `docker compose run --rm lime --dry-run /etc/lime/lime.toml`.

<!-- LTeX: rules#=UPPERCASE_SENTENCE_START -->
