#!/usr/bin/env bash
# Build skew-compositor_<version>_<arch>.deb from the release binary.
# Compiled: must be built on Debian 13 (see distro/packages/build-in-trixie.sh).
# Usage: distro/packages/skew-compositor/build-deb.sh [outdir]   (default: target/distro)
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../../.." && pwd)
. "$ROOT/distro/packages/lib/deb.sh"
OUT=${1:-$ROOT/target/distro}
# ISO builds append SKEW_VERSION_SUFFIX ("~dev...", see build-in-trixie.sh); releases never do.
VERSION=$(cat "$HERE/VERSION")${SKEW_VERSION_SUFFIX:-}
TARGET_DIR=${CARGO_TARGET_DIR:-$ROOT/target}
skew_require_trixie
ARCH=$(dpkg --print-architecture)
PKG=$(mktemp -d)
trap 'rm -rf "$PKG"' EXIT

(cd "$ROOT" && cargo build --release -p skew-compositor --locked)
BIN="$TARGET_DIR/release/skew-compositor"
[ -x "$BIN" ] || { echo "missing $BIN after cargo build"; exit 1; }

mkdir -p "$PKG/usr/bin" "$PKG/DEBIAN"
install -m 755 "$BIN" "$PKG/usr/bin/skew-compositor"
skew_fix_modes "$PKG"
chmod 755 "$PKG/usr/bin/skew-compositor"

# Libraries come from dpkg-shlibdeps; the rest are runtime data and drivers it cannot see.
SHLIBS=$(skew_shlibs_depends skew-compositor "$BIN")
DEPENDS=$(skew_join_depends "$SHLIBS" "libgl1-mesa-dri, libegl-mesa0, xkb-data")
skew_render_control "$HERE/debian/control" "$PKG/DEBIAN/control" "$VERSION" "$ARCH" "$DEPENDS"
skew_build_deb "$PKG" "$OUT" "skew-compositor_${VERSION}_${ARCH}"
