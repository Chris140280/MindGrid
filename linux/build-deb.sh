#!/usr/bin/env bash
# Baut aus target/release/mindgrid ein Debian-Paket:
#   dist/mindgrid_<version>_amd64.deb
# Voraussetzung: cargo build --release wurde zuvor ausgeführt (Linux-Binary).
# Aufruf aus dem Repo-Root oder von überall: bash linux/build-deb.sh
set -euo pipefail
cd "$(dirname "$0")/.."

VERSION=$(grep -m1 '^version' Cargo.toml | sed -E 's/.*"([^"]+)".*/\1/')
PKG="mindgrid_${VERSION}_amd64"
ROOT="target/deb-root/${PKG}"

if [[ ! -f target/release/mindgrid ]]; then
    echo "FEHLER: target/release/mindgrid fehlt — vorher 'cargo build --release' ausführen." >&2
    exit 1
fi

rm -rf "target/deb-root"
mkdir -p "${ROOT}/DEBIAN" \
         "${ROOT}/usr/bin" \
         "${ROOT}/usr/share/applications" \
         "${ROOT}/usr/share/icons/hicolor/256x256/apps" \
         "${ROOT}/usr/share/doc/mindgrid"

cp target/release/mindgrid "${ROOT}/usr/bin/mindgrid"
cp assets/icon.png "${ROOT}/usr/share/icons/hicolor/256x256/apps/mindgrid.png"
cp linux/mindgrid.desktop "${ROOT}/usr/share/applications/mindgrid.desktop"
cp LICENSE "${ROOT}/usr/share/doc/mindgrid/copyright"

sed "s/@VERSION@/${VERSION}/g" linux/debian/control > "${ROOT}/DEBIAN/control"

chmod 755 "${ROOT}/usr/bin/mindgrid"
find "${ROOT}" -type d -exec chmod 755 {} +

mkdir -p dist
dpkg-deb --build --root-owner-group "${ROOT}" "dist/${PKG}.deb"
echo "Paket gebaut: dist/${PKG}.deb"
