#!/usr/bin/env bash
# Exercise the Skew Plymouth theme in a real plymouthd using the X11 renderer
# (package plymouth-x11) inside a throwaway Xvfb display. Nothing is installed:
# the theme is staged in plymouthd's runtime theme dir (/run/plymouth/themes),
# which is a tmpfs, and selected with a fake kernel command line.
#
# Needs root (plymouthd), Xvfb, plymouth, plymouth-x11, xdotool, imagemagick.
# Usage: distro/plymouth/test-x11.sh [WxH] [outdir]
set -euo pipefail
RES=${1:-1920x1080}
OUT=${2:-$(mktemp -d)}
HERE=$(cd "$(dirname "$0")" && pwd)
DISP=${SKEW_TEST_DISPLAY:-:94}
STAGE=/run/plymouth/themes/skew
mkdir -p "$OUT"

[ "$(id -u)" = 0 ] || { echo "run as root (plymouthd needs it)"; exit 1; }
pgrep -x plymouthd >/dev/null && { echo "a plymouthd is already running; refusing"; exit 1; }

cleanup() {
  plymouth quit 2>/dev/null || true
  sleep 0.3; pkill -x plymouthd 2>/dev/null || true
  [ -n "${XVFB:-}" ] && kill "$XVFB" 2>/dev/null || true
  rm -rf "$STAGE"
}
trap cleanup EXIT

mkdir -p "$STAGE"
cp -r "$HERE/skew/." "$STAGE/"
sed -i "s#/usr/share/plymouth/themes/skew#$STAGE#" "$STAGE/skew.plymouth"

Xvfb "$DISP" -screen 0 "${RES}x24" -nolisten tcp &>/dev/null & XVFB=$!
sleep 1
export DISPLAY=$DISP
script -qfc "plymouthd --no-daemon --debug-file=$OUT/plymouthd.log --tty=\$(tty) --no-boot-log --graphical-boot \
  --kernel-command-line='splash plymouth.splash=skew plymouth.ignore-serial-consoles'" /dev/null &>/dev/null & PLY=$!
for _ in $(seq 50); do plymouth --ping 2>/dev/null && break; sleep 0.1; done
plymouth show-splash
shot() { sleep "$1"; import -display "$DISP" -window root "$OUT/$2.png"; echo "shot $2"; }

shot 0.6 intro-early
shot 1.6 intro-done
shot 1.0 loop
plymouth display-message --text="Starting Skew Linux…"
plymouth display-message --text="A start job is running for /dev/disk/by-uuid/…"
shot 0.4 messages
plymouth hide-message --text="A start job is running for /dev/disk/by-uuid/…"
# Password prompt: answer it through the X11 window, as a user would type.
plymouth ask-for-password --prompt="Please enter passphrase for disk Samsung SSD (luks-3f2a9c):" > "$OUT/answer.txt" & ASK=$!
sleep 0.5
WIN=$(xdotool search --name . 2>/dev/null | head -1 || true)
[ -n "$WIN" ] && xdotool windowfocus "$WIN" 2>/dev/null || true
xdotool type --delay 60 "hunter2"
shot 0.3 password
xdotool key Return
wait "$ASK" || true
shot 0.4 after-password
plymouth ask-question --prompt="Continue to recovery shell? [y/N]" > "$OUT/question.txt" & Q=$!
sleep 0.3; xdotool type y; shot 0.2 question; xdotool key Return; wait "$Q" || true
plymouth quit --retain-splash
shot 0.4 quit-retained
echo "password answer: $(cat "$OUT/answer.txt")  question answer: $(cat "$OUT/question.txt")"
grep -iE "error|unable|failed" "$OUT/plymouthd.log" | grep -v "ply-terminal\|tty\|console\|boot log\|serial" | head -n 20 || true
echo "output: $OUT"
