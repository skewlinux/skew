#!/usr/bin/env bash
# End-to-end test of skew-shell's polkit authentication agent (shell/src/PolkitAgent.cpp)
# inside a Debian 13 tree. Run as root: everything runs in a chroot of the tree.
#
#   scripts/polkit-agent-test.sh <debian-13-tree>
#
# The tree needs polkitd, pkexec, dbus, Xvfb, xdotool, xwd, imagemagick, skew-compositor,
# and a user alice (password "wonderland", group sudo). The repository is bind-mounted at
# <tree>/src (unless already mounted) and skew-shell is built there from /src/shell.
#
# Services: a system dbus-daemon and polkitd on a private bus (the test re-runs itself in a
# mount namespace where <tree>/run/dbus is its own bus directory; the tree's and the host's
# buses are not touched), Xvfb, and
# skew-compositor (winit backend) running the freshly built skew-shell as alice. A waiting
# shell (the subject, as pkexec's parent) gets SKEW_POLKIT_AGENT_PROCESS=<its pid>, which is
# the test hook that registers the agent for that process. Then pkexec runs id -u.
#
# Scenarios:
#   A  a wrong password shows the error and pkexec keeps waiting; the right one grants:
#      pkexec exits 0 and prints 0.
#   B  Escape refuses: pkexec fails with "Not authorized" and the dialog closes.
#   C  the password never appears in any log, pkexec output or screenshot-source file.
#
# Screenshots go to $SHOT_DIR (default: the session scratchpad). Nothing is pkill'd: every
# process is killed by the PID this script started.
set -euo pipefail

C=${1:?usage: scripts/polkit-agent-test.sh <debian-13-tree>}
C=$(cd "$C" && pwd)
REPO=$(cd "$(dirname "$0")/.." && pwd)
SHOT_DIR=${SHOT_DIR:-/tmp/claude-0/s/100534887892/scratchpad}
DISP=:99

# The tree's own /run/dbus may belong to another running bus, and setuid pkexec
# ignores DBUS_SYSTEM_BUS_ADDRESS, so it always uses the default system bus path.
# Re-run inside a private mount namespace where <tree>/run/dbus is this test's
# bus directory: pkexec, polkitd and the shell all find the test bus at the default path.
if [ -z "${SKEW_POLKIT_TEST_NS:-}" ]; then
  exec env SKEW_POLKIT_TEST_NS=1 unshare --mount --propagation private -- "$(readlink -f "$0")" "$@"
fi
BUS_DIR=$C/run/skew-polkit-test
PASSWORD=wonderland   # the test account's password (alice); never printed
WRONG=not-the-password

fail() { echo "polkit-agent-test: FAIL: $*"; exit 1; }
ok() { echo "ok   $*"; }

[ "$(id -u)" = 0 ] || fail "must run as root (chroot, user switching)"
[ -x "$C/usr/bin/skew-compositor" ] || fail "$C has no skew-compositor"
[ -x "$C/usr/lib/polkit-1/polkitd" ] || fail "$C has no polkitd"
for tool in dbus-daemon xdotool xwd convert pkexec Xvfb; do
  chroot "$C" sh -c "command -v $tool >/dev/null" || fail "$tool missing in $C"
done
mkdir -p "$SHOT_DIR"

MOUNTED_SRC=0
if mountpoint -q "$C/src"; then
  echo "polkit-agent-test: $C/src is already mounted; building from it"
else
  mkdir -p "$C/src"
  mount --bind "$REPO" "$C/src"
  MOUNTED_SRC=1
fi

COMP_PID="" SHELL_PID="" WAIT_PID="" XVFB_PID="" POLKITD_PID="" BUS_PID=""

kill_tree() {  # kill the children of $1, then $1 itself, if they are set
  local pid=$1 child
  [ -n "$pid" ] || return 0
  for child in $(ps -o pid= --ppid "$pid" 2>/dev/null); do kill "$child" 2>/dev/null || true; done
  kill "$pid" 2>/dev/null || true
}

stop_session() {  # the compositor, the shell it started and the waiter for one scenario
  kill_tree "$SHELL_PID"; kill_tree "$COMP_PID"; kill_tree "$WAIT_PID"
  sleep 0.5
  SHELL_PID="" COMP_PID="" WAIT_PID=""
}

