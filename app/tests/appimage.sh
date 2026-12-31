#!/bin/bash
# The finished AppImage: it opens, stays on and shows its window. Needs X, openbox, imagemagick.
cd "$(dirname "$0")/.." || exit 1
openbox 2> /dev/null & o=$!
POSTA_APP_DATA=$(mktemp -d) ../uscita/Posta-*.AppImage > ../uscita/detto.txt 2>&1 & p=$!
sleep 15; import -window root ../uscita/appimage.png
kill -0 $p; r=$?
cat ../uscita/detto.txt; pkill Posta; kill $o; exit $r
