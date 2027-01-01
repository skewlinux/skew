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
install -Dm 755 "$ROOT/distro/snapshots/skew-grub-snapshots" "$PKG/etc/grub.d/15_skew_snapshots"
install -Dm 644 "$ROOT/distro/snapshots/skew-snapshot-menu.path" "$PKG/usr/lib/systemd/system/skew-snapshot-menu.path"
install -Dm 755 "$ROOT/distro/snapshots/skew-snapshot-menu-update" "$PKG/usr/lib/skew/skew-snapshot-menu-update"
install -Dm 644 "$ROOT/distro/snapshots/skew-snapshot-menu.service" "$PKG/usr/lib/systemd/system/skew-snapshot-menu.service"
install -Dm 644 "$ROOT/distro/snapshots/snapper-boot.service.d/overlayroot.conf" \
  "$PKG/usr/lib/systemd/system/snapper-boot.service.d/overlayroot.conf"
skew_fix_modes "$PKG"
chmod 755 "$PKG/usr/sbin/skew-snapshots-setup" "$PKG/usr/sbin/skew-rollback" "$PKG/etc/grub.d/15_skew_snapshots" \
  "$PKG/usr/lib/skew/skew-snapshot-menu-update"

mkdir -p "$PKG/DEBIAN"
echo /etc/grub.d/15_skew_snapshots > "$PKG/DEBIAN/conffiles"
install -m 755 "$HERE/debian/postinst" "$HERE/debian/postrm" "$PKG/DEBIAN/"
skew_render_control "$HERE/debian/control" "$PKG/DEBIAN/control" "$VERSION" "all" ""
skew_build_deb "$PKG" "$OUT" "skew-snapshots_${VERSION}_all"