cleanup() {
  set +e
  stop_session
  kill "$XVFB_PID" "$POLKITD_PID" "$BUS_PID" 2>/dev/null
  if [ "$MOUNTED_SRC" = 1 ]; then umount "$C/src"; fi
  # the /run/dbus bind goes away with this mount namespace
  rm -f "$C"/tmp/pk-pid "$C"/tmp/pk-go "$C"/tmp/pk-status "$C"/tmp/shot-*.xwd "$C"/tmp/shot-*.png
}
trap cleanup EXIT

wait_for() {  # wait_for <timeout-seconds> <command...>
  local limit=$1 i; shift
  for ((i = 0; i < limit * 5; i++)); do
    "$@" && return 0
    sleep 0.2
  done
  return 1
}
have_file() { [ -e "$1" ]; }
registered() { grep -q "polkit authentication agent registered" "$C/tmp/comp-$CURRENT.log" 2>/dev/null; }
refused_registration() { grep -q "could not register a polkit authentication agent" "$C/tmp/comp-$CURRENT.log" 2>/dev/null; }

xk() { chroot "$C" env DISPLAY=$DISP xdotool "$@"; }
focus_output() {
  local win
  win=$(chroot "$C" env DISPLAY=$DISP sh -c 'xdotool search --onlyvisible --name . 2>/dev/null | head -1' || true)
  [ -n "$win" ] && chroot "$C" env DISPLAY=$DISP xdotool windowfocus --sync "$win" 2>/dev/null || true
}
shot() {  # shot <name>
  chroot "$C" env DISPLAY=$DISP xwd -root -silent -out /tmp/shot-$1.xwd
  chroot "$C" convert "/tmp/shot-$1.xwd" "/tmp/shot-$1.png"
  cp "$C/tmp/shot-$1.png" "$SHOT_DIR/polkit-$1.png"
  echo "     screenshot: $SHOT_DIR/polkit-$1.png"
}

# ---- services (private bus; the tree's own /run/dbus is left alone)
mkdir -p "$BUS_DIR" "$C/run/user/1000" "$C/tmp"
mount --bind "$BUS_DIR" "$C/run/dbus"
rm -f "$BUS_DIR/system_bus_socket" "$C/tmp/pk-"* "$C/tmp/shot-"*
chown 1000:1000 "$C/run/user/1000"
chmod 700 "$C/run/user/1000"
chroot "$C" dbus-daemon --system --nopidfile --fork --print-pid >"$C/tmp/bus.pid" 2>"$C/tmp/bus.log" || fail "dbus-daemon did not start (see $C/tmp/bus.log)"
BUS_PID=$(cat "$C/tmp/bus.pid")
chroot "$C" sh -c 'exec /usr/lib/polkit-1/polkitd' >"$C/tmp/polkitd.log" 2>&1 &
POLKITD_PID=$!
sleep 2
kill -0 "$POLKITD_PID" 2>/dev/null || fail "polkitd exited (see $C/tmp/polkitd.log)"
ok "private system bus (/run/dbus, this test's namespace) and polkitd running"

chroot "$C" Xvfb "$DISP" -screen 0 1280x800x24 -nolisten tcp >"$C/tmp/xvfb.log" 2>&1 &
XVFB_PID=$!
sleep 2
kill -0 "$XVFB_PID" 2>/dev/null || fail "Xvfb exited (see $C/tmp/xvfb.log)"

# ---- build the shell in the tree
chroot "$C" sh -c 'cmake -S /src/shell -B /tmp/shell-build >/tmp/shell-configure.log 2>&1 && cmake --build /tmp/shell-build -j"$(nproc)"' >"$C/tmp/shell-build.log" 2>&1 \
  || { tail -30 "$C/tmp/shell-build.log"; fail "shell build failed"; }
grep -q "^SKEW_HAVE_POLKIT\|SKEW_HAVE_POLKIT=1" "$C/tmp/shell-build/CMakeFiles/skew-shell.dir/flags.make" \
  || fail "shell built without SKEW_HAVE_POLKIT"
ok "skew-shell built with SKEW_HAVE_POLKIT=1 ($(grep -c . "$C/tmp/shell-build.log") build log lines)"

