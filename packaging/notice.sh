#!/bin/bash
# The signed notice the programs read to find an update: notice.sh SETUP.exe POSTA.AppImage POSTA.deb POSTA.rpm POSTA.pkg.tar.zst > ultima.txt
# The private key (PEM, P-256) comes from POSTA_CHIAVE_AGGIORNAMENTI; the public one is POSTA_AGG_FIRMA.
set -euo pipefail
v=$(sed -n 's/^version = "\(.*\)"/\1/p' "$(dirname "$0")/../Cargo.toml" | head -1)
t=$(mktemp -d); trap 'rm -rf "$t"' EXIT; umask 077
printf '%s\n' "$POSTA_CHIAVE_AGGIORNAMENTI" > "$t/k"
# With another key the installed programs would refuse everything, without telling whoever publishes.
[ "$(openssl pkey -in "$t/k" -pubout -outform DER | tail -c 65 | base64 -w0)" = "$POSTA_AGG_FIRMA" ] || { echo "la chiave privata non è quella delle app" >&2; exit 1; }
p() { case "$(basename "$2")" in *"-$v-"*) ;; *) echo "$2 non è la versione $v" >&2; exit 1;; esac; printf '"%s":{"file":"%s","sha256":"%s","misura":%s}' "$1" "$(basename "$2")" "$(sha256sum "$2" | cut -d' ' -f1)" "$(stat -c %s "$2")"; }
a=$(p windows "$1"); b=$(p linux "$2"); c=$(p deb "$3"); d=$(p rpm "$4"); e=$(p arch "$5")
printf '{"versione":"%s",%s,%s,%s,%s,%s}' "$v" "$a" "$b" "$c" "$d" "$e" > "$t/testo"
openssl dgst -sha256 -sign "$t/k" "$t/testo" | base64 -w0; echo; cat "$t/testo"
