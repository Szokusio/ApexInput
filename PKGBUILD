BUILDDIR="$startdir/target/makepkg"
pkgname=apexinput
pkgver=1.0.3
pkgrel=2
conflicts=("szokusio-wheel-control-center")
pkgdesc='Local wheel calibration and virtual controller for Linux'
arch=('x86_64')
license=('GPL-3.0-only' 'CC-BY-SA-4.0' 'CC-BY-SA-3.0' 'CC0-1.0')
depends=('glibc' 'gcc-libs' 'wayland' 'libxkbcommon' 'libglvnd' 'dbus')
makedepends=('cargo' 'desktop-file-utils')
options=('!lto' '!buildflags')
# Local checkout. Keep makepkg workspaces outside the Rust src/ directory.
build() {
    cd "$startdir"
    cargo build --release --locked
}
check() {
    cd "$startdir"
    desktop-file-validate packaging/swcc.desktop
    cargo test --locked
}
package() {
    cd "$startdir"
    install -Dm755 "target/release/$pkgname" "$pkgdir/usr/bin/$pkgname"
    install -Dm644 packaging/swcc.desktop "$pkgdir/usr/share/applications/swcc.desktop"
    install -Dm644 packaging/swcc.svg "$pkgdir/usr/share/icons/hicolor/scalable/apps/swcc.svg"
    install -Dm644 packaging/70-szokusio-wheel.rules "$pkgdir/usr/share/doc/$pkgname/70-szokusio-wheel.rules"
    install -Dm644 assets/pads/credits.txt "$pkgdir/usr/share/doc/$pkgname/credits.txt"
    install -Dm644 LICENSE "$pkgdir/usr/share/licenses/$pkgname/LICENSE"
    install -Dm644 README.md "$pkgdir/usr/share/doc/$pkgname/README.md"
}
