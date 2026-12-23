#!/usr/bin/env bash
# Boot the test image from build-vm-image.sh in QEMU.
# Usage: distro/image/run-vm.sh [imagedir] [extra kernel args...]
# Environment: SKEW_VM_DISPLAY (default: gtk if available; "none" = headless,
# control through the monitor socket $DIR/monitor.sock), SKEW_VM_GPU
# (virtio-vga | VGA | ...), SKEW_VM_RES (e.g. 1920x1080, virtio-vga only).
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
DIR=${1:-$HERE/../../target/vm}; shift || true
GPU=${SKEW_VM_GPU:-virtio-vga}
DISPLAY_OPT=${SKEW_VM_DISPLAY:-gtk}
ACCEL=tcg; [ -w /dev/kvm ] && ACCEL=kvm
GPUDEV=$GPU
if [ "$GPU" = virtio-vga ] && [ -n "${SKEW_VM_RES:-}" ]; then
  GPUDEV="virtio-vga,xres=${SKEW_VM_RES%x*},yres=${SKEW_VM_RES#*x}"
fi
# console=tty1 only: plymouth falls back to text output when a serial console
# is the primary console, which would hide the splash under test.
exec qemu-system-x86_64 -machine q35,accel=$ACCEL -m 1536 -smp 2 \
  -kernel "$DIR/vmlinuz" -initrd "$DIR/initrd.img" \
  -append "root=/dev/vda rw quiet splash console=tty1 $*" \
  -drive file="$DIR/root.img",format=raw,if=virtio \
  -device "$GPUDEV" -display "$DISPLAY_OPT" \
  -monitor unix:"$DIR/monitor.sock",server,nowait -serial none -no-reboot