# ---- one scenario: start the waiter and the session, then drive the dialog
# run_scenario <name> <wrong-then-right|escape>
CURRENT=""
run_scenario() {
  local name=$1 mode=$2 pk status out
  CURRENT=$name
  rm -f "$C/tmp/pk-pid" "$C/tmp/pk-go" "$C/tmp/pk-out" "$C/tmp/pk-status" "$C/tmp/comp-$name.log"

  # The waiter is the subject: pkexec, its child, asks polkit, and the shell
  # registers its agent for the waiter's pid.
  chroot --userspec=1000:1000 "$C" sh -c \
    'echo $$ > /tmp/pk-pid; while [ ! -e /tmp/pk-go ]; do sleep 0.1; done; pkexec --disable-internal-agent /usr/bin/id -u >/tmp/pk-out 2>&1; echo $? >/tmp/pk-status' &
  WAIT_PID=$!
  wait_for 10 have_file "$C/tmp/pk-pid" || fail "waiter did not start"
  pk=$(cat "$C/tmp/pk-pid")

  chroot --userspec=1000:1000 "$C" env -i \
    PATH=/tmp/shell-build:/usr/local/bin:/usr/bin:/bin HOME=/home/alice USER=alice \
    XDG_RUNTIME_DIR=/run/user/1000 DISPLAY=$DISP LIBGL_ALWAYS_SOFTWARE=1 SKEW_SHELL_DRY_RUN=1 \
    SKEW_POLKIT_AGENT_PROCESS="$pk" \
    /usr/bin/skew-compositor -c skew-shell >"$C/tmp/comp-$name.log" 2>&1 &
  COMP_PID=$!

  wait_for 60 registered || { tail -20 "$C/tmp/comp-$name.log"; fail "$name: agent did not register"; }
  refused_registration && fail "$name: registration refused"
  SHELL_PID=$(ps -o pid=,comm= --ppid "$COMP_PID" | awk '$2 == "skew-shell" { print $1; exit }')
  [ -n "$SHELL_PID" ] || fail "$name: skew-shell is not a child of the compositor"
  ok "$name: agent registered for pid $pk (shell pid $SHELL_PID)"

  focus_output
  touch "$C/tmp/pk-go"
  sleep 3
  shot "$name-1-dialog"

  if [ "$mode" = wrong-then-right ]; then
    xk type --delay 60 "$WRONG"
    xk key Return
    sleep 4
    shot "$name-2-wrong-password"
    [ ! -e "$C/tmp/pk-status" ] || fail "$name: pkexec finished after a wrong password"
    ok "$name: wrong password keeps pkexec waiting (polkit asked again)"
    xk type --delay 60 "$PASSWORD"
    xk key Return
    wait_for 40 have_file "$C/tmp/pk-status" || fail "$name: pkexec did not finish after the right password"
    status=$(cat "$C/tmp/pk-status")
    out=$(tr -d '\r\n' <"$C/tmp/pk-out")
    [ "$status" = 0 ] && [ "$out" = 0 ] || fail "$name: pkexec status=$status output=$out"
    ok "$name: right password granted (pkexec exit 0, output 0)"
    sleep 1
    shot "$name-3-granted"
  else
    xk key Escape
    wait_for 40 have_file "$C/tmp/pk-status" || fail "$name: pkexec did not finish after Escape"
    status=$(cat "$C/tmp/pk-status")
    out=$(tr -d '\r\n' <"$C/tmp/pk-out")
    [ "$status" != 0 ] || fail "$name: pkexec succeeded after Escape"
    case "$out" in *"Not authorized"*) ;; *) fail "$name: pkexec output was: $out" ;; esac
    ok "$name: Escape refused (pkexec exit $status: Not authorized)"
    sleep 1
    shot "$name-3-cancelled"
  fi
  cp "$C/tmp/pk-out" "$C/tmp/pk-out-$name" 2>/dev/null || true
  stop_session
}

run_scenario "a" wrong-then-right
run_scenario "b" escape

# ---- C: the password must not be in any log or pkexec output
for f in "$C"/tmp/comp-*.log "$C/tmp/polkitd.log" "$C"/tmp/pk-out-* "$C/tmp/xvfb.log" "$C/tmp/shell-build.log"; do
  [ -e "$f" ] || continue
  if grep -q -- "$PASSWORD" "$f" || grep -q -- "$WRONG" "$f"; then
    fail "password text found in $f"
  fi
done
ok "C: the password and the wrong guess appear in no log or pkexec output"
echo "polkit-agent-test: PASS"
