#!/bin/bash
# Prepares on Linux the tools for the Windows app, checking the fingerprints. Usage: scripts/strumenti.sh
# compilatore|firma
set -euo pipefail
cd "$(dirname "$0")/.."
S=${POSTA_STRUMENTI:-../posta-strumenti}; mkdir -p "$S"; S=$(cd "$S" && pwd)
prendi() { [ -f "$S/$3" ] || curl -fsSL --retry 4 -o "$S/$3" "$2"; echo "$1  $S/$3" | sha256sum -c --quiet; }
case ${1:-} in
  compilatore)
    prendi 7f4e94c4c3a22644d55d161c15c3c0cb4aae2373a83af87e460bb8c0af7058be https://github.com/mstorsjo/llvm-mingw/releases/download/20261215/llvm-mingw-20261215-ucrt-ubuntu-22.04-x86_64.tar.xz llvm-mingw.tar.xz
    [ -d "$S/llvm-mingw" ] || { mkdir "$S/llvm-mingw"; tar -C "$S/llvm-mingw" --strip-components=1 -xJf "$S/llvm-mingw.tar.xz"; }
    rustup target add x86_64-pc-windows-gnullvm
    if [ -n "${GITHUB_ENV:-}" ]; then echo "$S/llvm-mingw/bin" >> "$GITHUB_PATH"; echo CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER=x86_64-w64-mingw32-clang >> "$GITHUB_ENV"
    else echo "Ora: export PATH=$S/llvm-mingw/bin:\$PATH CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER=x86_64-w64-mingw32-clang"; fi;;
  firma)
    prendi 2abf2ade9ea322acc2d60c24794eadc465ff9380938fca4c932d09e0b25f1c28 https://github.com/ebourg/jsign/releases/download/7.4/jsign-7.4.jar jsign.jar
    mkdir -p "$S/android"; [ -e "$S/android/jdk" ] || ln -s "${JAVA_HOME_21_X64:-${JAVA_HOME:?}}" "$S/android/jdk";;
  *) echo "Uso: $0 compilatore|firma"; exit 1;;
esac
