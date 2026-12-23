#!/usr/bin/env bash
# Runtime test for org.skewlinux.Settings1 (settingsd/) on a private session bus,
# against a headless skew-compositor that reads the same compositor.toml:
# activation, typed Get/Set, validation, comment-preserving edits, live mode
# switch in the compositor, hand edits announced, exit with the bus.
# Needs: go, dbus-daemon, gdbus, python3.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build -q -p skew-compositor
work=$(mktemp -d)
chmod 700 "$work"
(cd settingsd && go build -o "$work/skew-settingsd" .)
comp=""
cleanup() {
  [ -n "$comp" ] && kill "$comp" 2>/dev/null || true
  rm -rf "$work"
}
trap cleanup EXIT
mkdir -p "$work/svc" "$work/config/skew"
sed "s#/usr/bin/skew-settingsd#$work/skew-settingsd#" \
  distro/session/dbus/org.skewlinux.Settings1.service >"$work/svc/org.skewlinux.Settings1.service"
cat >"$work/bus.conf" <<B
<busconfig><type>session</type><listen>unix:tmpdir=$work</listen><servicedir>$work/svc</servicedir>
<policy context="default"><allow send_destination="*" eavesdrop="true"/>
<allow eavesdrop="true"/><allow own="*"/></policy></busconfig>
B
conf=$work/config/skew/compositor.toml
printf '# my config\n[general]\nxwayland = false\nmode = "classic"  # keep me\n' >"$conf"

export XDG_RUNTIME_DIR=$work XDG_CONFIG_HOME=$work/config HOME=$work
unset DISPLAY WAYLAND_DISPLAY
target/debug/skew-compositor --backend headless --output 1280x720 >"$work/comp.log" 2>&1 &
comp=$!
for _ in $(seq 50); do ls "$work"/skew-*.sock >/dev/null 2>&1 && break; sleep 0.2; done

cat >"$work/run.sh" <<'R'
set -eu
call() { gdbus call --session --dest org.skewlinux.Settings1 --object-path /org/skewlinux/Settings1 --method "org.skewlinux.Settings1.$@"; }
fail() { echo "FAIL: $*"; exit 1; }
expect() { case "$2" in *"$3"*) echo "ok   $1" ;; *) fail "$1: got $2" ;; esac; }
export SKEW_SOCKET=$(ls "$WORK"/skew-*.sock)
layout() { "$BIN" msg state | python3 -c 'import json,sys; print(json.load(sys.stdin)["workspaces"][0]["layout"])'; }

gdbus monitor --session --dest org.skewlinux.Settings1 >"$WORK/monitor.txt" 2>&1 &
mon=$!
expect "activates; reads the file" "$(call Get general.mode)" "'classic'"
expect "unset keys report defaults" "$(call Get keybindings.preset)" "'skew'"
expect "compositor starts floating (classic)" "$(layout)" "floating"
call Set general.mode '<"tiling">' >/dev/null
grep -q '^mode = "tiling"  # keep me$' "$CONF" || fail "edit lost the comment: $(cat "$CONF")"
grep -q '^# my config$' "$CONF" || fail "edit lost the header comment"
echo "ok   Set edits one line, comments kept"
for _ in $(seq 20); do [ "$(layout)" = tiling ] && break; sleep 0.2; done
expect "compositor switches mode live" "$(layout)" "tiling"
call Set layout.outer_gap '<int32 12>' >/dev/null
expect "int setting (new table appended)" "$(call Get layout.outer_gap)" "12"
if call Set layout.outer_gap '<int32 900>' >/dev/null 2>&1; then fail "out-of-range accepted"; fi
if call Set general.mode '<"fancy">' >/dev/null 2>&1; then fail "bad enum accepted"; fi
if call Set general.terminal '<"foot\"; rm">' >/dev/null 2>&1; then fail "unsafe string accepted"; fi
echo "ok   invalid values rejected"
expect "Schema lists presets" "$(call Schema)" "skew,omarchy,hyprland,windows,macos"
sed -i 's/^mode = .*/mode = "modern"/' "$CONF"
sleep 2
expect "hand edit is read" "$(call Get general.mode)" "'modern'"
kill "$mon"
n=$(grep -c "Settings1.Changed" "$WORK/monitor.txt" || true)
[ "$n" -ge 3 ] || fail "expected Changed signals, saw $n"
echo "ok   Changed emitted ($n)"
R

BIN=$PWD/target/debug/skew-compositor WORK=$work CONF=$conf \
  dbus-run-session --config-file="$work/bus.conf" -- sh "$work/run.sh" >"$work/out.txt" 2>&1 &&
  status=0 || status=$?
grep -v -e "fd limit" -e "Activating service" -e "Successfully activated" -e "serving org" "$work/out.txt" || true
[ "$status" -eq 0 ] || { tail -5 "$work/comp.log"; exit "$status"; }
sleep 1.5
if pgrep -f "$work/skew-settingsd" >/dev/null; then
  echo "FAIL: skew-settingsd outlived its bus"
  exit 1
fi
echo "ok   service exited with the bus"
echo "settings-dbus-test: PASS"
