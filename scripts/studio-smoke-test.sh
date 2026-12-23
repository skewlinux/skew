#!/usr/bin/env bash
# Runtime test for Skew Studio (shell/qml/studio/): runs skew-compositor nested
# in Xvfb with skew-shell and skew-studio, clicks the real controls with xdotool
# and checks what the real `skew` CLI says afterwards. Podman, pkcon and the
# terminal are stubs that only record what they were asked to do.
#
# Usage: scripts/studio-smoke-test.sh
# Needs: Xvfb, xdotool, dbus-daemon, a built shell (cmake --build shell/build).
# Set SKEW_SAVE_SCREENSHOTS=/dir for PNGs (needs xwd + ImageMagick convert).
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build -q -p skew-compositor -p skew-themed -p skew-cli
[ -x shell/build/skew-studio ] || { echo "build the shell first (cmake --build shell/build)"; exit 1; }

W=$(mktemp -d)
chmod 700 "$W"
XP="" CP="" TP="" BUSPID=""
cleanup() {
  for pid in "$CP" "$TP" "$XP" "$BUSPID"; do
    [ -n "$pid" ] && kill "$pid" 2>/dev/null || true
  done
  sleep 1
  [ -n "${W:-}" ] && rm -rf "${W:?}"
}
trap cleanup EXIT

export XDG_RUNTIME_DIR=$W XDG_CONFIG_HOME=$W/config HOME=$W/home SKEW_SHELL_DRY_RUN=1
unset XDG_DATA_HOME
export LIBGL_ALWAYS_SOFTWARE=1 SKEW_WALLPAPER_DIRS=$PWD/distro/wallpapers/images
mkdir -p "$W/config/skew" "$W/home" "$W/bin" "$W/podman" "$W/shop/.skew" "$W/blog" "$W/home/My App"

# Stubs. A "container" is a file holding its state.
cat >"$W/bin/podman" <<STUB
#!/bin/sh
case "\$1" in
  run) echo running > "$W/podman/\$4" ;;
  rm) rm -f "$W/podman/\$3" ;;
  container) cat "$W/podman/\$5" 2>/dev/null || exit 1 ;;
  *) exit 125 ;;
esac
STUB
cat >"$W/bin/pkcon" <<STUB
#!/bin/sh
echo "\$*" > "$W/pkcon.args"
printf '#!/bin/sh\n' > "$W/bin/go"
chmod +x "$W/bin/go"
STUB
cat >"$W/bin/fake-terminal" <<STUB
#!/bin/sh
pwd > "$W/terminal.cwd"
STUB
chmod +x "$W/bin/podman" "$W/bin/pkcon" "$W/bin/fake-terminal"
export TERMINAL=fake-terminal
# A short PATH, so that Go is missing until the pkcon stub "installs" it.
export PATH="$W/bin:$PWD/shell/build:$PWD/target/debug:/usr/bin:/bin"

cat >"$W/shop/.skew/project.toml" <<'PROJECT'
name = "shop"
toolchains = ["python", "go"]
created = "2026-01-02"

[[services]]
name = "db"
image = "docker.io/library/postgres:16"
ports = ["5432:5432"]

[services.env]
POSTGRES_PASSWORD = "never-shown"

[[services]]
name = "cache"
image = "docker.io/library/redis:7"
ports = ["6379:6379"]
PROJECT
printf '[recent]\npaths=%s, %s\n' "$W/shop" "$W/blog" >"$W/config/skew/studio.ini"

cat >"$W/bus.conf" <<BUS
<busconfig><type>session</type><listen>unix:tmpdir=$W</listen>
<policy context="default"><allow send_destination="*" eavesdrop="true"/>
<allow eavesdrop="true"/><allow own="*"/></policy></busconfig>
BUS
{ read -r DBUS_SESSION_BUS_ADDRESS; read -r BUSPID; } < <(dbus-daemon --config-file="$W/bus.conf" --fork --print-address=1 --print-pid=1)
export DBUS_SESSION_BUS_ADDRESS
skew-themed serve >"$W/themed.log" 2>&1 &
TP=$!

DISPLAY_NUM=""
for n in $(seq 70 79); do
  [ -e "/tmp/.X$n-lock" ] || { DISPLAY_NUM=:$n; break; }
done
[ -n "$DISPLAY_NUM" ] || { echo "no free X display"; exit 1; }
Xvfb "$DISPLAY_NUM" -screen 0 1280x800x24 -nolisten tcp >/dev/null 2>&1 &
XP=$!
sleep 1
DISPLAY=$DISPLAY_NUM target/debug/skew-compositor -c skew-shell -c skew-studio >"$W/comp.log" 2>&1 &
CP=$!
export DISPLAY=$DISPLAY_NUM

