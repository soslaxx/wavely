#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."
[[ $(uname -m) == x86_64 && $EUID != 0 ]]
version=$(awk -F'"' '/^version *=/{print $2; exit}' Cargo.toml)
out="${WAVELY_OUTPUT:-$PWD/release/$version/linux}"
mkdir -p "$out"
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
if [[ -z ${WAVELY_BIN:-} ]]; then
    cargo build --locked --release
    WAVELY_BIN="${CARGO_TARGET_DIR:-target}/release/wavely"
fi
min=$(readelf -V "$WAVELY_BIN" | grep -oE 'GLIBC_[0-9.]+' | sort -Vu | tail -1)
root="$tmp/payload"
install -Dm755 "$WAVELY_BIN" "$root/usr/bin/wavely"
install -Dm644 assets/logo.png "$root/usr/share/icons/hicolor/256x256/apps/wavely.png"
install -Dm644 packaging/linux/wavely.desktop "$root/usr/share/applications/wavely.desktop"
install -Dm644 LICENSE "$root/usr/share/licenses/wavely/LICENSE"
sed "s/^pkgver=.*/pkgver=$version/" packaging/linux/PKGBUILD > "$tmp/PKGBUILD"
cd "$tmp"
PKGEXT=.pkg.tar.zst makepkg --nodeps --noconfirm
cp wavely-*.pkg.tar.zst "$out/wavely-x86_64.pkg.tar.zst"

mkdir -p BUILD BUILDROOT RPMS SOURCES SPECS SRPMS
cat > wavely.spec <<SPEC
Name: wavely
Version: $version
Release: 1
Summary: Desktop client for VK Music
License: BSD-2-Clause
Requires: mpv, libsecret, xdg-utils, libxkbcommon-x11, libglvnd-glx
Recommends: libappindicator-gtk3, gnome-keyring, xorg-x11-server-Xwayland, gstreamer1-plugins-good, gstreamer1-plugins-bad-free
%description
Wavely desktop music player
%install
mkdir -p %{buildroot}
cp -a $root/usr %{buildroot}/
%files
/usr/bin/wavely
/usr/share/applications/wavely.desktop
/usr/share/icons/hicolor/256x256/apps/wavely.png
/usr/share/licenses/wavely/LICENSE
SPEC
rpmbuild --define "_dbpath $tmp/rpmdb" --define "_topdir $tmp" --define 'debug_package %{nil}' -bb wavely.spec
cp RPMS/x86_64/*.rpm "$out/wavely-x86_64.rpm"

mkdir "$root/DEBIAN"
cat > "$root/DEBIAN/control" <<CONTROL
Package: wavely
Version: $version
Architecture: amd64
Maintainer: soslaxx <soslaxx@users.noreply.github.com>
Depends: libc6 (>= ${min#GLIBC_}), libgtk-3-0t64, libwebkit2gtk-4.1-0, libxkbcommon-x11-0, libgl1, mpv, libsecret-tools, xdg-utils, libayatana-appindicator3-1, libglib2.0-bin
Recommends: gnome-keyring, xwayland, gstreamer1.0-libav, gstreamer1.0-plugins-good, gstreamer1.0-plugins-bad
Description: Desktop client for VK Music
CONTROL
dpkg-deb --root-owner-group -Zzstd --build "$root" "$out/wavely-amd64.deb"
mv "$root/DEBIAN" .
cp "$root/usr/share/applications/wavely.desktop" "$root/"
cp "$root/usr/share/icons/hicolor/256x256/apps/wavely.png" "$root/"
ln -s wavely.png "$root/.DirIcon"
cat > "$root/AppRun" <<'RUN'
#!/bin/sh
exec "$APPDIR/usr/bin/wavely" "$@"
RUN
chmod +x "$root/AppRun"
if [[ -n ${APPIMAGE_RUNTIME:-} ]]; then
    cp "$APPIMAGE_RUNTIME" runtime
else
    curl -fsSL -o runtime https://github.com/AppImage/type2-runtime/releases/download/continuous/runtime-x86_64
fi
echo '617aa77314d57c8b8e4fae9c3f0b35af7b30d5529cb69e98f64f92510ed98a46  runtime' | sha256sum -c -
mksquashfs "$root" image -noappend -all-root -comp gzip -no-progress
cat runtime image > "$out/Wavely-x86_64.AppImage"
chmod +x "$out/Wavely-x86_64.AppImage"
cd "$out"
sha256sum wavely-amd64.deb wavely-x86_64.{rpm,pkg.tar.zst} Wavely-x86_64.AppImage > SHA256SUMS
