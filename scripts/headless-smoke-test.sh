#!/usr/bin/env bash
# Runtime smoke test for the headless backend: no X server, no GPU.
#
# Starts skew-compositor with two virtual outputs, then checks over IPC that
# (1) both outputs are advertised side by side, (2) a Wayland client maps and
# is laid out on the first output, (3) a layer-shell panel (waybar, if
# installed) gets a surface on each output, and (4) a live scale change
# re-packs the outputs. Requires: foot, python3; waybar + dbus-run-session optional.
#
# Usage: scripts/headless-smoke-test.sh [path/to/skew-compositor]
set -euo pipefail

if [ -z "${1:-}" ]; then cargo build -p skew-compositor --quiet; fi
BIN=${1:-target/debug/skew-compositor}
WORK=$(mktemp -d)
export XDG_RUNTIME_DIR=$WORK
export XDG_CONFIG_HOME=$WORK/config
CONF=$XDG_CONFIG_HOME/skew/compositor.toml
mkdir -p "$XDG_CONFIG_HOME/skew"
printf '[general]\nxwayland = false\n' > "$CONF"
chmod 700 "$WORK"
# No host display: the compositor must not need one.
unset DISPLAY WAYLAND_DISPLAY

cleanup() {
  kill "${COMP_PID:-}" 2>/dev/null || true
  pkill -f "app-id=skew-headless" 2>/dev/null || true
  wait 2>/dev/null || true
  rm -rf "$WORK"
}
trap cleanup EXIT

RUST_LOG=${RUST_LOG:-info} "$BIN" --backend headless --output 1920x1080 --output 1280x720 \
  -c "foot --app-id=skew-headless" >"$WORK/comp.log" 2>&1 &
COMP_PID=$!

for _ in $(seq 50); do
  SOCK=$(ls "$WORK"/skew-*.sock 2>/dev/null || true)
  [ -n "$SOCK" ] && break
  sleep 0.2
done
[ -n "${SOCK:-}" ] || { echo "FAIL: compositor did not start"; cat "$WORK/comp.log"; exit 1; }
export SKEW_SOCKET=$SOCK

python3 - "$BIN" "$WORK/comp.log" "$CONF" <<'PY'
import json, os, shutil, subprocess, sys, time
BIN, LOG, CONF = sys.argv[1:4]
SOCK = os.environ["SKEW_SOCKET"]

def msg(cmd):
    out = subprocess.run([BIN, "msg", *cmd.split()], capture_output=True, text=True, timeout=5)
    reply = json.loads(out.stdout)
    assert reply.get("ok"), f"{cmd}: {reply}"
    return reply

def settle(pred, what, timeout=10):
    end = time.time() + timeout
    while time.time() < end:
        s = msg("state")
        if pred(s):
            return s
        time.sleep(0.2)
    print(open(LOG).read()[-3000:])
    raise SystemExit(f"FAIL: timed out waiting for {what}: {json.dumps(msg('state'))[:1500]}")

geo = lambda s: [(o["name"], o["geometry"]) for o in s["outputs"]]
s = settle(lambda s: len(s["outputs"]) == 2, "two outputs")
assert geo(s) == [("HEADLESS-1", {"x": 0, "y": 0, "w": 1920, "h": 1080}),
                  ("HEADLESS-2", {"x": 1920, "y": 0, "w": 1280, "h": 720})], geo(s)
print("ok   two headless outputs, side by side")

win = lambda s: [w for ws in s["workspaces"] for w in ws["windows"]]
s = settle(lambda s: len(win(s)) == 1 and win(s)[0]["actual"], "foot mapped")
a = win(s)[0]["actual"]
assert a["x"] + a["w"] <= 1920 and a["y"] + a["h"] <= 1080, a
msg("layout tiling")
settle(lambda s: win(s)[0]["actual"] == win(s)[0]["target"], "tiled")
print("ok   client maps and is laid out on the first output (no renderer, frame callbacks flow)")

