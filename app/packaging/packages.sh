#!/bin/bash
# From the program already built to the packages of Debian, Fedora and Arch: ../uscita/Posta-….deb, .rpm, .pkg.tar.zst.
set -euo pipefail
cd "$(dirname "$0")/.."
export VERSION PROGRAM KIND; VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1); PROGRAM=${1:-target/release/Posta}
U=../uscita; T=$U/strumenti; mkdir -p "$T"
curl -fsSL --retry 6 --retry-all-errors --retry-delay 10 -o "$T/nfpm.tgz" https://github.com/goreleaser/nfpm/releases/download/v2.49.2/nfpm_2.49.2_Linux_x86_64.tar.gz
echo "494554fc9105c0bcea5c5e8e6cb9b4ac155ff5b22f27501c9e9e8d8803ca1c15  $T/nfpm.tgz" | sha256sum -c - && tar -xzf "$T/nfpm.tgz" -C "$T" nfpm
for k in deb:deb:amd64.deb rpm:rpm:x86_64.rpm arch:archlinux:x86_64.pkg.tar.zst; do
  IFS=: read -r KIND p e <<< "$k"; echo "$KIND" > "$U/kind-$KIND"
  "$T/nfpm" package -f packaging/linux/nfpm.yaml -p "$p" -t "$U/Posta-$VERSION-$e"
done
rm "$U"/kind-*; ls -l "$U"
