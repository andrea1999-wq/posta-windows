#!/bin/bash
# The program walks through its screens against the pretend server, and each is photographed: in "foto". Needs X, openbox, imagemagick.
cd "$(dirname "$0")/.." || exit 1
rm -rf foto; mkdir -p foto/segni
python3 prove/finto.py 8099 & s=$!
openbox 2> /dev/null & o=$!
sleep 1
POSTA_PC_DATI=$PWD/foto/dati POSTA_PC_SEGNI=$PWD/foto/segni POSTA_PC_PASSI=$(cat prove/passi.txt) timeout 300 target/debug/PostaPC > foto/detto.txt 2> foto/errori.txt & p=$!
while kill -0 $p 2> /dev/null; do
  for f in foto/segni/*.vai; do [ -e "$f" ] || continue; import -window root "foto/$(basename "$f" .vai).png"; ps -o rss= -C PostaPC >> foto/memoria.txt; rm -f "$f"; done
  sleep 0.2
done
wait $p; r=$?
curl -s localhost:8099/chieste > foto/chieste.json
kill $s $o
cat foto/detto.txt foto/errori.txt; [ -e foto/segni/finito ] || { echo "finita prima del tempo ($r)"; rm -rf foto/dati; exit 1; }
rm -rf foto/dati foto/segni
