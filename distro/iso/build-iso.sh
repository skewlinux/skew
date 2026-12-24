#!/usr/bin/env bash
# Build the Skew Linux live ISO (Debian 13 trixie) with live-build, for the
# build machine's architecture: amd64 or arm64 (no cross builds; the arm64 ISO
# is built on an arm64 machine, e.g. the ubuntu-24.04-arm runner).
#
# live-build runs inside the Debian 13 build chroot (target/trixie-chroot, the
# same one distro/packages/build-in-trixie.sh uses), because the host is not
# Debian. The configuration is distro/iso/auto + distro/iso/config; this script
# copies it to a work directory in the chroot, adds the Skew branding from
# distro/rootfs and branding/icons, and copies the local .debs into
# config/packages.chroot. Nothing generated is written into the repository.
#
# Needs root, debootstrap and network access to a Debian mirror. The live-build
# cache and chroot live in the work directory (several GB; `lb clean --purge`
# runs before every build).
#
# Usage: sudo distro/iso/build-iso.sh [outdir]   (default: target/iso)
# Environment:
#   SKEW_DEBS           directory with the built Skew .debs (default target/trixie-debs)
#   SKEW_TRIXIE_CHROOT  build chroot (default target/trixie-chroot)
#   SKEW_MIRROR         Debian mirror, http:// (default http://deb.debian.org/debian)
#   SKEW_KEYRING        Debian archive keyring (default /usr/share/keyrings/debian-archive-keyring.gpg)
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../.." && pwd)
OUT=${1:-$ROOT/target/iso}
CHROOT=${SKEW_TRIXIE_CHROOT:-$ROOT/target/trixie-chroot}
DEBS=${SKEW_DEBS:-$ROOT/target/trixie-debs}
MIRROR=${SKEW_MIRROR:-http://deb.debian.org/debian}
KEYRING=${SKEW_KEYRING:-/usr/share/keyrings/debian-archive-keyring.gpg}
VERSION=$(tr -d '[:space:]' < "$HERE/VERSION")
ARCH=$(dpkg --print-architecture)
case "$ARCH" in amd64|arm64) ;; *) echo "unsupported architecture $ARCH (amd64 or arm64)"; exit 1 ;; esac
IMAGE="skew-linux-${VERSION}-${ARCH}.iso"
WORK_IN=/var/cache/skew/live          # inside the chroot
WORK="$CHROOT$WORK_IN"                # the same directory, from the host

[ "$(id -u)" = 0 ] || { echo "run as root"; exit 1; }
[ -r "$KEYRING" ] || { echo "Debian archive keyring not found at $KEYRING (install debian-archive-keyring or set SKEW_KEYRING)"; exit 1; }
case "$MIRROR" in
  http://*) ;;
  *) echo "SKEW_MIRROR must be an http:// URL (the build chroot trusts only the system CA store): $MIRROR"; exit 1 ;;
esac
if [ -n "${SKEW_EXTRA_CA:-}" ]; then
  echo "SKEW_EXTRA_CA is not supported for the ISO build: the default http mirror needs no CA (see docs/BUILDING.md)"; exit 1
fi

# The Skew packages the ISO installs. skew-session pulls in the rest of the desktop.
for pkg in skew-session skew-apt-config skew-compositor skew-shell skew-themed skew-settingsd skew-wallpapers skew-plymouth-theme skew-installer skew-snapshots skew-play; do
  ls "$DEBS/${pkg}_"*.deb >/dev/null 2>&1 || { echo "missing ${pkg}_*.deb in $DEBS (run distro/packages/build-in-trixie.sh)"; exit 1; }
done

. "$ROOT/distro/packages/lib/trixie-chroot.sh"
skew_ensure_trixie_chroot "$CHROOT" "$MIRROR" "$KEYRING" || exit 1

MOUNTED=()
cleanup() { skew_unmount_chroot; }
trap cleanup EXIT
mkdir -p "$OUT" "$WORK"
skew_mount_chroot "$CHROOT"
cp /etc/resolv.conf "$CHROOT/etc/resolv.conf"

# Chroot-side command runner: the environment that auto/config and lb read.
in_chroot() {
  chroot "$CHROOT" env DEBIAN_FRONTEND=noninteractive SKEW_VERSION="$VERSION" SKEW_ARCH="$ARCH" SKEW_MIRROR="$MIRROR" \
    /bin/sh -c "$1"
}

case "$ARCH" in
  amd64) BOOT_TOOLS="isolinux syslinux-common syslinux grub-pc-bin grub-efi-amd64-bin" ;;
  arm64) BOOT_TOOLS="grub-efi-arm64-bin" ;;
esac
in_chroot "apt-get update -q && apt-get install -y -q --no-install-recommends \
  live-build debootstrap apt-utils squashfs-tools xorriso mtools dosfstools \
  $BOOT_TOOLS grub-common ca-certificates"

# Stage the work tree. lb clean first (it needs the previous config), then a fresh copy.
in_chroot "if [ -d $WORK_IN/config ]; then cd $WORK_IN && lb clean --purge; fi"
rm -rf "$WORK/auto" "$WORK/config" "$WORK/.build"
cp -a "$HERE/auto" "$HERE/config" "$WORK/"
rm -f "$WORK/config/packages.chroot/.gitignore"
# live-build installs every .deb in packages.chroot. skew-play (gaming mode)
# is left out: it needs gamescope >= 3.16 from trixie-backports, and gaming is
# an install-time choice, not part of the live system.
for deb in "$DEBS"/skew-*_*.deb; do
  case $(basename "$deb") in skew-play_*) continue ;; esac
  cp "$deb" "$WORK/config/packages.chroot/"
done
# The installer's gaming choice installs skew-play from here (skew-apply),
# with gamescope and Steam from the network.
mkdir -p "$WORK/config/includes.chroot/usr/share/skew/installer/debs"
cp "$(ls "$DEBS"/skew-play_*_all.deb | sort -V | tail -1)" "$WORK/config/includes.chroot/usr/share/skew/installer/debs/"
# Branding staged for the branding hook (it diverts os-release/issue, then installs these).
mkdir -p "$WORK/config/includes.chroot/usr/share/skew/branding" "$WORK/config/includes.chroot/usr/share/icons"
cp -a "$ROOT/distro/rootfs/." "$WORK/config/includes.chroot/usr/share/skew/branding/"
cp -a "$ROOT/branding/icons/hicolor" "$WORK/config/includes.chroot/usr/share/icons/"

# The build itself. Logged, so a failure can be read after the fact.
LOG="$OUT/build-iso.log"
echo "building $IMAGE in $WORK (log: $LOG)"
in_chroot "cd $WORK_IN && lb config && lb build" 2>&1 | tee "$LOG"

built=$(ls "$WORK"/*.iso 2>/dev/null | head -1 || true)
[ -n "$built" ] || { echo "live-build produced no ISO; see $LOG"; exit 1; }
cp -f "$built" "$OUT/$IMAGE"
(cd "$OUT" && sha256sum "$IMAGE" > SHA256SUMS)
echo "ISO: $OUT/$IMAGE ($(du -h "$OUT/$IMAGE" | cut -f1))"
cat "$OUT/SHA256SUMS"