qml_errors() { grep -q "QML.*Error\|is not a type\|ReferenceError\|TypeError\|qrc:/qml" "$W/comp.log"; }
shot() {
  [ -n "${SKEW_SAVE_SCREENSHOTS:-}" ] || return 0
  mkdir -p "$SKEW_SAVE_SCREENSHOTS"
  xwd -root -silent | convert xwd:- "$SKEW_SAVE_SCREENSHOTS/studio-$1.png"
}
fail() { echo "FAIL: $*"; grep "qrc:\|QML" "$W/comp.log" | head -20; shot failure; exit 1; }
# Polls until the command succeeds.
expect() {
  local what=$1
  shift
  for _ in $(seq 50); do
    "$@" >/dev/null 2>&1 && { echo "ok   $what"; return; }
    sleep 0.2
  done
  fail "$what"
}
trust_is() { skew status --json "$W/shop" | grep -q "\"trust\":\"$1\""; }
both_running() { [ "$(cat "$W"/podman/skew-shop-*-db "$W"/podman/skew-shop-*-cache)" = $'running\nrunning' ]; }
none_left() { [ -z "$(ls "$W/podman")" ]; }
export_exists() { [ -s "$(ls "$W"/shop-*.tar.gz)" ]; }
click() { xdotool mousemove "$1" "$2" click 1; sleep 1.5; }

sleep 8
xdotool windowfocus --sync "$(xdotool search --name . | head -1)" 2>/dev/null || true
qml_errors && fail "QML errors at startup"
# Maximise (double-click the compositor title bar) for a known layout.
xdotool mousemove 300 15 click --repeat 2 --delay 80 1
sleep 2
shot list

click 100 304                      # the first recent project
shot untrusted
trust_is untrusted || fail "the project should start untrusted"
click 1162 231                     # Trust this project
expect "Trust button trusts the project" trust_is trusted
sleep 1
shot trusted
click 1100 460                     # Start all
expect "Start all runs both services" both_running
shot running
click 1200 460                     # Stop all
expect "Stop all removes them" none_left
click 1182 311                     # Install missing…
shot install-confirm
[ ! -e "$W/pkcon.args" ] || fail "pkcon ran before the confirmation"
click 801 445                      # Install
expect "confirmed install runs pkcon non-interactively" grep -qx -- "-y install golang-go" "$W/pkcon.args"
sleep 1
click 347 151                      # Open terminal here
expect "Open terminal here starts a terminal in the project" grep -qx "$W/shop" "$W/terminal.cwd"
sleep 1
click 473 151                      # Export…
shot export-dialog
click 801 561                      # Export
expect "Export writes the archive" export_exists
sleep 1
shot exported
# A changed project file loses trust; Refresh shows it.
sed -i 's/postgres:16/postgres:17/' "$W/shop/.skew/project.toml"
click 563 151                      # Refresh
shot changed
trust_is changed || fail "editing project.toml should revoke trust"
# Edited again behind the page's back: trusting what is on screen must fail.
sed -i 's/postgres:17/postgres:18/' "$W/shop/.skew/project.toml"
click 1162 285                     # Trust this project
shot stale
trust_is changed || fail "trusted a project.toml that was never shown"
echo "ok   Trust refuses a file that changed after it was shown"
grep -q never-shown "$W/themed.log" "$W/comp.log" && fail "an env value was logged"
click 1162 310                     # Trust what is shown now
expect "Trusting the reviewed file works" trust_is trusted
sleep 1
click 1176 231                     # Revoke trust
expect "Revoke trust untrusts the project" trust_is untrusted

# New project: pick a folder in the dialog, then create it.
click 127 175                      # New project…
sleep 2
shot new-folder
click 801 561                      # Choose (the only folder in home is selected)
shot new-project
click 459 408                      # rust
click 774 491                      # Create project
created() { grep -qx 'name = "my-app"' "$W/home/My App/.skew/project.toml" && grep -qx 'toolchains = \["rust"\]' "$W/home/My App/.skew/project.toml"; }
expect "New project runs skew init with the ticked toolchain" created
sleep 1
shot created

cp "$W"/shop-*.tar.gz "$W/home/"
click 127 223                      # Restore…
sleep 2
shot restore-archive
click 440 303                      # the archive
click 801 561                      # Choose
sleep 1
click 801 561                      # Choose the folder to restore into ("My App")
shot restore-name
click 795 451                      # Restore
expect "Restore unpacks the archive" test -f "$W/home/My App/shop/.skew/project.toml"
restored_untrusted() { skew status --json "$W/home/My App/shop" | grep -q '"trust":"untrusted"'; }
expect "the restored project is not trusted" restored_untrusted
sleep 1
shot restored

click 100 424                      # "blog": a folder without a project
shot no-project
qml_errors && fail "QML errors while running"
echo "studio-smoke-test: PASS"
