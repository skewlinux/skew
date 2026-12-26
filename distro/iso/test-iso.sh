#!/usr/bin/env bash
# Boot a Skew live ISO in QEMU (headless, TCG: no KVM needed) and check that the
# Skew desktop appears. The screen is polled through the QEMU monitor with
# `screendump` every SKEW_TEST_INTERVAL seconds, up to SKEW_TEST_TIMEOUT seconds.
# Every screendump is kept as a PNG in the test directory for a human to look at.
#
# Usage: distro/iso/test-iso.sh [iso]    (default: newest target/iso/skew-linux-*.iso)
# Environment:
#   SKEW_TEST_TIMEOUT   seconds to wait for the desktop (default 900 = 15 minutes)
#   SKEW_TEST_INTERVAL  seconds between screendumps (default 30)
#   SKEW_TEST_DIR       where screendumps, the serial log and the monitor socket go
#                       (default: <iso directory>/test)
#   SKEW_TEST_MENU_DELAY seconds before Enter is sent to the boot menu (default 20)
# The boot menu waits for a key, so the script presses Enter once (sendkey ret).
# Prints PASS or FAIL. Exit status 0 on PASS, 1 on FAIL, 2 on a usage error.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../.." && pwd)
ISO=${1:-}
if [ -z "$ISO" ]; then
  ISO=$(ls -t "$ROOT"/target/iso/skew-linux-*-amd64.iso 2>/dev/null | head -1 || true)
fi
[ -n "$ISO" ] && [ -r "$ISO" ] || { echo "no ISO given and none in target/iso (or not readable): $ISO" >&2; exit 2; }
ISO=$(cd "$(dirname "$ISO")" && pwd)/$(basename "$ISO")
TIMEOUT=${SKEW_TEST_TIMEOUT:-900}
INTERVAL=${SKEW_TEST_INTERVAL:-30}
BOOT_MENU_DELAY=${SKEW_TEST_MENU_DELAY:-20}
DIR=${SKEW_TEST_DIR:-$(dirname "$ISO")/test}
mkdir -p "$DIR"
MON="$DIR/monitor.sock"
SERIAL="$DIR/serial.log"
rm -f "$MON" "$SERIAL"

# Screen check: see screen_is_desktop below.
ANALYZE="$HERE/analyze-screen.py"

# -cpu Nehalem (SSE4.2, no AVX): with -cpu max, TCG exposes AVX2 and Mesa's llvmpipe
# JIT segfaults in its gather code, which kills the compositor silently.
# No console= on the kernel line: plymouth falls back to text when a serial
# console is primary, which would hide the splash (distro/image/run-vm.sh).
qemu-system-x86_64 -machine q35,accel=tcg -cpu Nehalem -m 3072 -smp 2 \
  -cdrom "$ISO" -boot order=d \
  -device virtio-vga \
  -netdev user,id=net0 -device virtio-net-pci,netdev=net0 \
  -display none \
  -monitor unix:"$MON",server,nowait \
  -serial file:"$SERIAL" \
  -no-reboot &
QEMU_PID=$!
cleanup() {
  if kill -0 "$QEMU_PID" 2>/dev/null; then
    kill "$QEMU_PID" 2>/dev/null || true
    wait "$QEMU_PID" 2>/dev/null || true
  fi
}
trap cleanup EXIT

# Send one monitor command; the reply is read and discarded.
monitor() {
  python3 - "$MON" "$1" <<'PY'
import socket, sys, time
sock_path, command = sys.argv[1], sys.argv[2]
for _ in range(60):  # the socket appears a moment after QEMU starts
    try:
        s = socket.socket(socket.AF_UNIX)
        s.settimeout(15)
        s.connect(sock_path)
        break
    except OSError:
        s.close()
        time.sleep(1)
else:
    sys.exit("monitor socket never appeared")
s.recv(4096)  # greeting and prompt
s.sendall((command + "\n").encode())
time.sleep(1)
s.recv(4096)
s.close()
PY
}

# The ISO's boot menu waits for a key (a person at the console presses Enter):
# press it once, after the menu has had time to draw, to boot the default entry.
sleep "$BOOT_MENU_DELAY"
monitor "sendkey ret"
echo "boot menu: sent Enter (default entry)"

start=$(date +%s)
n=0
streak=0
result=FAIL
last_png=""
while :; do
  sleep "$INTERVAL"
  n=$((n + 1))
  now=$(date +%s)
  elapsed=$((now - start))
  if ! kill -0 "$QEMU_PID" 2>/dev/null; then
    echo "[$elapsed s] QEMU exited; see $SERIAL"
    break
  fi
  ppm="$DIR/screen-$(printf %03d "$n").ppm"
  png="$DIR/screen-$(printf %03d "$n").png"
  monitor "screendump $ppm" || { echo "[$elapsed s] screendump failed"; continue; }
  [ -s "$ppm" ] || { echo "[$elapsed s] no screendump written"; continue; }
  python3 -c 'from PIL import Image; import sys; Image.open(sys.argv[1]).save(sys.argv[2])' "$ppm" "$png"
  rm -f "$ppm"
  last_png=$png
  verdict=$(python3 "$ANALYZE" "$png" || true)
  echo "[$elapsed s] $(basename "$png"): ${verdict:-no verdict}"
  # Two desktop frames in a row (one interval apart): a single frame can be a transient.
  if [ "$verdict" = desktop ]; then
    streak=$((streak + 1))
    if [ "$streak" -ge 2 ]; then
      result=PASS
      break
    fi
  else
    streak=0
  fi
  if [ "$elapsed" -ge "$TIMEOUT" ]; then
    break
  fi
done

if [ -n "$last_png" ]; then
  cp -f "$last_png" "$DIR/final.png"
  echo "final screenshot: $DIR/final.png"
fi
echo "$result"
[ "$result" = PASS ]
