#!/usr/bin/env bash
# Build the Skew Linux live ISO (native amd64 or arm64, Debian 13 trixie) with live-build.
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
case "$ARCH" in
  amd64) boot_tools="isolinux syslinux-common syslinux grub-pc-bin grub-efi-amd64-bin" ;;
  arm64) boot_tools=grub-efi-arm64-bin ;;
  *) echo "Unsupported ISO architecture: $ARCH" >&2; exit 1 ;;
esac
IMAGE="skew-linux-${VERSION}-$ARCH.iso"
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

# Fail before creating a chroot if the local build is stale.
"$HERE/packages.sh" "$ARCH" "$DEBS" >/dev/null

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
  chroot "$CHROOT" env DEBIAN_FRONTEND=noninteractive SKEW_ARCH="$ARCH" SKEW_VERSION="$VERSION" SKEW_MIRROR="$MIRROR" \
    /bin/sh -c "$1"
}

in_chroot "apt-get update -q && apt-get install -y -q --no-install-recommends \
  live-build debootstrap apt-utils squashfs-tools xorriso mtools dosfstools $boot_tools \
  grub-common ca-certificates"

# Stage the work tree. lb clean first (it needs the previous config), then a fresh copy.
in_chroot "if [ -d $WORK_IN/config ]; then cd $WORK_IN && lb clean --purge; fi"
rm -rf "$WORK/auto" "$WORK/config" "$WORK/.build"
cp -a "$HERE/auto" "$HERE/config" "$WORK/"
rm -f "$WORK/config/packages.chroot/.gitignore"
if [ "$ARCH" = arm64 ]; then
  lists="$WORK/config/package-lists"
  sed -i 's/^linux-image-amd64$/linux-image-arm64/' "$lists/skew.list.chroot"
  sed -i 's/grub-efi-amd64/grub-efi-arm64/g; /^grub-pc-bin$/d' "$lists/skew-bootloaders.list.binary"
  rm -f "$lists/skew-bootloaders-bios.list.binary"
fi
"$HERE/packages.sh" "$ARCH" "$DEBS" "$WORK/config" > "$OUT/packages-$ARCH.txt"
# Branding staged for the branding hook (it diverts os-release/issue, then installs these).
mkdir -p "$WORK/config/includes.chroot/usr/share/skew/branding" "$WORK/config/includes.chroot/usr/share/icons"
cp -a "$ROOT/distro/rootfs/." "$WORK/config/includes.chroot/usr/share/skew/branding/"
cp -a "$ROOT/branding/icons/hicolor" "$WORK/config/includes.chroot/usr/share/icons/"

# The build itself. Logged, so a failure can be read after the fact.
LOG="$OUT/build-iso.log"
echo "building $IMAGE in $WORK (log: $LOG)"
in_chroot "cd $WORK_IN && lb config && lb build" 2>&1 | tee "$LOG"

shopt -s nullglob
images=("$WORK"/*.iso)
[ "${#images[@]}" = 1 ] || { echo "Expected exactly one ISO in $WORK; see $LOG"; exit 1; }
cp -f "${images[0]}" "$OUT/$IMAGE"
(cd "$OUT" && sha256sum "$IMAGE" > SHA256SUMS)
echo "ISO: $OUT/$IMAGE ($(du -h "$OUT/$IMAGE" | cut -f1))"
cat "$OUT/SHA256SUMS"
