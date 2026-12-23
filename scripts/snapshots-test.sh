#!/usr/bin/env bash
# End-to-end test of Skew's snapshots and rollback (D-022) on a real Btrfs
# file system in a loop device: installer layout, skew-snapshots-setup,
# snapper's APT hook, skew-rollback <n>, a "reboot" (remount from fstab),
# undo, clean and the refusal paths.
#
# Usage: sudo scripts/snapshots-test.sh <debian-13-rootfs>
#   The rootfs is copied, not changed. It needs snapper, btrfs-progs, dbus
#   and a working apt (network) for the APT hook check, e.g. the tree that
#   distro/packages/build-in-trixie.sh's install test leaves in
#   target/trixie-clean with `apt install snapper dbus` added.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
REPO=$(cd "$HERE/.." && pwd)
SRC=${1:?usage: $0 <debian-13-rootfs>}
[ "$(id -u)" = 0 ] || { echo "needs root (loop device, mount, chroot)" >&2; exit 1; }
for t in snapper btrfs dbus-daemon; do
  chroot "$SRC" sh -c "command -v $t" >/dev/null || { echo "$SRC lacks $t" >&2; exit 1; }
done

WORK=$(mktemp -d)
IMG=$WORK/btrfs.img
SYS=$WORK/sys
LOOP=
pass=0
ok() { echo "ok   $*"; pass=$((pass + 1)); }
fail() { echo "FAIL $*"; exit 1; }
in_sys() { chroot "$SYS" sh -c "$1"; }
tools() { chroot "$SRC" "$@"; } # btrfs-progs from the rootfs; the host may lack them

mount_sys() {
  mkdir -p "$SYS"
  mount -o subvol=@ "$LOOP" "$SYS"
  mount -o subvol=@home "$LOOP" "$SYS/home"
  mount -o subvol=@snapshots "$LOOP" "$SYS/.snapshots"
  mount -o subvol=@var_log "$LOOP" "$SYS/var/log"
  mount --bind /proc "$SYS/proc"
  mount --bind /dev "$SYS/dev"
  mount --bind /sys "$SYS/sys"
  mount -t tmpfs tmpfs "$SYS/run"
  mkdir -p "$SYS/run/dbus"
  in_sys 'dbus-daemon --system --fork'
}
reboot_sys() {
  in_sys 'kill $(cat /run/dbus/pid) 2>/dev/null; pkill snapperd 2>/dev/null; true'
  sleep 1
  umount -R "$SYS"
  mount_sys
}
cleanup() {
  set +e
  if [ -n "$LOOP" ]; then
    in_sys 'kill $(cat /run/dbus/pid) 2>/dev/null; pkill snapperd 2>/dev/null' 2>/dev/null
    sleep 1
    umount -R "$SYS" 2>/dev/null
    for m in "$SRC/mnt/skew-test-top" "$SRC/dev" "$SRC/proc"; do mountpoint -q "$m" && umount "$m"; done
    losetup -d "$LOOP"
  fi
  rm -rf "$WORK"
}
trap cleanup EXIT

# --- The installer's layout on a fresh Btrfs file system -------------------
truncate -s 8G "$IMG"
LOOP=$(losetup -f --show "$IMG")
mountpoint -q "$SRC/proc" || mount --bind /proc "$SRC/proc"
mountpoint -q "$SRC/dev" || mount --bind /dev "$SRC/dev"
tools mkfs.btrfs -q -f "$LOOP"
mkdir -p "$SRC/mnt/skew-test-top"
mount -o subvolid=5 "$LOOP" "$SRC/mnt/skew-test-top"
for v in @ @home @snapshots @var_log; do tools btrfs subvolume create "/mnt/skew-test-top/$v" >/dev/null; done
TOP=$SRC/mnt/skew-test-top
# cp -a, not tar: it keeps every symlink exactly (some tar wrappers rewrite
# links that point outside the archive).
for entry in "$SRC"/* "$SRC"/.[!.]*; do
  case ${entry##*/} in mnt|tmp|proc|dev|sys|run|'.[!.]*') continue ;; esac
  cp -a --one-file-system "$entry" "$TOP/@/"
