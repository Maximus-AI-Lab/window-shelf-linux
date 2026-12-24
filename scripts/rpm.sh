#!/bin/bash
# After package.sh: dist/window-shelf-<version>-1.x86_64.rpm, with the files of the .deb. Needs rpm-build. No install scripts either.
set -eo pipefail; cd "$(dirname "$0")/.."
V=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1); U=window-shelf@maxthemiracle.github.io
P=$(mktemp -d /dev/shm/window-shelf-rpm-XXXXXX); trap 'rm -rf "$P"' EXIT; mkdir $P/files
ar p dist/window-shelf_${V}_amd64.deb data.tar.xz | tar -xJf - -C $P/files --no-same-owner
D=$P/files/usr/share/doc/window-shelf; gunzip $D/third-party.txt.gz
sed -i 's|/usr/share/common-licenses/GPL-3|/usr/share/licenses/window-shelf/LICENSE|; s|third-party.txt.gz|third-party.txt|' $D/copyright
mkdir -p $P/files/usr/share/licenses/window-shelf; install -m644 LICENSE $D/copyright $D/third-party.txt $P/files/usr/share/licenses/window-shelf/; rm -r $P/files/usr/share/doc
cat > $P/window-shelf.spec <<S
Name: window-shelf
Version: $V
Release: 1
Summary: Hide apps at the edges of the screen
License: GPL-3.0-or-later
URL: https://github.com/Maximus-AI-Lab/window-shelf-linux
AutoReqProv: no
Requires: (gnome-shell >= 46 or cinnamon >= 6.4 or kwin >= 6.3 or cosmic-comp), gjs, gtk4, libadwaita

%description
The windows you choose slide out of the way when you stop using them and
come back when the pointer touches their edge.

%install
cp -a $P/files/. %{buildroot}/

%files
%defattr(-,root,root)
%dir /usr/share/licenses/window-shelf
%license /usr/share/licenses/window-shelf/*
/usr/bin/window-shelf
/usr/share/gnome-shell/extensions/$U
/usr/share/cinnamon/extensions/$U
/usr/share/kwin/effects/window-shelf-motion
/usr/share/window-shelf
/usr/share/dbus-1/services/io.github.MaxTheMiracle.WindowShelf.service
/usr/share/applications/window-shelf.desktop
/usr/share/icons/hicolor/512x512/apps/window-shelf.png
%config(noreplace) /etc/xdg/autostart/window-shelf.desktop
S
rpmbuild -bb --quiet --target x86_64 --define "_topdir $P/top" --define "_buildhost localhost" --define "debug_package %{nil}" \
 --define "__os_install_post %{nil}" --define "_build_id_links none" $P/window-shelf.spec
mkdir -p dist; cp $P/top/RPMS/x86_64/window-shelf-$V-1.x86_64.rpm dist/; rpm -qp --requires dist/window-shelf-$V-1.x86_64.rpm; rpm -qplv dist/window-shelf-$V-1.x86_64.rpm; sha256sum dist/*.rpm
