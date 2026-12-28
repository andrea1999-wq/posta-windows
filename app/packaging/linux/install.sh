#!/bin/sh
# Run by pkexec, as root: install KIND FILE SHA256. The file sits in the user's folder, so it's copied first and checked afterwards.
set -eu
PATH=/usr/sbin:/usr/bin:/sbin:/bin; export PATH
case "$1" in deb) e=.deb;; rpm) e=.rpm;; arch) e=.pkg.tar.zst;; *) exit 2;; esac
t=$(mktemp -d); trap 'rm -rf "$t"' EXIT
f=$t/posta-app$e
cp -- "$2" "$f"; chmod 755 "$t"; chmod 644 "$f"
[ "$(sha256sum "$f" | cut -d' ' -f1)" = "$3" ] || { echo "not the package that was signed" >&2; exit 3; }
case "$1" in
  deb) DEBIAN_FRONTEND=noninteractive apt-get install -y "$f";;
  arch) pacman -U --noconfirm "$f";;
  # Our signature has already been checked by the program: these packages have none of their own.
  rpm) if command -v dnf > /dev/null; then dnf install -y --nogpgcheck "$f"; elif command -v zypper > /dev/null; then zypper --non-interactive --no-gpg-checks install --allow-unsigned-rpm "$f"; else rpm -U "$f"; fi;;
esac
