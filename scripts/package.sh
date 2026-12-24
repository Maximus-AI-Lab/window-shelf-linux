#!/bin/bash
# After build.sh: dist/window-shelf_<version>_amd64.deb. It has no install scripts: nothing of it runs as root.
set -eo pipefail; cd "$(dirname "$0")/.."
V=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1); U=window-shelf@maxthemiracle.github.io
P=$(mktemp -d /dev/shm/window-shelf-deb-XXXXXX); trap 'rm -rf "$P"' EXIT; chmod 755 $P
grep -q "\"version-name\": \"$V\"" extension/metadata.json || { echo "metadata.json has another version"; exit 1; }
install -Dm755 bin/window-shelf $P/usr/bin/window-shelf
for f in extension/*.*; do install -Dm644 $f $P/usr/share/gnome-shell/extensions/$U/$(basename $f); done
for f in extension/tiles/*; do install -Dm644 $f $P/usr/share/gnome-shell/extensions/$U/tiles/$(basename $f); done
python3 -I scripts/cinnamon.py $P/usr/share/cinnamon/extensions/$U; find $P/usr/share/cinnamon -type d -exec chmod 755 {} +; find $P/usr/share/cinnamon -type f -exec chmod 644 {} +
grep -q "\"version\": \"$V\"" cinnamon/metadata.json || { echo "cinnamon/metadata.json has another version"; exit 1; }
install -Dm644 kde/main.qml $P/usr/share/window-shelf/kde/main.qml
(cd kde/effect; find . -type f -exec install -Dm644 {} $P/usr/share/kwin/effects/window-shelf-motion/{} \;)
install -Dm644 packaging/service $P/usr/share/dbus-1/services/io.github.MaxTheMiracle.WindowShelf.service
install -Dm644 packaging/window-shelf.desktop $P/usr/share/applications/window-shelf.desktop
install -Dm644 packaging/autostart.desktop $P/etc/xdg/autostart/window-shelf.desktop
install -Dm644 packaging/window-shelf.png $P/usr/share/icons/hicolor/512x512/apps/window-shelf.png
D=$P/usr/share/doc/window-shelf; install -Dm644 packaging/copyright $D/copyright
python3 -I scripts/notices.py "${CARGO:-cargo}" | gzip -9n > $D/third-party.txt.gz; chmod 644 $D/third-party.txt.gz
[ "$(zcat $D/third-party.txt.gz | grep -c '^=== ')" -gt 40 ] || { echo "third-party notices are missing"; exit 1; }
mkdir -m755 $P/DEBIAN; cat > $P/DEBIAN/control <<C
Package: window-shelf
Version: $V
Architecture: amd64
Maintainer: MaxTheMiracle <52459365+MaxTheMiracle@users.noreply.github.com>
Section: utils
Priority: optional
Depends: gnome-shell (>= 46~) | cinnamon (>= 6.4) | kwin-wayland (>= 4:6.3) | cosmic-comp, gjs, gir1.2-gtk-4.0, gir1.2-adw-1
Installed-Size: $(du -sk --exclude=DEBIAN $P | cut -f1)
Description: Hide apps at the edges of the screen
 The windows you choose slide out of the way when you stop using them and
 come back when the pointer touches their edge.
C
echo /etc/xdg/autostart/window-shelf.desktop > $P/DEBIAN/conffiles
(cd $P && find usr etc -type f -print0 | sort -z | xargs -0 md5sum > DEBIAN/md5sums); chmod 644 $P/DEBIAN/*
mkdir -p dist; dpkg-deb --root-owner-group -Zxz -b $P dist/window-shelf_${V}_amd64.deb; dpkg-deb -c dist/window-shelf_${V}_amd64.deb; sha256sum dist/*.deb
