#!/usr/bin/env bash
# Makes lime's .deb and .rpm from a built binary, with nfpm on PATH.
#
# usage: package.sh <binary> <amd64|arm64> <version> <output prefix> [<notices>]
#
# Writes <output prefix>.deb and <output prefix>.rpm. <notices> is the built-in
# crates' license notices, which a release carries.
set -euo pipefail

binary=$(realpath "$1")
arch=$2
version=$3
prefix=$(realpath -m "$4")
notices=${5:+$(realpath "$5")}
root=$(realpath "$(dirname "$0")/..")

stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
mkdir "$stage/doc"
install -m 0755 "$binary" "$stage/lime"
# A package installs under /usr, where README.md's setup uses /usr/local.
sed -e 's|/usr/local/bin/lime|/usr/bin/lime|' -e 's|/usr/local/share/doc|/usr/share/doc|' \
    "$root/lime.service" > "$stage/lime.service"
cp "$root/README.md" "$root/PRIVACY.md" "$root/LICENSE.md" "$root/lime.example.toml" "$stage/doc/"
if [ -n "$notices" ]; then
    cp "$notices" "$stage/doc/"
fi
cp "$root/packaging/nfpm.yaml" "$root/packaging/postinstall.sh" "$stage/"

cd "$stage"
for format in deb rpm; do
    ARCH=$arch VERSION=$version nfpm package -f nfpm.yaml -p "$format" -t "$prefix.$format"
done
