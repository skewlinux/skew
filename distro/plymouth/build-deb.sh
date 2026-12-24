#!/usr/bin/env bash
# Build skew-plymouth-theme_<version>_all.deb from distro/plymouth/skew.
# Usage: distro/plymouth/build-deb.sh [outdir]   (default: target/distro)
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../.." && pwd)
OUT=${1:-$ROOT/target/distro}
# ISO builds append SKEW_VERSION_SUFFIX ("~dev...", see build-in-trixie.sh); releases never do.
VERSION=$(cat "$HERE/VERSION")${SKEW_VERSION_SUFFIX:-}
PKG=$(mktemp -d)
trap 'rm -rf "$PKG"' EXIT

THEME="$PKG/usr/share/plymouth/themes/skew"
mkdir -p "$THEME" "$PKG/DEBIAN" "$OUT"
cp "$HERE/skew/skew.plymouth" "$HERE/skew/skew.script" "$THEME/"
cp -r "$HERE/skew/1x" "$HERE/skew/2x" "$THEME/"

# Every image the script names must ship, or plymouth draws nothing for it.
for d in 1x 2x; do
  for i in $(seq 0 89); do [ -f "$THEME/$d/f$i.png" ] || { echo "missing $d/f$i.png"; exit 1; }; done
  for i in $(seq 0 79); do [ -f "$THEME/$d/l$i.png" ] || { echo "missing $d/l$i.png"; exit 1; }; done
  for f in base field dot; do [ -f "$THEME/$d/$f.png" ] || { echo "missing $d/$f.png"; exit 1; }; done
done

sed "s/@VERSION@/$VERSION/" "$HERE/debian/control" > "$PKG/DEBIAN/control"
cp "$HERE/debian/postinst" "$HERE/debian/postrm" "$HERE/debian/triggers" "$PKG/DEBIAN/"
find "$PKG/usr" -type d -exec chmod 755 {} + ; find "$PKG/usr" -type f -exec chmod 644 {} +
chmod 755 "$PKG"  # mktemp -d makes it 0700; the archive records "./" with this mode
dpkg-deb --root-owner-group --build "$PKG" "$OUT/skew-plymouth-theme_${VERSION}_all.deb" >/dev/null
echo "$OUT/skew-plymouth-theme_${VERSION}_all.deb"
