#!/usr/bin/env bash
# Runtime test for Skew Control's Appearance page (shell/qml/control/): runs
# skew-compositor nested in Xvfb with skew-shell and skew-control, the theme
# service on a private session bus, clicks the real controls with xdotool and
# checks what landed in theme.forma.toml (the page only changes what the service
# saved, so the file is the ground truth).
#
# Usage: scripts/control-smoke-test.sh
# Needs: Xvfb, xdotool, dbus-daemon, a built shell (cmake --build shell/build).
# Set SKEW_SAVE_SCREENSHOTS=/dir for PNGs (needs xwd + ImageMagick convert).
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build -q -p skew-compositor -p skew-themed
[ -x shell/build/skew-control ] || { echo "build the shell first (cmake --build shell/build)"; exit 1; }

W=$(mktemp -d)
chmod 700 "$W"
XP="" CP="" BUSPID=""
cleanup() {
  [ -n "$CP" ] && kill "$CP" 2>/dev/null || true
  [ -n "$XP" ] && kill "$XP" 2>/dev/null || true
  [ -n "$BUSPID" ] && kill "$BUSPID" 2>/dev/null || true
  pkill -f "$PWD/target/debug/skew-themed serve" 2>/dev/null || true
  pkill -f "$W/skew-settingsd" 2>/dev/null || true
  rm -rf "$W"
}
trap cleanup EXIT

export XDG_RUNTIME_DIR=$W XDG_CONFIG_HOME=$W/config HOME=$W/home SKEW_SHELL_DRY_RUN=1
export PATH="$PWD/shell/build:$PATH" LIBGL_ALWAYS_SOFTWARE=1
export SKEW_WALLPAPER_DIRS=$PWD/distro/wallpapers/images
mkdir -p "$W/config" "$W/home" "$W/svc"
sed "s#/usr/bin/skew-themed#$PWD/target/debug/skew-themed#" \
  distro/session/dbus/org.skewlinux.Theme1.service >"$W/svc/org.skewlinux.Theme1.service"
(cd settingsd && go build -o "$W/skew-settingsd" .)
sed "s#/usr/bin/skew-settingsd#$W/skew-settingsd#" \
  distro/session/dbus/org.skewlinux.Settings1.service >"$W/svc/org.skewlinux.Settings1.service"
cat >"$W/bus.conf" <<EOF
<busconfig><type>session</type><listen>unix:tmpdir=$W</listen><servicedir>$W/svc</servicedir>
<policy context="default"><allow send_destination="*" eavesdrop="true"/>
<allow eavesdrop="true"/><allow own="*"/></policy></busconfig>
EOF
{ read -r DBUS_SESSION_BUS_ADDRESS; read -r BUSPID; } < <(dbus-daemon --config-file="$W/bus.conf" --fork --print-address=1 --print-pid=1)
export DBUS_SESSION_BUS_ADDRESS

DISPLAY_NUM=:$((90 + RANDOM % 9))
Xvfb "$DISPLAY_NUM" -screen 0 1280x800x24 -nolisten tcp >/dev/null 2>&1 &
XP=$!
sleep 1
DISPLAY=$DISPLAY_NUM target/debug/skew-compositor -c skew-shell -c skew-control >"$W/comp.log" 2>&1 &
CP=$!
export DISPLAY=$DISPLAY_NUM
theme="$XDG_CONFIG_HOME/skew/theme.forma.toml"

fail() { echo "FAIL: $*"; grep "qrc:\|QML" "$W/comp.log" | head -20; exit 1; }
shot() {
  [ -n "${SKEW_SAVE_SCREENSHOTS:-}" ] || return 0
  mkdir -p "$SKEW_SAVE_SCREENSHOTS"
  xwd -root -silent | convert xwd:- "$SKEW_SAVE_SCREENSHOTS/control-$1.png"
}
# Polls the theme file for a line (the service writes asynchronously).
expect() {
  for _ in $(seq 30); do
    grep -qx "$2" "$theme" 2>/dev/null && { echo "ok   $1"; return; }
    sleep 0.2
  done
  fail "$1: expected '$2' in theme file, got: $(tr '\n' ' ' <"$theme" 2>/dev/null)"
}
click() { xdotool mousemove "$1" "$2" click 1; sleep 0.8; }

sleep 8
# Bare Xvfb has no window manager: give the nested compositor's X window the
# keyboard so typed text reaches Wayland clients.
xdotool windowfocus --sync "$(xdotool search --name . | head -1)" 2>/dev/null || true
grep -q "QML.*Error\|is not a type\|ReferenceError" "$W/comp.log" && fail "QML errors at startup"
# Maximise (double-click the compositor title bar) for a known layout.
xdotool mousemove 300 15 click --repeat 2 --delay 80 1
sleep 2
shot start

click 508 209; expect "Light appearance" 'appearance = "light"'
click 729 273; expect "teal accent preset" 'seed = "#2BB3A3"'
expect "accent switches to colors mode" 'mode = "colors"'
click 661 337; expect "Expressive style" 'variant = "expressive"'
xdotool mousemove 591 447 mousedown 1 mousemove 520 447 mousemove 470 447 mousemove 440 447 mouseup 1
expect "roundness slider (one write per drag)" 'roundness = 0.15'
click 455 505; expect "motion Off" 'motion = "off"'
click 893 273
xdotool type --delay 50 '3366CC'
xdotool key Return
expect "custom hex accent" 'seed = "#3366CC"'
shot controls
# The first wallpaper tile sits below the fold: scroll, then pick it.
xdotool mousemove 700 500
for _ in 1 2 3 4 5; do xdotool click 5; sleep 0.1; done
sleep 1
click 370 420
for _ in $(seq 30); do grep -q '^wallpaper = ' "$theme" && grep -q '^name = ' "$theme" && break; sleep 0.2; done
grep -q '^name = ' "$theme" || fail "wallpaper tile click did not apply a palette"
echo "ok   wallpaper tile applies its palette ($(grep '^name = ' "$theme"))"
expect "roundness survives a wallpaper change" 'roundness = 0.15'
shot wallpaper

# Desktop page (org.skewlinux.Settings1 → compositor.toml).
conf="$XDG_CONFIG_HOME/skew/compositor.toml"
expect_conf() {
  for _ in $(seq 30); do
    grep -qx "$2" "$conf" 2>/dev/null && { echo "ok   $1"; return; }
    sleep 0.2
  done
  fail "$1: expected '$2' in compositor.toml, got: $(tr '\n' ' ' <"$conf" 2>/dev/null)"
}
# Keyboard page.
click 110 205
click 267 247; expect_conf "Keyboard page: Omarchy preset" 'preset = "omarchy"'
shot keyboard
# Desktop page last: Tiling re-lays out this very window.
click 110 165
click 613 190; expect_conf "Desktop page: Tiling mode" 'mode = "tiling"'
sleep 2; shot desktop  # the compositor polls the file once a second
echo "control-smoke-test: PASS"