# Per-output workspaces: workspace 2 starts on the second output.
wsi = lambda s, n: next((w for w in s["workspaces"] if w["index"] == n), None)
inside = lambda r, o: o["x"] <= r["x"] and r["x"] + r["w"] <= o["x"] + o["w"] and r["y"] + r["h"] <= o["y"] + o["h"]
s = msg("state")
assert wsi(s, 1)["output"] == "HEADLESS-1" and wsi(s, 2)["output"] == "HEADLESS-2", s["workspaces"]
msg("workspace 2")
msg("spawn foot --app-id=skew-headless-2")
s = settle(lambda s: s["active_workspace"] == 2 and wsi(s, 2)["windows"] and wsi(s, 2)["windows"][0]["actual"]
           and wsi(s, 2)["windows"][0]["actual"] == wsi(s, 2)["windows"][0]["target"], "window on output 2")
h2 = s["outputs"][1]["geometry"]
assert inside(wsi(s, 2)["windows"][0]["actual"], h2), (wsi(s, 2), h2)
assert wsi(s, 1)["windows"][0]["actual"], "workspace 1 stays visible on output 1"
msg("workspace 3")
s = settle(lambda s: wsi(s, 3)["output"] == "HEADLESS-2" and wsi(s, 2)["output"] is None, "output 2 shows workspace 3")
assert wsi(s, 2)["windows"][0]["actual"] is None and wsi(s, 1)["windows"][0]["actual"], s["workspaces"]
msg("workspace 2")
msg("move-to-workspace 1")
s = settle(lambda s: len(wsi(s, 1)["windows"]) == 2 and all(w["actual"] == w["target"] for w in wsi(s, 1)["windows"]),
           "window moved to workspace 1")
h1 = s["outputs"][0]["geometry"]
assert all(inside(w["actual"], h1) for w in wsi(s, 1)["windows"]), wsi(s, 1)
print("ok   per-output workspaces: own workspace per output, switch/hide/move between outputs")

if shutil.which("waybar") and shutil.which("dbus-run-session"):
    # Started by the test, not the compositor, so point it at our socket.
    sock = SOCK.rsplit("/", 1)[1][len("skew-"):-len(".sock")]
    env = dict(os.environ, WAYLAND_DISPLAY=sock)
    # waybar needs a session bus; without X nothing autolaunches one.
    bar = subprocess.Popen(["dbus-run-session", "waybar"], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        s = settle(lambda s: {l["output"] for l in s["layers"]} == {"HEADLESS-1", "HEADLESS-2"},
                   "a waybar surface on each output")
        print("ok   layer-shell panel gets a surface on each output")
    finally:
        bar.terminate(); bar.wait()
else:
    print("skip waybar or dbus-run-session not installed")

open(CONF, "a").write("scale = 2\n")
s = settle(lambda s: s["output_scale"] == 2, "scale reload")
assert geo(s) == [("HEADLESS-1", {"x": 0, "y": 0, "w": 960, "h": 540}),
                  ("HEADLESS-2", {"x": 960, "y": 0, "w": 640, "h": 360})], geo(s)
s = settle(lambda s: all(w["actual"] == w["target"] for w in win(s)), "relayout at scale 2")
assert win(s)[0]["target"]["w"] <= 960, win(s)
print("ok   live scale change re-packs outputs and re-lays out windows")
theme_file = os.path.join(os.path.dirname(CONF), "theme.forma.toml")
s = msg("state")
assert s["theme"]["name"] == "Skew Amber" and s["theme"]["colors"]["surface"] == "#0E0E10", s["theme"]
open(theme_file, "w").write('name = "Blue"\nseed = "#3D7EFF"\nappearance = "light"\nroundness = 0.5\n')
s = settle(lambda s: s["theme"]["name"] == "Blue", "theme reload")
c = s["theme"]["colors"]
assert c["surface"] != "#0E0E10" and s["theme"]["roundness"] == 0.5, s["theme"]
open(theme_file, "w").write('mode = "neon"\n')
s = settle(lambda s: s["theme"]["error"], "invalid theme reported")
assert s["theme"]["name"] == "Blue" and s["theme"]["colors"] == c, "previous theme kept"
os.remove(theme_file)
s = settle(lambda s: s["theme"]["name"] == "Skew Amber" and not s["theme"]["error"], "default theme restored")
print("ok   theme file live reload, invalid file keeps previous theme, removal restores default")
msg("quit")
print("PASS")
PY
