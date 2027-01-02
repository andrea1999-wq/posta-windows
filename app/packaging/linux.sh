#!/bin/bash
# From the program already built to an AppImage with everything it needs to show the mail: ../uscita/Posta-…-x86_64.AppImage.
# To be done on the oldest system that has to run it: Ubuntu 22.04.
set -euo pipefail
cd "$(dirname "$0")/.."
v=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
U=$(realpath -m ../uscita); T=$U/strumenti; mkdir -p "$T"; D=$U/AppDir; rm -rf "$D"; mkdir -p "$D/usr/lib"
# Always the same tools, checked: what ends up in the package is known.
get() { [ -e "$T/$2" ] || curl -fsSL --retry 6 --retry-all-errors --retry-delay 10 -o "$T/$2" "$3"; echo "$1  $T/$2" | sha256sum -c --quiet -; chmod +x "$T/$2"; }
get c20cd71e3a4e3b80c3483cef793cda3f4e990aca14014d23c544ca3ce1270b4d linuxdeploy https://github.com/linuxdeploy/linuxdeploy/releases/download/1-alpha-20251107-1/linuxdeploy-x86_64.AppImage
get 2e5ca25dd35816e963f37f4e98479c928eea841dc75aed1314cb6cccee136207 linuxdeploy-plugin-gtk.sh https://raw.githubusercontent.com/linuxdeploy/linuxdeploy-plugin-gtk/87d45fbe85bfcb31d885c4c66baba34b26443997/linuxdeploy-plugin-gtk.sh
get ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0 appimagetool https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-x86_64.AppImage
get 2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d runtime https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64
export PATH=$T:$PATH APPIMAGE_EXTRACT_AND_RUN=1 DEPLOY_GTK_VERSION=3 NO_STRIP=1
cp packaging/linux/posta-app.desktop "$U/"; cp icons/icon-256.png "$U/posta-app.png"
# Under the name of its own id, as AppStream wants: under that of the .desktop file its check stops the package.
mkdir -p "$D/usr/share/metainfo"; cp packaging/linux/it.posta.app.metainfo.xml "$D/usr/share/metainfo/"
# The processes WebKit starts by itself, which nobody would find by looking at what the program is linked to.
w=/usr/lib/x86_64-linux-gnu/webkit2gtk-4.1; mkdir -p "$D$w"; cp "$w"/WebKit*Process "$D$w/"; cp -r "$w/injected-bundle" "$D$w/"
# The program opens libxkbcommon-x11 by itself, so nobody would find it: taken from a newer system, next to our libxkbcommon, it stops the program at once.
linuxdeploy --appdir "$D" --library /usr/lib/x86_64-linux-gnu/libxkbcommon-x11.so.0 -e "${1:-target/release/Posta}" -d "$U/posta-app.desktop" -i "$U/posta-app.png" --plugin gtk $(for p in "$D$w"/WebKit*Process; do echo "--deploy-deps-only $p"; done)
# The private networks, next to the program. It needs nothing but the system's basic libraries.
install -m 755 ../tunnel/out/linux/posta-tunnel "$D/usr/bin/"
# WebKit has the path of those processes written inside: "/usr" becomes "././", from the folder the program starts in.
find "$D/usr/lib" -name 'libwebkit2gtk*' -exec sed -i 's|/usr/lib/x86_64-linux-gnu/webkit2gtk|././/lib/x86_64-linux-gnu/webkit2gtk|g' {} +
rm -f "$D/AppRun.wrapped"; [ -L "$D/AppRun" ] && rm "$D/AppRun"
cat > "$D/AppRun" <<'X'
#!/bin/bash
D="$(dirname "$(readlink -f "$0")")"
for f in "$D"/apprun-hooks/*.sh; do [ -e "$f" ] && . "$f"; done
cd "$D/usr" && exec ./bin/Posta "$@"
X
chmod +x "$D/AppRun"
f=$U/Posta-$v-x86_64.AppImage
ARCH=x86_64 appimagetool --runtime-file "$T/runtime" "$D" "$f"
rm -rf "$D" "$U"/posta-app.*; ls -l "$f"
