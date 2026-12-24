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
ln -sfn ../usr/lib/os-release "$TARGET/etc/os-release"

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

# Optional: the compositor as a real DRM session (M3 test). Pass the binary in
# SKEW_VM_COMPOSITOR; boot with `skew.session` on the kernel command line.
if [ -n "${SKEW_VM_COMPOSITOR:-}" ]; then
  chroot "$TARGET" apt-get install -y -q --no-install-recommends \
    seatd libseat1 libinput10 libgbm1 libegl1 libegl-mesa0 libgles2 libgl1-mesa-dri \
    libxkbcommon0 xkb-data foot adwaita-icon-theme fonts-inter \
    xdg-desktop-portal xdg-desktop-portal-gtk xdg-desktop-portal-wlr
  install -m 755 "$SKEW_VM_COMPOSITOR" "$TARGET/usr/bin/skew-compositor"
  # skew-themed from the same cargo target dir, when built (theme exports at login).
  themed="$(dirname "$SKEW_VM_COMPOSITOR")/skew-themed"
  if [ -x "$themed" ]; then
    install -m 755 "$themed" "$TARGET/usr/bin/skew-themed"
    # org.skewlinux.Theme1: started by the session bus on first use.
    install -D -m 644 "$ROOT/distro/session/dbus/org.skewlinux.Theme1.service" \
      "$TARGET/usr/share/dbus-1/services/org.skewlinux.Theme1.service"
    # org.freedesktop.impl.portal.desktop.skew: portal Settings backend, same binary.
    install -D -m 644 "$ROOT/distro/session/dbus/org.freedesktop.impl.portal.desktop.skew.service" \
      "$TARGET/usr/share/dbus-1/services/org.freedesktop.impl.portal.desktop.skew.service"
    install -D -m 644 "$ROOT/distro/session/portal/skew.portal" \
      "$TARGET/usr/share/xdg-desktop-portal/portals/skew.portal"
    install -D -m 644 "$ROOT/distro/session/portal/skew-portals.conf" \
      "$TARGET/usr/share/xdg-desktop-portal/skew-portals.conf"
  fi
  chroot "$TARGET" systemctl enable seatd.service
  cat > "$TARGET/etc/systemd/system/skew-session.service" <<'UNIT'
[Unit]
Description=Skew compositor on tty1 (DRM backend test)
ConditionKernelCommandLine=skew.session
After=seatd.service plymouth-quit-wait.service systemd-user-sessions.service
Wants=seatd.service
Conflicts=getty@tty1.service

[Service]
Environment=XDG_RUNTIME_DIR=/run/skew LIBSEAT_BACKEND=seatd RUST_LOG=info
RuntimeDirectory=skew
RuntimeDirectoryMode=0700
TTYPath=/dev/tty1
StandardInput=tty
StandardOutput=append:/var/log/skew-session.log
StandardError=inherit
ExecStart=/usr/bin/skew-compositor --backend drm -c foot

[Install]
WantedBy=multi-user.target
UNIT
  chroot "$TARGET" systemctl enable skew-session.service
  install -m 755 "$ROOT/distro/session/skew-session" "$TARGET/usr/bin/skew-session"
  install -Dm 644 "$ROOT/distro/session/skew.desktop" "$TARGET/usr/share/wayland-sessions/skew.desktop"
  install -Dm 644 "$ROOT/distro/session/xdg/foot/foot.ini" "$TARGET/etc/xdg/skew/foot/foot.ini"

  # SKEW_VM_GREETD=1: log in through greetd as an ordinary user (PAM, logind),
  # the way a display manager starts the session. Test VM only: autologin.
  if [ "${SKEW_VM_GREETD:-0}" = 1 ]; then
    chroot "$TARGET" apt-get install -y -q --no-install-recommends \
      greetd dbus dbus-user-session libpam-systemd
    chroot "$TARGET" useradd -m -s /bin/bash skew
    echo "skew:skew" | chroot "$TARGET" chpasswd
    mkdir -p "$TARGET/home/skew/.config/skew"
    printf '[general]\nstartup = ["foot"]\n' > "$TARGET/home/skew/.config/skew/compositor.toml"
    chroot "$TARGET" chown -R skew:skew /home/skew/.config
    cat > "$TARGET/etc/greetd/config.toml" <<'GREETD'
[terminal]
vt = 7

[default_session]
# Absolute paths: greetd runs commands through /bin/sh with a PATH that lacks
# /usr/sbin, where agreety lives.
command = "/usr/sbin/agreety --cmd /usr/bin/skew-session"
user = "_greetd"

[initial_session]
command = "/usr/bin/skew-session"
user = "skew"
GREETD
    chroot "$TARGET" systemctl enable greetd.service
  fi
fi

cleanup; mounted=()
cp -L "$TARGET/vmlinuz" "$OUT/vmlinuz"
cp -L "$TARGET/initrd.img" "$OUT/initrd.img"
rm -f "$OUT/root.img"
mkfs.ext4 -q -L skew-root -d "$TARGET" "$OUT/root.img" 3G
echo "built: $OUT/{vmlinuz,initrd.img,root.img}"
