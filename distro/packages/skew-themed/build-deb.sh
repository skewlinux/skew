#!/usr/bin/env bash
# Build skew-themed_<version>_<arch>.deb: theme service, portal Settings backend.
# Compiled: must be built on Debian 13 (see distro/packages/build-in-trixie.sh).
# Usage: distro/packages/skew-themed/build-deb.sh [outdir]   (default: target/distro)
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../../.." && pwd)
. "$ROOT/distro/packages/lib/deb.sh"
OUT=${1:-$ROOT/target/distro}
# ISO builds append SKEW_VERSION_SUFFIX ("~dev...", see build-in-trixie.sh); releases never do.
VERSION=$(cat "$HERE/VERSION")${SKEW_VERSION_SUFFIX:-}
TARGET_DIR=${CARGO_TARGET_DIR:-$ROOT/target}
SESSION="$ROOT/distro/session"
skew_require_trixie
ARCH=$(dpkg --print-architecture)
PKG=$(mktemp -d)
trap 'rm -rf "$PKG"' EXIT

(cd "$ROOT" && cargo build --release -p skew-themed --locked)
BIN="$TARGET_DIR/release/skew-themed"
[ -x "$BIN" ] || { echo "missing $BIN after cargo build"; exit 1; }

install -Dm 755 "$BIN" "$PKG/usr/bin/skew-themed"
# Activation files: the session bus starts skew-themed serve on first use.
install -Dm 644 "$SESSION/dbus/org.skewlinux.Theme1.service" \
  "$PKG/usr/share/dbus-1/services/org.skewlinux.Theme1.service"
install -Dm 644 "$SESSION/dbus/org.freedesktop.impl.portal.desktop.skew.service" \
  "$PKG/usr/share/dbus-1/services/org.freedesktop.impl.portal.desktop.skew.service"
install -Dm 644 "$SESSION/portal/skew.portal" "$PKG/usr/share/xdg-desktop-portal/portals/skew.portal"
install -Dm 644 "$SESSION/portal/skew-portals.conf" "$PKG/usr/share/xdg-desktop-portal/skew-portals.conf"
skew_fix_modes "$PKG"
chmod 755 "$PKG/usr/bin/skew-themed"

mkdir -p "$PKG/DEBIAN"
SHLIBS=$(skew_shlibs_depends skew-themed "$BIN")
DEPENDS=$(skew_join_depends "$SHLIBS")
skew_render_control "$HERE/debian/control" "$PKG/DEBIAN/control" "$VERSION" "$ARCH" "$DEPENDS"
skew_build_deb "$PKG" "$OUT" "skew-themed_${VERSION}_${ARCH}"
