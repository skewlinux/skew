#!/usr/bin/env bash
# Build a minimal Debian 13 (trixie) test system with Skew branding and the
# Skew boot splash, as a raw ext4 root image plus kernel and initramfs, for
# booting in QEMU (distro/image/run-vm.sh). This is the boot-path test image;
# the installable live ISO is a later milestone (docs/ROADMAP.md).
#
# Needs root, debootstrap, e2fsprogs, debian-archive-keyring; network access to a Debian mirror.
# Nothing on the build host's boot configuration is touched: all package
# scripts run inside the target chroot.
# Usage: distro/image/build-vm-image.sh [outdir]   (default: target/vm)
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../.." && pwd)
OUT=${1:-$ROOT/target/vm}
MIRROR=${SKEW_MIRROR:-http://deb.debian.org/debian}
# Packages are verified against Debian's archive key; refuse to build unverified.
KEYRING=${SKEW_KEYRING:-/usr/share/keyrings/debian-archive-keyring.gpg}
TARGET="$OUT/rootfs"
[ "$(id -u)" = 0 ] || { echo "run as root"; exit 1; }
[ -r "$KEYRING" ] || { echo "Debian archive keyring not found at $KEYRING (install debian-archive-keyring or set SKEW_KEYRING)"; exit 1; }

DEB=$("$ROOT/distro/plymouth/build-deb.sh" "$OUT")
rm -rf "$TARGET"; mkdir -p "$TARGET"

debootstrap --variant=minbase --keyring="$KEYRING" --force-check-gpg \
  --include=systemd-sysv,udev,kmod,linux-image-amd64,initramfs-tools,plymouth,plymouth-label,fonts-dejavu-core \
  trixie "$TARGET" "$MIRROR"

mounted=()
cleanup() { for ((i=${#mounted[@]}-1; i>=0; i--)); do umount -l "${mounted[i]}" || true; done; }
trap cleanup EXIT
for m in proc sys dev; do mount --rbind "/$m" "$TARGET/$m"; mounted+=("$TARGET/$m"); done

# Distribution metadata. Divert Debian's os-release and issue files so
# base-files upgrades don't overwrite them.
for f in /usr/lib/os-release /etc/issue /etc/issue.net; do
  chroot "$TARGET" dpkg-divert --local --rename --divert "$f.debian" --add "$f"
done
cp -r "$ROOT/distro/rootfs/." "$TARGET/"

# Branding icons (os-release LOGO=skew-linux resolves through the icon theme).
cp -r "$ROOT/branding/icons/hicolor" "$TARGET/usr/share/icons/"

# Boot splash: installing the package selects the theme and triggers
# update-initramfs, which embeds it through plymouth's initramfs hook.
cp "$DEB" "$TARGET/tmp/"
chroot "$TARGET" dpkg -i "/tmp/$(basename "$DEB")"
rm "$TARGET/tmp/$(basename "$DEB")"

echo "skew-vm" > "$TARGET/etc/hostname"
echo "/dev/vda / ext4 rw,relatime 0 1" > "$TARGET/etc/fstab"
chroot "$TARGET" passwd -d root >/dev/null   # test VM only: passwordless root on the console

# Test-only unit: asks a password through systemd's ask-password machinery,
# i.e. the same path cryptsetup uses at boot, when skew.test-prompt is on the
# kernel command line. Never enabled without that flag.
cat > "$TARGET/etc/systemd/system/skew-test-prompt.service" <<'UNIT'
[Unit]
Description=Skew boot splash test: password prompt
ConditionKernelCommandLine=skew.test-prompt
DefaultDependencies=no
After=plymouth-start.service systemd-ask-password-plymouth.path
Before=sysinit.target

[Service]
Type=oneshot
ExecStart=/bin/sh -c 'systemd-ask-password --timeout=0 "Please unlock disk skew-root:" > /run/skew-test-answer'

[Install]
WantedBy=sysinit.target
UNIT
chroot "$TARGET" systemctl enable skew-test-prompt.service

cleanup; mounted=()
cp -L "$TARGET/vmlinuz" "$OUT/vmlinuz"
cp -L "$TARGET/initrd.img" "$OUT/initrd.img"
rm -f "$OUT/root.img"
mkfs.ext4 -q -L skew-root -d "$TARGET" "$OUT/root.img" 3G
echo "built: $OUT/{vmlinuz,initrd.img,root.img}"
