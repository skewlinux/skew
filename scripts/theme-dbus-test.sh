#!/bin/sh
# Runtime test for org.skewlinux.Theme1 (themed/src/service.rs) on a private
# session bus: D-Bus activation, properties, setters, validation, external edits,
# PropertiesChanged, and exit when the bus goes away. Needs dbus-daemon + gdbus.
set -eu
cd "$(dirname "$0")/.."
cargo build -q -p skew-themed
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/svc" "$work/home"
sed "s#/usr/bin/skew-themed#$PWD/target/debug/skew-themed#" \
  distro/session/dbus/org.skewlinux.Theme1.service >"$work/svc/org.skewlinux.Theme1.service"
cat >"$work/bus.conf" <<EOF
<busconfig><type>session</type><listen>unix:tmpdir=$work</listen>
<servicedir>$work/svc</servicedir>
<policy context="default"><allow send_destination="*" eavesdrop="true"/>
<allow eavesdrop="true"/><allow own="*"/></policy></busconfig>
EOF

cat >"$work/run.sh" <<'EOF'
set -eu
call() { gdbus call --session --dest org.skewlinux.Theme1 --object-path /org/skewlinux/Theme1 --method "$@"; }
get() { call org.freedesktop.DBus.Properties.Get org.skewlinux.Theme1 "$1"; }
fail() { echo "FAIL: $*"; exit 1; }
expect() { case "$2" in *"$3"*) echo "ok   $1" ;; *) fail "$1: got $2" ;; esac; }

gdbus monitor --session --dest org.skewlinux.Theme1 >"$WORK/monitor.txt" 2>&1 &
mon=$!
expect "activates on first call (default seed)" "$(get Seed)" "#FFB547"
call org.skewlinux.Theme1.SetColor '#3366CC' >/dev/null
expect "SetColor switches to colors mode" "$(get Mode)" "colors"
expect "SetColor stores the seed" "$(get Seed)" "#3366CC"
call org.skewlinux.Theme1.SetRoundness 0.4 >/dev/null
expect "SetRoundness" "$(get Roundness)" "0.4"
if call org.skewlinux.Theme1.SetRoundness 3.0 >/dev/null 2>&1; then fail "roundness 3.0 accepted"; fi
echo "ok   out-of-range roundness rejected"
call org.skewlinux.Theme1.SetWallpaper "$WALLPAPER" auto >/dev/null
expect "official wallpaper brings its palette" "$(get Name)" "Amber Horizon (Bird)"
expect "roundness survives a wallpaper change" "$(get Roundness)" "0.4"
sed -i 's/^motion = .*/motion = "reduced"/' "$HOME/.config/skew/theme.forma.toml"
sleep 2
expect "external edit is read" "$(get Motion)" "reduced"
expect "Wallpapers lists the official set" "$(call org.skewlinux.Theme1.Wallpapers)" "Amber Horizon (Bird)"
call org.skewlinux.Theme1.Reset >/dev/null
expect "Colors carries resolved roles" "$(get Colors)" "'on-surface'"
expect "Reset restores the default" "$(get Seed)" "#FFB547"
sleep 1
kill "$mon"
n="$(grep -c PropertiesChanged "$WORK/monitor.txt" || true)"
[ "$n" -ge 4 ] || fail "expected PropertiesChanged signals, saw $n"
echo "ok   PropertiesChanged emitted ($n)"
EOF

env -i PATH="$PATH" HOME="$work/home" WORK="$work" \
  WALLPAPER="$PWD/distro/wallpapers/images/amber-horizon-bird.jpg" \
  SKEW_WALLPAPER_DIRS="$PWD/distro/wallpapers/images" \
  dbus-run-session --config-file="$work/bus.conf" -- sh "$work/run.sh" >"$work/out.txt" 2>&1 &&
  status=0 || status=$?
grep -v -e "fd limit" -e "Activating service" -e "Successfully activated" -e "serving org" \
  -e "bus went away" "$work/out.txt" || true
[ "$status" -eq 0 ] || exit "$status"

# The service must not outlive its bus (it pings every 10 s).
sleep 11
if pgrep -f "$PWD/target/debug/skew-themed serve" >/dev/null; then
  echo "FAIL: skew-themed serve outlived the session bus"
  exit 1
fi
echo "ok   service exited with the bus"
echo "theme-dbus-test: PASS"
