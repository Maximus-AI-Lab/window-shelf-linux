#!/bin/bash
# files.sh <folder>: leaves every file of the program in its place under that folder, the same for all the packages. bin/window-shelf has to be there.
set -eo pipefail; cd "$(dirname "$0")/.."; P=$1
V=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1); U=window-shelf@maxthemiracle.github.io
grep -q "\"version-name\": \"$V\"" extension/metadata.json || { echo "metadata.json has another version"; exit 1; }
install -Dm755 bin/window-shelf $P/usr/bin/window-shelf
for f in extension/*.*; do install -Dm644 $f $P/usr/share/gnome-shell/extensions/$U/$(basename $f); done
for f in extension/tiles/*; do install -Dm644 $f $P/usr/share/gnome-shell/extensions/$U/tiles/$(basename $f); done
python3 -I scripts/cinnamon.py $P/usr/share/cinnamon/extensions/$U; find $P/usr/share/cinnamon -type d -exec chmod 755 {} +; find $P/usr/share/cinnamon -type f -exec chmod 644 {} +
grep -q "\"version\": \"$V\"" cinnamon/metadata.json || { echo "cinnamon/metadata.json has another version"; exit 1; }
python3 -I scripts/shader.py --check
for f in kde/*.qml kde/apps.js kde/wave.frag.qsb; do install -Dm644 $f $P/usr/share/window-shelf/kde/$(basename $f); done
for f in extension/tiles/*; do install -Dm644 $f $P/usr/share/window-shelf/kde/tiles/$(basename $f); done
(cd kde/effect; find . -type f -exec install -Dm644 {} $P/usr/share/kwin/effects/window-shelf-motion/{} \;)
install -Dm644 packaging/service $P/usr/share/dbus-1/services/io.github.MaxTheMiracle.WindowShelf.service
install -Dm644 packaging/window-shelf.desktop $P/usr/share/applications/window-shelf.desktop
install -Dm644 packaging/autostart.desktop $P/etc/xdg/autostart/window-shelf.desktop
install -Dm644 packaging/window-shelf.png $P/usr/share/icons/hicolor/512x512/apps/window-shelf.png
