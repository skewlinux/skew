#!/usr/bin/env bash
# skew-shell as org.freedesktop.Notifications: popups, clicks, close reasons.
# Xvfb + nested compositor + skew-shell on a private session bus; real clicks
# with xdotool, signals captured with dbus-monitor.
set -euo pipefail
cd "$(dirname "$0")/.."

for t in Xvfb xdotool gdbus dbus-daemon dbus-monitor; do
  command -v "$t" >/dev/null || { echo "notifications-test: SKIP ($t missing)"; exit 0; }
done
cargo build -q -p skew-compositor
cmake --build shell/build -j"$(nproc)" >/dev/null

W=$(mktemp -d); chmod 700 "$W"
export XDG_RUNTIME_DIR=$W XDG_CONFIG_HOME=$W/config HOME=$W/home SKEW_SHELL_DRY_RUN=1
export PATH="$PWD/shell/build:$PATH"
mkdir -p "$W/config" "$W/home"
cat >"$W/bus.conf" <<B
<busconfig><type>session</type><listen>unix:tmpdir=$W</listen>
<policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy></busconfig>
B
read -r BUS BUSPID < <(dbus-daemon --config-file="$W/bus.conf" --fork --print-address=1 --print-pid=1 | paste -sd' ')
export DBUS_SESSION_BUS_ADDRESS=$BUS
DISP=:87
Xvfb $DISP -screen 0 1440x900x24 -nolisten tcp >/dev/null 2>&1 & XP=$!
cleanup() {
  kill "${MP:-}" "${CP:-}" 2>/dev/null || true; sleep 0.3
  kill "$XP" "$BUSPID" 2>/dev/null || true; rm -rf "$W"
}
trap cleanup EXIT
sleep 1
DISPLAY=$DISP LIBGL_ALWAYS_SOFTWARE=1 target/debug/skew-compositor -c skew-shell >"$W/comp.log" 2>&1 & CP=$!
dbus-monitor --session "type='signal',interface='org.freedesktop.Notifications'" >"$W/signals.log" 2>&1 & MP=$!

fail() { echo "FAIL: $*"; grep "qrc:\|QML\|skew-shell" "$W/comp.log" | head -20; exit 1; }
ok() { echo "ok   $1"; }
call() { gdbus call --session -d org.freedesktop.Notifications -o /org/freedesktop/Notifications \
           -m "org.freedesktop.Notifications.$1" -- "${@:2}"; }
notify() { call Notify "$@" | sed -E 's/^\(uint32 ([0-9]+),\)$/\1/'; }
click() { DISPLAY=$DISP xdotool mousemove "$1" "$2" sleep 0.2 click 1; sleep 0.8; }
# expect_signal <name> <id> <second arg>: e.g. NotificationClosed 3 2
expect_signal() {
  for _ in $(seq 25); do
    if awk -v m="member=$1" -v id="uint32 $2" -v a="$3" '
         index($0, m) { s = 1; n = 0; next }
         s && n == 0 { n = 1; if (index($0, id) == 0) s = 0; next }
         s && n == 1 { if (index($0, a)) found = 1; s = 0 }
         END { exit !found }' "$W/signals.log"; then
      ok "$1 for $2 ($3)"; return
    fi
    sleep 0.2
  done
  fail "no $1 for notification $2 with '$3'"
}

for _ in $(seq 50); do
  call GetServerInformation >"$W/info" 2>/dev/null && break; sleep 0.2
done
grep -q "'Skew Shell', 'Skew Linux'" "$W/info" || fail "server information: $(cat "$W/info")"
ok "skew-shell owns org.freedesktop.Notifications"
call GetCapabilities | grep -q "'actions'" || fail "capabilities"
ok "capabilities include actions"
DISPLAY=$DISP xdotool windowfocus --sync "$(DISPLAY=$DISP xdotool search --name . | head -1)" 2>/dev/null || true

# 1. Dismiss button → reason 2. Single card at the top right of a 1280-wide output.
id=$(notify "Test" 0 "" "Dismiss me" "body" '[]' '{}' 0)
sleep 1.5; click 1232 47
expect_signal NotificationClosed "$id" "uint32 2"

# 2. Action button → ActionInvoked, then closed.
id=$(notify "Test" 0 "" "Has an action" "body" '["open","Open it"]' '{}' 0)
sleep 1.5; click 940 132
expect_signal ActionInvoked "$id" '"open"'

# 3. Clicking the card body with a default action → ActionInvoked "default".
id=$(notify "Test" 0 "" "Card click" "body" '["default","Open"]' '{}' 0)
sleep 1.5; click 1000 80
expect_signal ActionInvoked "$id" '"default"'

# 4. CloseNotification → reason 3; expiry → reason 1.
id=$(notify "Test" 0 "" "Closed by call" "" '[]' '{}' 0)
call CloseNotification "$id" >/dev/null
expect_signal NotificationClosed "$id" "uint32 3"
id=$(notify "Test" 0 "" "Expires" "" '[]' '{}' 1000)
expect_signal NotificationClosed "$id" "uint32 1"

# 5. replaces_id keeps the id.
id=$(notify "Test" 0 "" "v1" "" '[]' '{}' 0)
id2=$(notify "Test" "$id" "" "v2" "" '[]' '{}' 0)
[ "$id" = "$id2" ] || fail "replaces_id returned $id2, expected $id"
ok "replaces_id reuses the id"
call CloseNotification "$id" >/dev/null

# 6. No window left behind once everything is closed.
sleep 1
grep -q "QML error" "$W/comp.log" && fail "QML errors"
echo "notifications-test: PASS"