done
mkdir -p "$TOP/@"/{.snapshots,tmp,proc,dev,sys,run,mnt}
chmod 1777 "$TOP/@/tmp"
cp -a "$TOP/@/var/log/." "$TOP/@var_log/" && find "$TOP/@/var/log" -mindepth 1 -delete
cp -a "$TOP/@/home/." "$TOP/@home/" && find "$TOP/@/home" -mindepth 1 -delete
uuid=$(blkid -s UUID -o value "$LOOP")
cat > "$TOP/@/etc/fstab" <<EOF
UUID=$uuid /           btrfs subvol=@,noatime          0 0
UUID=$uuid /home       btrfs subvol=@home,noatime      0 0
UUID=$uuid /.snapshots btrfs subvol=@snapshots,noatime 0 0
UUID=$uuid /var/log    btrfs subvol=@var_log,noatime   0 0
EOF
install -m 755 "$REPO/distro/snapshots/skew-snapshots-setup" "$REPO/distro/snapshots/skew-rollback" "$TOP/@/usr/sbin/"
cp -L /etc/resolv.conf "$TOP/@/etc/resolv.conf" 2>/dev/null || true
umount "$TOP"
mount_sys
ok "installer layout: @ @home @snapshots @var_log, fstab names subvol=@"

# --- Setup ----------------------------------------------------------------
in_sys 'skew-snapshots-setup --first-snapshot' >/dev/null
in_sys 'findmnt -n -o SOURCE /.snapshots' | grep -q '\[/@snapshots\]' || fail "/.snapshots is not @snapshots after setup"
in_sys 'btrfs subvolume list /' | grep -q 'path @/.snapshots' && fail "setup left a nested @/.snapshots"
in_sys 'snapper --no-dbus -c root list' | grep -q 'fresh install' || fail "no fresh-install snapshot"
in_sys 'skew-snapshots-setup' >/dev/null || fail "second setup run failed"
ok "skew-snapshots-setup: config, @snapshots stays mounted, fresh-install snapshot, idempotent"

# --- APT hook -------------------------------------------------------------
in_sys 'echo before > /etc/skew-marker; mkdir -p /home/tester; echo mine > /home/tester/notes'
in_sys 'DEBIAN_FRONTEND=noninteractive apt-get install -y -q --no-install-recommends sl >/dev/null 2>&1' \
  || fail "apt-get install sl failed (network?)"
pre=$(in_sys 'snapper --no-dbus -c root list' | awk -F'|' '$2 ~ /pre/ && $7 ~ /apt/ {gsub(/ /,"",$1); n=$1} END {print n}')
[ -n "$pre" ] || fail "snapper's APT hook made no pre snapshot"
ok "APT hook: apt install made pre/post snapshots (pre = $pre)"

# --- Rollback --------------------------------------------------------------
in_sys 'echo after > /etc/skew-marker; echo "log after" > /var/log/skew-test.log; echo "home after" >> /home/tester/notes'
# Roll back to the apt pre snapshot: the marker said "before" and sl was not
# installed yet; /home and /var/log must keep their newer content.
in_sys "skew-rollback $pre" >/dev/null
[ "$(in_sys 'cat /etc/skew-marker')" = after ] || fail "the running system changed before the reboot"
in_sys "skew-rollback $pre" >/dev/null 2>&1 && fail "a second rollback before the reboot was accepted"
in_sys 'skew-rollback clean' >/dev/null 2>&1 && fail "clean was accepted with a rollback pending"
ok "rollback pending: running system unchanged, second rollback and clean refused"

reboot_sys
[ "$(in_sys 'cat /etc/skew-marker')" = before ] || fail "after reboot the system was not rolled back"
in_sys 'dpkg-query -W -f="\${db:Status-Status}" sl 2>/dev/null' | grep -qx installed && fail "sl survived the rollback"
[ "$(in_sys 'tail -n 1 /home/tester/notes')" = "home after" ] || fail "/home was rolled back"
[ "$(in_sys 'cat /var/log/skew-test.log')" = "log after" ] || fail "/var/log was rolled back"
in_sys 'snapper --no-dbus -c root list' | grep -q "before rollback to $pre" || fail "no 'before rollback' snapshot"
ok "after reboot: system rolled back (sl gone), /home and /var/log kept, snapshots intact"

# --- Undo and clean ------------------------------------------------------------
in_sys 'skew-rollback undo' >/dev/null
reboot_sys
[ "$(in_sys 'cat /etc/skew-marker')" = after ] || fail "undo did not restore the replaced system"
in_sys 'dpkg-query -W -f="\${db:Status-Status}" sl' | grep -qx installed || fail "sl missing after undo"
in_sys 'snapper --no-dbus -c root create -d after-undo' || fail "snapper broken after undo"
ok "undo + reboot: replaced system back, snapper works"

in_sys 'skew-rollback clean' | grep -q deleted || fail "clean deleted nothing"
in_sys 'btrfs subvolume list /' | grep -Eq 'path @(rollback|undone)-' && fail "clean left old systems"
in_sys 'skew-rollback 99999' >/dev/null 2>&1 && fail "rollback to a missing snapshot was accepted"
in_sys 'skew-rollback 1x' >/dev/null 2>&1 && fail "a malformed argument was accepted"
ok "clean removes kept systems; missing snapshot and bad argument refused"

echo "snapshots-test: PASS ($pass checks)"
