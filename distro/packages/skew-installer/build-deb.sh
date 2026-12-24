#!/usr/bin/env bash
# Build skew-installer_<version>_all.deb: Calamares settings, branding and the
# skew-apply / skew-install scripts from distro/installer/. Images come from
# branding/png and branding/icons (never redrawn).
# Usage: distro/packages/skew-installer/build-deb.sh [outdir]   (default: target/distro)
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../../.." && pwd)
. "$ROOT/distro/packages/lib/deb.sh"
OUT=${1:-$ROOT/target/distro}
# ISO builds append SKEW_VERSION_SUFFIX ("~dev...", see build-in-trixie.sh); releases never do.
VERSION=$(cat "$HERE/VERSION")${SKEW_VERSION_SUFFIX:-}
SRC="$ROOT/distro/installer"
PKG=$(mktemp -d)
trap 'rm -rf "$PKG"' EXIT

CONF="$PKG/usr/share/skew/installer"
mkdir -p "$CONF"
cp -r "$SRC/calamares/." "$CONF/"
# calamares -c reads everything from this directory, including the QML
# components Calamares itself ships: point at Debian's copy.
ln -s /usr/share/calamares/qml "$CONF/qml"
BR="$CONF/branding/skew"
install -m 644 "$ROOT/branding/icons/hicolor/256x256/apps/skew-linux.png" "$BR/skew-bird.png"
# The lockup's wordmark is warm white (for dark backgrounds); Calamares'
# welcome page is light, so it gets the lockup on the brand background.
install -m 644 "$ROOT/branding/png/skew-lockup-dark-640.png" "$BR/skew-lockup.png"
# packagechooser falls back to the branding directory for item images.
install -m 644 "$BR/skew-bird.png" "$BR/shortcuts.png"
install -m 644 "$BR/skew-bird.png" "$BR/browser.png"
install -m 644 "$BR/skew-bird.png" "$BR/gaming.png"
install -Dm 755 "$SRC/bin/skew-apply" "$PKG/usr/lib/skew/installer/skew-apply"
install -Dm 755 "$SRC/bin/skew-install" "$PKG/usr/bin/skew-install"
install -Dm 644 "$SRC/skew-install.desktop" "$PKG/usr/share/applications/skew-install.desktop"
skew_fix_modes "$PKG"
chmod 755 "$PKG/usr/lib/skew/installer/skew-apply" "$PKG/usr/bin/skew-install"

mkdir -p "$PKG/DEBIAN"
install -m 755 "$HERE/debian/postinst" "$HERE/debian/postrm" "$PKG/DEBIAN/"
skew_render_control "$HERE/debian/control" "$PKG/DEBIAN/control" "$VERSION" "all" ""
skew_build_deb "$PKG" "$OUT" "skew-installer_${VERSION}_all"
