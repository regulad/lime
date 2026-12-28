#!/usr/bin/env bash
# Puts nfpm, pinned by its SHA-256, on a GitHub Actions job's PATH.
set -euo pipefail

version=2.49.2
# GitHub's digests of the release's assets.
case "$(uname -m)" in
    x86_64)
        arch=x86_64
        sha256=494554fc9105c0bcea5c5e8e6cb9b4ac155ff5b22f27501c9e9e8d8803ca1c15
        ;;
    aarch64)
        arch=arm64
        sha256=c8fbda66464c76d0dff238ac6edbca5d818c14b333a10611f7dd9a492b7cefde
        ;;
    *)
        echo "No nfpm pinned for $(uname -m)." >&2
        exit 1
        ;;
esac
name="nfpm_${version}_Linux_${arch}.tar.gz"
curl -fsSL --retry 3 -o "$RUNNER_TEMP/$name" \
    "https://github.com/goreleaser/nfpm/releases/download/v$version/$name"
echo "$sha256  $RUNNER_TEMP/$name" | sha256sum -c -
mkdir -p "$RUNNER_TEMP/nfpm"
tar -xzf "$RUNNER_TEMP/$name" -C "$RUNNER_TEMP/nfpm" nfpm
echo "$RUNNER_TEMP/nfpm" >> "$GITHUB_PATH"
