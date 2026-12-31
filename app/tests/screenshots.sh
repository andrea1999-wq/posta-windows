#!/bin/bash
# The program walks through its screens against the pretend server, and each is photographed: in "foto". Needs X, openbox, imagemagick.
cd "$(dirname "$0")/.." || exit 1
# Another program or folder: PROGRAMMA=… FOTO=…
F=${FOTO:-foto}
rm -rf "$F"; mkdir -p $F/segni
python3 tests/fake_server.py 8099 & s=$!
openbox 2> /dev/null & o=$!
# What mixes the windows, as on any desktop: without it the notifications keep a background of their own.
if command -v picom > /dev/null; then picom --backend xrender 2> /dev/null & o="$o $!"; fi
sleep 1
# As in a Wayland session that chooses its input method for everyone: opening a message used to crash.
GTK_IM_MODULE=wayland POSTA_APP_DATA=$PWD/$F/dati POSTA_APP_MARKS=$PWD/$F/segni POSTA_APP_STEPS=$(cat tests/steps.txt) timeout 900 "${PROGRAMMA:-target/debug/Posta}" > $F/detto.txt 2> $F/errori.txt & p=$!
while kill -0 $p 2> /dev/null; do
  if [ -e $F/segni/mouse ]; then read -r mx my how < $F/segni/mouse; rm -f $F/segni/mouse
    # "rotella": the wheel with Ctrl held, which is also what the pinch of a touchpad looks like.
    if [ "$how" = rotella ]; then xdotool mousemove "$mx" "$my" keydown ctrl click --repeat 2 --delay 60 4 keyup ctrl; else xdotool mousemove "$mx" "$my" click 1; fi
  fi
  for f in $F/segni/*.vai; do [ -e "$f" ] || continue; import -window root "$F/$(basename "$f" .vai).png"; ps -o rss= -C Posta >> $F/memoria.txt; rm -f "$f"; done
  sleep 0.2
done
wait $p; r=$?
curl -s localhost:8099/chieste > $F/chieste.json
kill $s $o
grep -q "check/wrong" $F/chieste.json || { echo "l'avviso sbagliato non è stato segnalato"; rm -rf $F/dati; exit 1; }
grep -q "replies/r1/text" $F/chieste.json && grep -q '"task": "summary"' $F/chieste.json || { echo "la risposta pronta o il riassunto non sono stati chiesti"; rm -rf $F/dati; exit 1; }
# Where a web view was, the window has to be painted again: black once stayed there, and only the pictures showed it.
# Only inside the window: the desktop around it is black.
for n in rispondi invia; do
  black=$(convert "$F/$n.png" -crop 1240x800+80+45 +repage -fill white +opaque '#000000' -format '%[fx:int((1-mean)*1000)]' info:)
  [ "${black:-1000}" -lt 20 ] || { echo "$n: nero per $black millesimi della foto"; rm -rf $F/dati; exit 1; }
done
cat $F/detto.txt $F/errori.txt; [ -e $F/segni/finito ] || { echo "finita prima del tempo ($r)"; rm -rf $F/dati; exit 1; }
rm -rf $F/dati $F/segni
