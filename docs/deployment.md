# Deploying lime

<!-- LTeX: dictionary+=systemd-resolved rules-=UPPERCASE_SENTENCE_START -->

lime runs on one always-on Linux host on the same network segment as your Macs. That host needs systemd-resolved from systemd 258 or later, with mDNS on for that interface (README.md, Requirements), and the Macs need to be set up first (README.md, section 2).

lime is packaged natively, not as a container image: it seals each Mac's password to the host's TPM through systemd's credentials, and it browses mDNS through the host's systemd-resolved.

## What a release sends

A release's binary, in the archives and the packages alike, sends crash reports and usage counts to Sentry: that lime started, whether it stopped on an error, and whether each password it sent at a pre-boot unlock was taken or refused. It sends nothing about your Macs, their passwords, or the host's name. [PRIVACY.md](../PRIVACY.md) has the whole list.

To turn it off, set `DO_NOT_TRACK=1` for lime, as below. A build from source sends nothing.

## Packages

[Releases](https://github.com/regulad/lime/releases) after 2026.11.25_1 carry `.deb` packages for Ubuntu 26.04 or later and `.rpm` packages for Fedora 44 or later, for x86-64 (at the x86-64-v3 level) and arm64.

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

<!-- LTeX: rules#=UPPERCASE_SENTENCE_START -->
