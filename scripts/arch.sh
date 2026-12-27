#!/bin/bash
# After package.sh, on Arch Linux: dist/window-shelf-<version>-1-x86_64.pkg.tar.zst, with the files of the .deb. Not as root. No install scripts either.
set -eo pipefail; cd "$(dirname "$0")/.."; R=$PWD
V=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
P=$(mktemp -d /tmp/window-shelf-arch-XXXXXX); trap 'rm -rf "$P"' EXIT; mkdir $P/files $P/deb
(cd $P/deb; ar x $R/dist/window-shelf_${V}_amd64.deb data.tar.xz; tar -xJf data.tar.xz -C $P/files --no-same-owner)
D=$P/files/usr/share/doc/window-shelf; gunzip $D/third-party.txt.gz
sed -i 's|/usr/share/common-licenses/GPL-3|/usr/share/licenses/window-shelf/LICENSE|; s|third-party.txt.gz|third-party.txt|' $D/copyright
install -Dm644 -t $P/files/usr/share/licenses/window-shelf LICENSE $D/copyright $D/third-party.txt; rm -r $P/files/usr/share/doc
sed -n '/^# Maintainer/,/^backup=/p' packaging/PKGBUILD | sed "s/^pkgver=.*/pkgver=$V/" > $P/PKGBUILD
cat >> $P/PKGBUILD <<S
options=(!strip !debug)
package() { cp -r --preserve=mode,timestamps "$P/files/." "\$pkgdir/"; }
S
mkdir -p dist; (cd $P; PKGDEST=$P/out PKGEXT=.pkg.tar.zst PACKAGER="MaxTheMiracle <52459365+MaxTheMiracle@users.noreply.github.com>" SOURCE_DATE_EPOCH=$(stat -c %Y $R/dist/window-shelf_${V}_amd64.deb) makepkg --nodeps --nocheck)
cp $P/out/window-shelf-$V-1-x86_64.pkg.tar.zst dist/; pacman -Qlp dist/window-shelf-$V-1-x86_64.pkg.tar.zst; pacman -Qip dist/window-shelf-$V-1-x86_64.pkg.tar.zst; sha256sum dist/*.zst
