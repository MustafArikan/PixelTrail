#!/usr/bin/env bash
# Builds the RPM, the DEB and the extension for extensions.gnome.org into target/packages.
set -euo pipefail
cd "$(dirname "$(realpath "$0")")/.."
(cd apps/desktop && npm ci)
scripts/third-party-licenses.py
(cd apps/desktop && npx tauri build --bundles rpm,deb --features portable -- --locked)

# Names without a version, so that releases/latest/download always finds them.
out="$PWD/target/packages"
mkdir -p "$out"
version="$(python3 -c 'import json; print(json.load(open("apps/desktop/src-tauri/tauri.conf.json"))["version"])')"
cp "target/release/bundle/rpm/PixelTrail-$version-1.x86_64.rpm" "$out/pixeltrail-x86_64.rpm"
cp "target/release/bundle/deb/PixelTrail_${version}_amd64.deb" "$out/pixeltrail-amd64.deb"
rm -f "$out/pixeltrail-gnome-extension.zip"
(cd apps/gnome-extension && python3 -m zipfile -c "$out/pixeltrail-gnome-extension.zip" ./*)
sum="$(sha256sum "$out/pixeltrail-amd64.deb" | cut -d' ' -f1)"
sed "s/^sha256sums=(SKIP)$/sha256sums=($sum)/" packaging/arch/PKGBUILD > "$out/PKGBUILD"
grep -qx "sha256sums=($sum)" "$out/PKGBUILD" # fails the build if the line above changed nothing
ls -l "$out"
