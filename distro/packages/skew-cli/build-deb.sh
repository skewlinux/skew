#!/usr/bin/env bash
# Build skew-cli_<version>_<arch>.deb: the `skew` command (projects, trust,
# Podman services; D-024).
# Compiled: must be built on Debian 13 (see distro/packages/build-in-trixie.sh).
# Usage: distro/packages/skew-cli/build-deb.sh [outdir]   (default: target/distro)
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

(cd "$ROOT" && cargo build --release -p skew-cli --locked)
BIN="$TARGET_DIR/release/skew"
[ -x "$BIN" ] || { echo "missing $BIN after cargo build"; exit 1; }

install -Dm 755 "$BIN" "$PKG/usr/bin/skew"
skew_fix_modes "$PKG"
chmod 755 "$PKG/usr/bin/skew"

mkdir -p "$PKG/DEBIAN"
SHLIBS=$(skew_shlibs_depends skew-cli "$BIN")
DEPENDS=$(skew_join_depends "$SHLIBS")
skew_render_control "$HERE/debian/control" "$PKG/DEBIAN/control" "$VERSION" "$ARCH" "$DEPENDS"
skew_build_deb "$PKG" "$OUT" "skew-cli_${VERSION}_${ARCH}"
