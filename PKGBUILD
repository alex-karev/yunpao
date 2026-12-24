# Maintainer: Alex Karev <alexkarev@sjtu.edu.cn>
pkgname=yunpao
pkgver=${YUNPAO_PKGVER:-0.2.0}
pkgrel=1
pkgdesc="Automated research workspace"
arch=('x86_64')
url="https://github.com/alex-karev/yunpao"
license=('GPL-3.0-or-later')
depends=('openssh' 'rsync' 'openssl' 'xdg-utils' 'webkit2gtk-4.1')
makedepends=('rust' 'pkgconf')
source=("$pkgname-$pkgver.tar.gz::$url/archive/v$pkgver.tar.gz")
sha256sums=('SKIP')
# Keep C objects linkable by Rust's linker.
options=('!debug' '!lto')

# Build the release binary from the tagged source.
build() {
	cd "$pkgname-$pkgver"
	cargo build --release --locked
}

# Install the binary, translated READMEs and desktop launcher.
package() {
	cd "$pkgname-$pkgver"
	install -Dm755 "target/release/$pkgname" "$pkgdir/usr/bin/$pkgname"
	install -Dm644 assets/yunpao.desktop "$pkgdir/usr/share/applications/yunpao.desktop"
	install -Dm644 assets/logo.png "$pkgdir/usr/share/icons/hicolor/192x192/apps/yunpao.png"
	install -Dm644 -t "$pkgdir/usr/share/doc/$pkgname" README.md README.zh-CN.md README.ru.md
}
