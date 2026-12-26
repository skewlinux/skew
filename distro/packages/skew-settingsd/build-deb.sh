#!/usr/bin/env bash
# Build skew-settingsd_<version>_<arch>.deb: the org.skewlinux.Settings1 service.
# Go with CGO_ENABLED=0: the binary is static, so it has no shared-library
# dependencies to compute; it still must be built natively for each architecture.
# Usage: distro/packages/skew-settingsd/build-deb.sh [outdir]   (default: target/distro)
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../../.." && pwd)
. "$ROOT/distro/packages/lib/deb.sh"
OUT=${1:-$ROOT/target/distro}
# ISO builds append SKEW_VERSION_SUFFIX ("~dev...", see build-in-trixie.sh); releases never do.
VERSION=$(cat "$HERE/VERSION")${SKEW_VERSION_SUFFIX:-}
SESSION="$ROOT/distro/session"
skew_require_trixie
ARCH=$(dpkg --print-architecture)
PKG=$(mktemp -d)
trap 'rm -rf "$PKG"' EXIT

mkdir -p "$PKG/usr/bin" "$PKG/DEBIAN"
# Release containers may lack Git status access. VERSION supplies the package version.
(cd "$ROOT/settingsd" && CGO_ENABLED=0 go build -buildvcs=false -trimpath -ldflags=-s -o "$PKG/usr/bin/skew-settingsd" .)
install -Dm 644 "$SESSION/dbus/org.skewlinux.Settings1.service" \
  "$PKG/usr/share/dbus-1/services/org.skewlinux.Settings1.service"
skew_fix_modes "$PKG"
chmod 755 "$PKG/usr/bin/skew-settingsd"

skew_render_control "$HERE/debian/control" "$PKG/DEBIAN/control" "$VERSION" "$ARCH" "dbus-user-session"
skew_build_deb "$PKG" "$OUT" "skew-settingsd_${VERSION}_${ARCH}"
