#!/bin/bash
# A package on the system it is for, as root in a container: package.sh KIND. Refused when it isn't the signed one, installed by
# the same helper as the updates, with every library in its place; it opens and shows its window; removed, it leaves nothing.
set -euxo pipefail
cd "$(dirname "$0")/.."; k=$1; F=../uscita/foto; mkdir -p $F
case $k in
  deb) apt-get update -qq; f=$(ls ../uscita/*.deb); tools() { DEBIAN_FRONTEND=noninteractive apt-get install -y -qq xvfb openbox imagemagick dbus-x11 fonts-dejavu desktop-file-utils libgl1-mesa-dri procps; }; away() { apt-get remove -y -qq posta-app; };;
  arch) pacman -Syu --noconfirm > /dev/null; f=$(ls ../uscita/*.pkg.tar.zst); tools() { pacman -S --noconfirm --needed xorg-server-xvfb openbox imagemagick ttf-dejavu desktop-file-utils mesa procps-ng; }; away() { pacman -R --noconfirm posta-app; };;
  rpm) f=$(ls ../uscita/*.rpm); if command -v dnf; then tools() { dnf install -y -q xorg-x11-server-Xvfb openbox ImageMagick dbus-daemon dejavu-sans-fonts desktop-file-utils mesa-dri-drivers procps-ng; }; away() { dnf remove -y -q posta-app; }
    else zypper -q refresh; tools() { zypper --non-interactive -q install xorg-x11-server-Xvfb openbox ImageMagick dbus-1-daemon dejavu-fonts desktop-file-utils Mesa-dri procps; }; away() { zypper --non-interactive -q remove posta-app; }; fi;;
esac
if sh packaging/linux/install.sh "$k" "$f" 0000; then echo "installed without being the signed one"; exit 1; fi
[ ! -e /usr/bin/Posta ]
sh packaging/linux/install.sh "$k" "$f" "$(sha256sum "$f" | cut -d' ' -f1)"
[ "$(cat /usr/lib/posta-app/kind)" = "$k" ] && [ -x /usr/lib/posta-app/install ] && [ -s /usr/share/polkit-1/actions/it.posta.app.policy ]
if ldd /usr/bin/Posta | grep "not found"; then exit 1; fi
# The private networks start here too: with a wrong file the engine says so, and ends with 1.
speaks() { { echo '{"kind":"openvpn","config":"no"}' | "$1" || true; } | grep -q '"why":"config"'; }
speaks /usr/lib/posta-app/posta-tunnel
tools > /dev/null
desktop-file-validate /usr/share/applications/posta-app.desktop && grep -q '^Exec=Posta %u$' /usr/share/applications/posta-app.desktop && grep -q '^MimeType=x-scheme-handler/mailto;text/calendar;$' /usr/share/applications/posta-app.desktop && [ -s /usr/share/metainfo/it.posta.app.metainfo.xml ]
export DISPLAY=:9 HOME=/root; Xvfb :9 -screen 0 1200x800x24 & sleep 2
openbox & sleep 1
export POSTA_APP_DATA; POSTA_APP_DATA=$(mktemp -d)
dbus-run-session Posta & sleep 15
import -window root "$F/${2:-$k}.png"
pgrep -x Posta; pkill -x Posta
# The same package again, as an update would.
/usr/lib/posta-app/install "$k" "$PWD/$f" "$(sha256sum "$f" | cut -d' ' -f1)"
away; [ ! -e /usr/bin/Posta ] && [ ! -e /usr/lib/posta-app/install ] && [ ! -e /usr/lib/posta-app/posta-tunnel ]
echo "installed, opened, updated and removed"
# The AppImage too, where the libraries of the system are much newer than those inside it.
if [ "$k" = arch ]; then
  cp ../uscita/*.AppImage /tmp/posta.AppImage; chmod +x /tmp/posta.AppImage; POSTA_APP_DATA=$(mktemp -d)
  GTK_IM_MODULE=wayland APPIMAGE_EXTRACT_AND_RUN=1 dbus-run-session /tmp/posta.AppImage & sleep 20
  import -window root $F/appimage-arch.png
  pgrep -x Posta; pkill -x Posta
fi
