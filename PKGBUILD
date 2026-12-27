# Maintainer: MaxTheMiracle <52459365+MaxTheMiracle@users.noreply.github.com>
# Builds Window Shelf on Arch Linux from the source of the release: makepkg -si
pkgname=window-shelf
pkgver=0.7.0
pkgrel=1
pkgdesc="Hide apps at the edges of the screen"
arch=(x86_64)
url="https://github.com/Maximus-AI-Lab/window-shelf-linux"
license=(GPL-3.0-or-later)
depends=(gjs gtk4 libadwaita)
optdepends=("gnome-shell: one of the desktops where it works"
            "cinnamon: one of the desktops where it works"
            "kwin: KDE Plasma, on Wayland"
            "cosmic-comp: COSMIC, without the Shelf Bar")
backup=(etc/xdg/autostart/window-shelf.desktop)
makedepends=(cargo python)
source=("$url/releases/download/v$pkgver/${pkgname}_${pkgver}_source.tar.gz")
sha256sums=(6047b0aff7527e1891b86979b27613ca7647a6b76e65a0319b22dbcdf1593b60)
options=(!debug !lto)

prepare() {
  cd "$pkgname-$pkgver"
  cargo fetch --locked --target "$CARCH-unknown-linux-gnu"
}
build() {
  cd "$pkgname-$pkgver"
  export RUSTFLAGS="--remap-path-prefix=$srcdir=/build --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo"
  cargo build --frozen --release --target-dir target
}
check() {
  cd "$pkgname-$pkgver"
  cargo test --frozen --target-dir target
}
package() {
  cd "$pkgname-$pkgver"
  install -Dm755 target/release/window-shelf bin/window-shelf
  bash scripts/files.sh "$pkgdir"
  install -Dm644 -t "$pkgdir/usr/share/licenses/$pkgname" LICENSE packaging/copyright
  python3 scripts/notices.py cargo > "$pkgdir/usr/share/licenses/$pkgname/third-party.txt"
}
