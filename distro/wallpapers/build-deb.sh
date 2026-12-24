#!/usr/bin/env bash
# Build skew-wallpapers_<version>_all.deb from distro/wallpapers/images.
# Every <slug>.jpg ships with <slug>.forma.toml, its handcrafted theme (D-015
# mode 3: skew-themed uses it instead of extracting a seed).
# Usage: distro/wallpapers/build-deb.sh [outdir]   (default: target/distro)
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../.." && pwd)
OUT=${1:-$ROOT/target/distro}
# ISO builds append SKEW_VERSION_SUFFIX ("~dev...", see build-in-trixie.sh); releases never do.
VERSION=$(cat "$HERE/VERSION")${SKEW_VERSION_SUFFIX:-}
PKG=$(mktemp -d)
trap 'rm -rf "$PKG"' EXIT

DEST="$PKG/usr/share/backgrounds/skew"
mkdir -p "$DEST" "$PKG/DEBIAN" "$OUT"
count=0
for img in "$HERE"/images/*.jpg; do
  theme="${img%.jpg}.forma.toml"
  [ -f "$theme" ] || { echo "missing theme for $(basename "$img")"; exit 1; }
  cp "$img" "$theme" "$DEST/"
  count=$((count + 1))
done
# The built-in default theme (forma/palettes/skew-amber.forma.toml) points here.
[ -f "$DEST/amber-horizon-bird.jpg" ] || { echo "missing default wallpaper amber-horizon-bird.jpg"; exit 1; }
for theme in "$HERE"/images/*.forma.toml; do
  [ -f "${theme%.forma.toml}.jpg" ] || { echo "theme without image: $(basename "$theme")"; exit 1; }
done

sed "s/@VERSION@/$VERSION/" "$HERE/debian/control" > "$PKG/DEBIAN/control"
find "$PKG/usr" -type d -exec chmod 755 {} + ; find "$PKG/usr" -type f -exec chmod 644 {} +
chmod 755 "$PKG"  # mktemp -d makes it 0700; the archive records "./" with this mode
dpkg-deb --root-owner-group --build "$PKG" "$OUT/skew-wallpapers_${VERSION}_all.deb" >/dev/null
echo "$OUT/skew-wallpapers_${VERSION}_all.deb ($count wallpapers)"
