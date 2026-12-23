#!/usr/bin/env bash
# Tests skew-session's mode loop and the os-session-select hook (D-029):
# desktop -> gaming -> desktop in one login, log out, the start-up crash
# fallback and gaming mode without skew-play. skew-compositor,
# gamescope-session-plus, steam and systemctl are stand-ins that record what
# ran; skew-session and os-session-select are the real scripts. What it does
# not cover: Steam and gamescope themselves (they need a GPU and a Steam
# account), and the systemd user service gamescope-session-plus starts.
# Usage: scripts/session-switch-test.sh
set -euo pipefail
REPO=$(cd "$(dirname "$0")/.." && pwd)
T=$(mktemp -d)
SESSION_PID=
cleanup() {
  [ -z "$SESSION_PID" ] || kill "$SESSION_PID" 2>/dev/null || true
  rm -rf "$T"
}
trap cleanup EXIT
pass=0
ok() { echo "ok   $*"; pass=$((pass + 1)); }
fail() { echo "FAIL $*"; echo "--- events"; cat "$T/events" 2>/dev/null; echo "--- session.log"; cat "$T/home/.local/state/skew/session.log" 2>/dev/null; exit 1; }

mkdir -p "$T/bin" "$T/home" "$T/run" "$T/gbin"
# A mode stand-in logs its start and runs until its quit file appears.
cat >"$T/bin/skew-compositor" <<EOF
#!/bin/sh
if [ "\${1:-}" = msg ]; then echo "msg \$2" >>"$T/events"; : >"$T/quit-desktop"; exit 0; fi
echo "desktop start mode=\$SKEW_SESSION_MODE type=\$XDG_SESSION_TYPE" >>"$T/events"
while [ ! -e "$T/quit-desktop" ]; do sleep 0.1; done
rm -f "$T/quit-desktop"; echo "desktop end" >>"$T/events"
EOF
cat >"$T/gbin/gamescope-session-plus" <<EOF
#!/bin/sh
echo "gaming start client=\$1 mode=\$SKEW_SESSION_MODE" >>"$T/events"
[ ! -e "$T/gaming-crash" ] || { echo "gaming crash" >>"$T/events"; exit 1; }
while [ ! -e "$T/quit-gaming" ]; do sleep 0.1; done
rm -f "$T/quit-gaming"; echo "gaming end" >>"$T/events"
EOF
cat >"$T/bin/steam" <<EOF
#!/bin/sh
echo "steam \$*" >>"$T/events"; : >"$T/quit-gaming"
EOF
cat >"$T/bin/systemctl" <<EOF
#!/bin/sh
echo "systemctl \$*" >>"$T/events"
EOF
chmod 755 "$T"/bin/* "$T"/gbin/*

export HOME=$T/home XDG_RUNTIME_DIR=$T/run DBUS_SESSION_BUS_ADDRESS=unix:path=/nonexistent
unset XDG_STATE_HOME SKEW_SESSION_MODE
BASE_PATH=/usr/bin:/bin
start_session() { # $1: PATH
  : >"$T/events"
  PATH=$1 sh "$REPO/distro/session/skew-session" & SESSION_PID=$!
}
wait_for() { # $1: event line, $2: what
  for _ in $(seq 100); do grep -qx "$1" "$T/events" && return 0; sleep 0.1; done
  fail "$2 (no '$1')"
}
wait_count() { # $1: event line, $2: how many times, $3: what
  for _ in $(seq 100); do [ "$(grep -cx "$1" "$T/events")" -ge "$2" ] && return 0; sleep 0.1; done
  fail "$3 ('$1' not seen $2 times)"
}
select_mode() { # $1: mode the caller runs in, $2: argument
  SKEW_SESSION_MODE=$1 PATH=$T/bin:$T/gbin:$BASE_PATH sh "$REPO/distro/play/os-session-select" "$2"
}
mode_file() { cat "$HOME/.local/state/skew/session-mode"; }

# 1. desktop -> gaming -> desktop in one login, then log out.
start_session "$T/bin:$T/gbin:$BASE_PATH"
wait_for "desktop start mode=desktop type=wayland" "the first login starts the desktop"
select_mode desktop gamescope
wait_for "msg quit" "Gaming Mode asks the compositor to quit"
wait_for "gaming start client=steam mode=gaming" "gaming mode starts after the desktop quits"
grep -qx "systemctl --user set-environment SKEW_SESSION_MODE=gaming" "$T/events" || fail "SKEW_SESSION_MODE not given to the systemd user environment"
[ "$(mode_file)" = gaming ] || fail "mode file is not gaming"
ok "Gaming Mode: desktop quits, gaming mode starts in the same login, mode remembered"

select_mode gaming plasma
wait_for "steam -shutdown" "Switch to Desktop shuts Steam down"
wait_count "desktop start mode=desktop type=wayland" 2 "the desktop starts again"
grep -qx "systemctl --user unset-environment SKEW_SESSION_MODE" "$T/events" || fail "SKEW_SESSION_MODE left in the systemd user environment"
[ "$(mode_file)" = desktop ] || fail "mode file is not desktop"
ok "Switch to Desktop (plasma): Steam shuts down, the desktop comes back"

select_mode desktop desktop
[ "$(grep -c '^msg quit' "$T/events")" = 1 ] || fail "selecting the running mode ended it"
: >"$T/quit-desktop" # log out: the compositor ends without the switch flag
wait "$SESSION_PID" || fail "skew-session exited non-zero on log out"
SESSION_PID=
ok "selecting the running mode does nothing; a plain log out ends the session"

# 2. The next login starts in the last mode used.
echo gaming >"$HOME/.local/state/skew/session-mode"
start_session "$T/bin:$T/gbin:$BASE_PATH"
wait_for "gaming start client=steam mode=gaming" "the next login starts in gaming mode"
select_mode gaming desktop
wait_for "desktop start mode=desktop type=wayland" "Switch to Desktop (desktop)"
: >"$T/quit-desktop"; wait "$SESSION_PID"; SESSION_PID=
ok "next login starts in the remembered mode"

# 3. Gaming mode failing at start-up falls back to the desktop.
echo gaming >"$HOME/.local/state/skew/session-mode"
: >"$T/gaming-crash"
start_session "$T/bin:$T/gbin:$BASE_PATH"
wait_for "gaming crash" "gaming mode starts"
wait_for "desktop start mode=desktop type=wayland" "a failing gaming mode falls back to the desktop"
[ "$(mode_file)" = desktop ] || fail "after the fallback the mode file is not desktop"
: >"$T/quit-desktop"; wait "$SESSION_PID"; SESSION_PID=
rm -f "$T/gaming-crash"
ok "gaming mode failing within a minute falls back to the desktop"

# 4. Without skew-play (no gamescope-session-plus) gaming mode is the desktop.
echo gaming >"$HOME/.local/state/skew/session-mode"
start_session "$T/bin:$BASE_PATH"
wait_for "desktop start mode=desktop type=wayland" "without skew-play the desktop starts"
: >"$T/quit-desktop"; wait "$SESSION_PID"; SESSION_PID=
ok "gaming mode without skew-play starts the desktop"

# 5. Outside skew-session the hook only records the choice; bad names refused.
out=$(PATH=$T/bin:$BASE_PATH sh "$REPO/distro/play/os-session-select" gamescope)
case $out in *"next login"*) ;; *) fail "outside a session: $out" ;; esac
[ "$(mode_file)" = gaming ] || fail "outside a session the choice was not recorded"
PATH=$T/bin:$BASE_PATH sh "$REPO/distro/play/os-session-select" windows95 2>/dev/null && fail "an unknown session name was accepted"
ok "outside skew-session the choice applies at the next login; unknown names refused"

echo "session-switch-test: PASS ($pass checks)"
