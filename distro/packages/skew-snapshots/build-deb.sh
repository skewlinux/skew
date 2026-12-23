#!/usr/bin/env bash
# Build skew-snapshots_<version>_all.deb from distro/snapshots/.
# Usage: distro/packages/skew-snapshots/build-deb.sh [outdir]   (default: target/distro)
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../../.." && pwd)
. "$ROOT/distro/packages/lib/deb.sh"
OUT=${1:-$ROOT/target/distro}
VERSION=$(cat "$HERE/VERSION")
PKG=$(mktemp -d)
trap 'rm -rf "$PKG"' EXIT

install -Dm 755 "$ROOT/distro/snapshots/skew-snapshots-setup" "$PKG/usr/sbin/skew-snapshots-setup"
install -Dm 755 "$ROOT/distro/snapshots/skew-rollback" "$PKG/usr/sbin/skew-rollback"
skew_fix_modes "$PKG"
chmod 755 "$PKG/usr/sbin/skew-snapshots-setup" "$PKG/usr/sbin/skew-rollback"

mkdir -p "$PKG/DEBIAN"
skew_render_control "$HERE/debian/control" "$PKG/DEBIAN/control" "$VERSION" "all" ""
skew_build_deb "$PKG" "$OUT" "skew-snapshots_${VERSION}_all"
