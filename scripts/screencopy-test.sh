#!/usr/bin/env bash
# Runtime test for the wlr-screencopy (version 3) implementation.
#
# Starts skew-compositor nested inside a headless X server (Xvfb) with foot,
# takes screenshots with grim (whole output and a region), and checks that
# (1) the output size is right, (2) the image is not a flat colour, (3) the
# region has the requested size, (4) the compositor did not panic, and
# (5) the image is upright: it matches an X screenshot of the same window
# better than its own flipped copy does.
# Requires: Xvfb, grim, xwd, ImageMagick (identify, convert, compare), xdotool,
# foot, python3, Mesa (llvmpipe).
#
# Usage: scripts/screencopy-test.sh [path/to/skew-compositor]
# Set SKEW_SCREENCOPY_OUT to keep the PNGs (default: deleted on exit).
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
if [ -z "${1:-}" ]; then cargo build -p skew-compositor --quiet --manifest-path "$ROOT/Cargo.toml"; fi
BIN=$(realpath "${1:-$ROOT/target/debug/skew-compositor}")
DISP=${SKEW_TEST_DISPLAY:-:96}
SCREEN=1280x800
WORK=$(mktemp -d)
OUT=${SKEW_SCREENCOPY_OUT:-$WORK/out}
mkdir -p "$OUT"
export XDG_RUNTIME_DIR=$WORK
export XDG_CONFIG_HOME=$WORK/config
mkdir -p "$XDG_CONFIG_HOME/skew"
chmod 700 "$WORK"

cleanup() {
  kill "${COMP_PID:-}" "${XVFB_PID:-}" 2>/dev/null || true
  wait 2>/dev/null || true
  rm -rf "$WORK"
}
trap cleanup EXIT

fail() {
  echo "FAIL: $*"
  tail -n 40 "$WORK/comp.log" 2>/dev/null || true
  exit 1
}

Xvfb "$DISP" -screen 0 "${SCREEN}x24" -nolisten tcp >"$WORK/xvfb.log" 2>&1 &
XVFB_PID=$!
sleep 1

DISPLAY=$DISP LIBGL_ALWAYS_SOFTWARE=1 RUST_LOG=${RUST_LOG:-info} \
  "$BIN" -c foot >"$WORK/comp.log" 2>&1 &
COMP_PID=$!

# The IPC socket and the Wayland socket both appear once the compositor is up.
for _ in $(seq 100); do
  SOCK=$(ls "$WORK"/skew-*.sock 2>/dev/null || true)
  WAYLAND=$(ls "$WORK"/wayland-* 2>/dev/null | grep -v '\.lock$' | head -1 || true)
  [ -n "$SOCK" ] && [ -n "$WAYLAND" ] && break
  sleep 0.2
done
[ -n "${SOCK:-}" ] && [ -n "${WAYLAND:-}" ] || fail "compositor did not start"
export SKEW_SOCKET=$SOCK
export WAYLAND_DISPLAY=$(basename "$WAYLAND")
export DISPLAY=$DISP

# Wait for foot to map its window (the compositor reports it over IPC).
mapped=0
for _ in $(seq 100); do
  if "$BIN" msg state | python3 -c '
import json, sys
s = json.load(sys.stdin)
sys.exit(0 if any(w["actual"] for ws in s["workspaces"] for w in ws["windows"]) else 1)
' 2>/dev/null; then
    mapped=1
    break
  fi
  sleep 0.2
done
[ "$mapped" = 1 ] || fail "foot did not map a window"
sleep 1  # let foot draw its first frame

grim "$OUT/full.png" || fail "grim could not capture the output"
size=$(identify -format '%wx%h' "$OUT/full.png")
[ "$size" = "$SCREEN" ] || fail "output capture is $size, expected $SCREEN"
echo "ok   grim captured the output: $size"

sd=$(convert "$OUT/full.png" -format '%[fx:standard_deviation]' info:)
awk -v v="$sd" 'BEGIN { exit !(v > 0.01) }' || fail "output capture is flat (stddev $sd)"
echo "ok   output capture is not flat (stddev $sd)"

grim -g "10,10 200x100" "$OUT/region.png" || fail "grim could not capture a region"
rsize=$(identify -format '%wx%h' "$OUT/region.png")
[ "$rsize" = "200x100" ] || fail "region capture is $rsize, expected 200x100"
echo "ok   grim captured a 200x100 region"

if grep -qi "panicked" "$WORK/comp.log"; then fail "compositor panicked"; fi
echo "ok   compositor log has no panics"

# Orientation: X screenshot of the compositor window, cropped to its content.
win=$(xdotool search --name '^Skew \(nested\)$' | head -1)
[ -n "$win" ] || fail "nested compositor window not found"
eval "$(xdotool getwindowgeometry --shell "$win")"
xwd -root -silent | convert xwd:- -crop "${WIDTH}x${HEIGHT}+${X}+${Y}" +repage "$OUT/xorg.png"
xsize=$(identify -format '%wx%h' "$OUT/xorg.png")
[ "$xsize" = "$size" ] || fail "X window is $xsize, grim gave $size"
convert "$OUT/full.png" -flip "$OUT/full_flipped.png"

score() {
  compare -metric RMSE "$1" "$2" null: 2>&1 | sed -n 's/.*(\(.*\))$/\1/p' || true
}
upright=$(score "$OUT/full.png" "$OUT/xorg.png")
flipped=$(score "$OUT/full_flipped.png" "$OUT/xorg.png")
[ -n "$upright" ] && [ -n "$flipped" ] || fail "RMSE comparison failed"
echo "info RMSE vs X screenshot: upright $upright, flipped $flipped"
awk -v u="$upright" -v f="$flipped" 'BEGIN { exit !(u + 0 < f + 0) }' \
  || fail "grim's image is not upright (upright $upright, flipped $flipped)"
echo "ok   grim's image is upright (matches the X screenshot better than its flipped copy)"

echo "screencopy-test: PASS"
