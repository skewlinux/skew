#!/usr/bin/env bash
# Build skew-session_<version>_all.deb: the login session launcher, its
# wayland-sessions entry and the foot defaults. No binaries: runs on any Debian.
# Usage: distro/packages/skew-session/build-deb.sh [outdir]   (default: target/distro)
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../../.." && pwd)
. "$ROOT/distro/packages/lib/deb.sh"
OUT=${1:-$ROOT/target/distro}
# ISO builds append SKEW_VERSION_SUFFIX ("~dev...", see build-in-trixie.sh); releases never do.
VERSION=$(cat "$HERE/VERSION")${SKEW_VERSION_SUFFIX:-}
SESSION="$ROOT/distro/session"
PKG=$(mktemp -d)
trap 'rm -rf "$PKG"' EXIT

install -Dm 755 "$SESSION/skew-session" "$PKG/usr/bin/skew-session"
install -Dm 644 "$SESSION/skew.desktop" "$PKG/usr/share/wayland-sessions/skew.desktop"
install -Dm 644 "$SESSION/xdg/foot/foot.ini" "$PKG/etc/xdg/skew/foot/foot.ini"
for v in 3.0 4.0; do
  install -Dm 644 "$SESSION/xdg/gtk-$v/settings.ini" "$PKG/etc/xdg/skew/gtk-$v/settings.ini"
done
skew_fix_modes "$PKG"
chmod 755 "$PKG/usr/bin/skew-session"

mkdir -p "$PKG/DEBIAN"
# foot.ini is an administrator-editable default: keep local edits across upgrades.
printf '%s\n' /etc/xdg/skew/foot/foot.ini /etc/xdg/skew/gtk-3.0/settings.ini /etc/xdg/skew/gtk-4.0/settings.ini > "$PKG/DEBIAN/conffiles"
skew_render_control "$HERE/debian/control" "$PKG/DEBIAN/control" "$VERSION" "all" ""
skew_build_deb "$PKG" "$OUT" "skew-session_${VERSION}_all"
