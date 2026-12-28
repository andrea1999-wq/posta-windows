#!/bin/bash
# From the program already built to an AppImage with everything it needs to show the mail: uscita/PostaPC-…-x86_64.AppImage.
# To be done on the oldest system that has to run it: Ubuntu 22.04.
set -euo pipefail
cd "$(dirname "$0")/.."
v=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
mkdir -p uscita strumenti; D=$PWD/uscita/AppDir; rm -rf "$D"; mkdir -p "$D/usr/lib"
[ -e strumenti/linuxdeploy ] || curl -fsSL --retry 6 --retry-all-errors --retry-delay 10 -o strumenti/linuxdeploy https://github.com/linuxdeploy/linuxdeploy/releases/download/continuous/linuxdeploy-x86_64.AppImage
[ -e strumenti/linuxdeploy-plugin-gtk.sh ] || curl -fsSL --retry 6 --retry-all-errors --retry-delay 10 -o strumenti/linuxdeploy-plugin-gtk.sh https://raw.githubusercontent.com/linuxdeploy/linuxdeploy-plugin-gtk/master/linuxdeploy-plugin-gtk.sh
chmod +x strumenti/*; export PATH=$PWD/strumenti:$PATH APPIMAGE_EXTRACT_AND_RUN=1 DEPLOY_GTK_VERSION=3 NO_STRIP=1
cat > uscita/it.posta.pc.desktop <<X
[Desktop Entry]
Type=Application
Name=Posta PC
Exec=PostaPC
Icon=posta-pc
Categories=Network;Email;
X
convert icons/icon.png -resize 256x256 uscita/posta-pc.png
# appimagetool looks for it under the name of the .desktop file, and checks it with appstreamcli.
mkdir -p "$D/usr/share/metainfo"; cp packaging/linux/it.posta.pc.metainfo.xml "$D/usr/share/metainfo/it.posta.pc.appdata.xml"
# The processes WebKit starts by itself, which nobody would find by looking at what the program is linked to.
w=/usr/lib/x86_64-linux-gnu/webkit2gtk-4.1; mkdir -p "$D$w"; cp "$w"/WebKit*Process "$D$w/"; cp -r "$w/injected-bundle" "$D$w/"
# The program opens libxkbcommon-x11 by itself, so nobody would find it: taken from a newer system, next to our libxkbcommon, it stops the program at once.
linuxdeploy --appdir "$D" --library /usr/lib/x86_64-linux-gnu/libxkbcommon-x11.so.0 -e "${1:-target/release/PostaPC}" -d uscita/it.posta.pc.desktop -i uscita/posta-pc.png --plugin gtk $(for p in "$D$w"/WebKit*Process; do echo "--deploy-deps-only $p"; done)
# WebKit has the path of those processes written inside: "/usr" becomes "././", from the folder the program starts in.
find "$D/usr/lib" -name 'libwebkit2gtk*' -exec sed -i 's|/usr/lib/x86_64-linux-gnu/webkit2gtk|././/lib/x86_64-linux-gnu/webkit2gtk|g' {} +
rm -f "$D/AppRun.wrapped"; [ -L "$D/AppRun" ] && rm "$D/AppRun"
cat > "$D/AppRun" <<'X'
#!/bin/bash
D="$(dirname "$(readlink -f "$0")")"
for f in "$D"/apprun-hooks/*.sh; do [ -e "$f" ] && . "$f"; done
cd "$D/usr" && exec ./bin/PostaPC "$@"
X
chmod +x "$D/AppRun"
f=uscita/PostaPC-$v-x86_64.AppImage
curl -fsSL --retry 6 --retry-all-errors --retry-delay 10 -o strumenti/appimagetool https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage; chmod +x strumenti/appimagetool
ARCH=x86_64 strumenti/appimagetool "$D" "$f"
rm -rf "$D" uscita/posta-pc.* uscita/it.posta.pc.desktop; ls -l "$f"
