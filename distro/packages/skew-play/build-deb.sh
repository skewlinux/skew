#!/usr/bin/env bash
# Build skew-play_<version>_all.deb from distro/play/ (D-029).
# Usage: distro/packages/skew-play/build-deb.sh [outdir]   (default: target/distro)
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../../.." && pwd)
. "$ROOT/distro/packages/lib/deb.sh"
OUT=${1:-$ROOT/target/distro}
# ISO builds append SKEW_VERSION_SUFFIX ("~dev...", see build-in-trixie.sh); releases never do.
VERSION=$(cat "$HERE/VERSION")${SKEW_VERSION_SUFFIX:-}
PKG=$(mktemp -d)
trap 'rm -rf "$PKG"' EXIT

# ChimeraOS's files, unmodified (distro/play/upstream/UPSTREAM).
for up in gamescope-session gamescope-session-steam; do
  cp -a "$ROOT/distro/play/upstream/$up/usr" "$PKG/"
  install -Dm 644 "$ROOT/distro/play/upstream/$up/LICENSE" "$PKG/usr/share/doc/skew-play/$up.LICENSE"
done
install -Dm 644 "$ROOT/distro/play/upstream/UPSTREAM" "$PKG/usr/share/doc/skew-play/UPSTREAM"
install -Dm 755 "$ROOT/distro/play/os-session-select" "$PKG/usr/lib/os-session-select"
for h in "$ROOT"/distro/play/steamos-polkit-helpers/*; do
  install -Dm 755 "$h" "$PKG/usr/bin/steamos-polkit-helpers/$(basename "$h")"
done
skew_fix_modes "$PKG"
chmod 755 "$PKG"/usr/bin/* "$PKG"/usr/bin/steamos-polkit-helpers/* "$PKG/usr/lib/os-session-select" \
  "$PKG/usr/share/gamescope-session-plus/gamescope-session-plus" "$PKG/usr/share/gamescope-session-plus/sessions.d/steam"

mkdir -p "$PKG/DEBIAN"
skew_render_control "$HERE/debian/control" "$PKG/DEBIAN/control" "$VERSION" "all" ""
skew_build_deb "$PKG" "$OUT" "skew-play_${VERSION}_all"
