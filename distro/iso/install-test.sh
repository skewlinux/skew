#!/usr/bin/env bash
# Install the Skew live ISO onto a blank 25 GB disk in QEMU (TCG, no KVM
# needed), check the installed system offline, boot it, log in at the greeter
# and, with --rollback, roll a Btrfs install back. See install-test.py for how
# the installer is driven. A run takes well over half an hour without KVM.
#
# Usage: sudo distro/iso/install-test.sh [--fs ext4|btrfs] [--firmware bios|uefi]
#          [--rollback] [--from-disk] [iso]
# Needs root (loop mounts), qemu-system-x86, xorriso, btrfs-progs, python3-pil,
# about 8 GB free and, for UEFI, ovmf. Output: target/install-test/<firmware>-<fs>/.
# Environment: SKEW_TEST_DIR overrides the output directory.
# Prints PASS or FAIL. Exit status 0 on PASS, 1 on FAIL, 2 on a usage error.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../.." && pwd)
FS=ext4 FIRMWARE=bios ISO=
ARGS=()
while [ $# -gt 0 ]; do
  case $1 in
    --fs) FS=${2:?}; shift 2 ;;
    --firmware) FIRMWARE=${2:?}; shift 2 ;;
    --rollback|--from-disk) ARGS+=("$1"); shift ;;
    -*) echo "unknown option $1" >&2; exit 2 ;;
    *) ISO=$1; shift ;;
  esac
done
[ -n "$ISO" ] || ISO=$(ls -t "$ROOT"/target/iso/skew-linux-*-amd64.iso 2>/dev/null | head -1 || true)
[ -n "$ISO" ] && [ -r "$ISO" ] || { echo "no ISO given and none in target/iso (or not readable): $ISO" >&2; exit 2; }
[ "$(id -u)" = 0 ] || { echo "run as root (loop mounts)" >&2; exit 2; }
exec python3 "$HERE/install-test.py" "$ISO" --fs "$FS" --firmware "$FIRMWARE" \
  --out "${SKEW_TEST_DIR:-$ROOT/target/install-test/$FIRMWARE-$FS}" "${ARGS[@]}"
