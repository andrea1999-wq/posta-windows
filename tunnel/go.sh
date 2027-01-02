#!/bin/bash
# The Go compiler posta-tunnel is built with, on GitHub: fixed version, checked fingerprint.
set -euo pipefail
V=1.27.5 SUM=174b28eaedab04ef98bf14ee72d24122d14f66fcde618c76028b61d9f88fff91
T=${RUNNER_TEMP:?only on GitHub}; curl -fsSL --retry 4 -o "$T/go.tgz" "https://go.dev/dl/go$V.linux-amd64.tar.gz"
echo "$SUM  $T/go.tgz" | sha256sum -c --quiet; rm -rf "$T/go"; tar -C "$T" -xzf "$T/go.tgz"; echo "$T/go/bin" >> "$GITHUB_PATH"
