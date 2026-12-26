#!/usr/bin/env bash
# Build skew-apt-config_<version>_all.deb from distro/apt/.
# Usage: distro/packages/skew-apt-config/build-deb.sh [outdir]   (default: target/distro)
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../../.." && pwd)
. "$ROOT/distro/packages/lib/deb.sh"
OUT=${1:-$ROOT/target/distro}
# ISO builds append SKEW_VERSION_SUFFIX ("~dev...", see build-in-trixie.sh); releases never do.
VERSION=$(cat "$HERE/VERSION")${SKEW_VERSION_SUFFIX:-}
PKG=$(mktemp -d)
trap 'rm -rf "$PKG"' EXIT

install -Dm 644 "$ROOT/distro/apt/skew-archive-keyring.asc" "$PKG/usr/share/keyrings/skew-archive-keyring.asc"
install -Dm 644 "$ROOT/distro/apt/skew.sources" "$PKG/etc/apt/sources.list.d/skew.sources"
skew_fix_modes "$PKG"
install -Dm 644 "$ROOT/distro/apt/skew-backports.sources" "$PKG/etc/apt/sources.list.d/skew-backports.sources"
install -Dm 644 "$ROOT/distro/apt/skew-backports.pref" "$PKG/etc/apt/preferences.d/skew-backports.pref"
find "$PKG/etc" -type d -exec chmod 755 {} +   # skew_fix_modes only covers usr/

mkdir -p "$PKG/DEBIAN"
printf '%s\n' /etc/apt/sources.list.d/skew.sources /etc/apt/sources.list.d/skew-backports.sources /etc/apt/preferences.d/skew-backports.pref > "$PKG/DEBIAN/conffiles"
skew_render_control "$HERE/debian/control" "$PKG/DEBIAN/control" "$VERSION" "all" ""
skew_build_deb "$PKG" "$OUT" "skew-apt-config_${VERSION}_all"
