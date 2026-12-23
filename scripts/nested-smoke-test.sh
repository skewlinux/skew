#!/usr/bin/env bash
# Runtime smoke test for milestone M1.
#
# Starts skew-compositor nested inside a headless X server (Xvfb), launches
# real Wayland clients, then drives layout switches over the IPC socket and
# checks that (1) clients are arranged as requested, (2) floating geometry is
# restored after a tiling round trip, and (3) the client processes survive
# every switch. Requires: Xvfb, foot, weston-terminal, python3, Mesa (llvmpipe).
#
# Usage: scripts/nested-smoke-test.sh [path/to/skew-compositor]
set -euo pipefail

if [ -z "${1:-}" ]; then cargo build -p skew-compositor --quiet; fi
BIN=${1:-target/debug/skew-compositor}
DISP=${SKEW_TEST_DISPLAY:-:97}
WORK=$(mktemp -d)
export XDG_RUNTIME_DIR=$WORK
export XDG_CONFIG_HOME=$WORK/config
mkdir -p "$XDG_CONFIG_HOME/skew"
# Launcher/browser stand-ins with known app ids, so the bindings can be checked.
cat > "$XDG_CONFIG_HOME/skew/compositor.toml" <<'TOML'
[general]
launcher = "foot --app-id=skew-test-launcher"
browser = "foot --app-id=skew-test-browser"
TOML
chmod 700 "$WORK"

cleanup() {
  kill "${COMP_PID:-}" "${XVFB_PID:-}" 2>/dev/null || true
  wait 2>/dev/null || true
  rm -rf "$WORK"
}
trap cleanup EXIT

Xvfb "$DISP" -screen 0 1280x800x24 -nolisten tcp >"$WORK/xvfb.log" 2>&1 &
XVFB_PID=$!
sleep 1

# Terminals already running (other sessions, a previous test still exiting).
export FOREIGN_PIDS="$(pgrep -x -d " " "foot|weston-terminal" || true)"
DISPLAY=$DISP LIBGL_ALWAYS_SOFTWARE=1 RUST_LOG=${RUST_LOG:-info} \
  "$BIN" --terminal foot -c foot -c foot -c weston-terminal >"$WORK/comp.log" 2>&1 &
COMP_PID=$!

for _ in $(seq 50); do
  SOCK=$(ls "$WORK"/skew-*.sock 2>/dev/null || true)
  [ -n "$SOCK" ] && break
  sleep 0.2
done
[ -n "${SOCK:-}" ] || { echo "FAIL: compositor did not start"; cat "$WORK/comp.log"; exit 1; }
export SKEW_SOCKET=$SOCK

python3 - "$BIN" "$WORK/comp.log" "$DISP" <<'PY'
import json, os, shutil, subprocess, sys, time
BIN, LOG, DISP = sys.argv[1], sys.argv[2], sys.argv[3]

def msg(cmd):
    out = subprocess.run([BIN, "msg", *cmd.split()], capture_output=True, text=True, timeout=5)
    reply = json.loads(out.stdout)
    assert reply.get("ok"), f"{cmd}: {reply}"
    return reply

def windows():
    s = msg("state")
    # Right after startup the active workspace may not be listed yet: treat it as empty.
    ws = next((w for w in s["workspaces"] if w["index"] == s["active_workspace"]),
              {"index": s["active_workspace"], "windows": [], "layout": None})
    return s, ws

def all_pids():
    out = subprocess.run(["pgrep", "-x", "-d", " ", "foot|weston-terminal"], capture_output=True, text=True)
    return set(out.stdout.split())

# Clients of other sessions (or a previous test still exiting) are not ours.
FOREIGN = set(os.environ.get("FOREIGN_PIDS", "").split())

def pids():
    return all_pids() - FOREIGN

def settle(pred, what, timeout=10):
    end = time.time() + timeout
    while time.time() < end:
        s, ws = windows()
        if pred(ws):
            return ws
        time.sleep(0.2)
    print(open(LOG).read()[-3000:])
    raise SystemExit(f"FAIL: timed out waiting for {what}: {json.dumps(ws, indent=1)}")

def overlap(a, b):
    return a["x"] < b["x"]+b["w"] and b["x"] < a["x"]+a["w"] and a["y"] < b["y"]+b["h"] and b["y"] < a["y"]+a["h"]

def matches(w, tol=0):
    a, t = w["actual"], w["target"]
    return a and t and all(abs(a[k]-t[k]) <= tol for k in "xywh")

ws = settle(lambda ws: len(ws["windows"]) == 3 and all(w["actual"] for w in ws["windows"]), "3 mapped windows")
assert ws["layout"] == "floating"
start_pids = pids()
assert len(start_pids) == 3, start_pids
float_before = [w["actual"] for w in ws["windows"]]
print("ok   3 clients mapped in floating layout")

msg("layout tiling")
# Terminals may round their size to the character grid, so allow a cell of slack.
ws = settle(lambda ws: ws["layout"] == "tiling" and all(w["tiled"] if "tiled" in w else not w["floating"] for w in ws["windows"])
            and all(matches(w, tol=24) for w in ws["windows"]), "tiled arrangement")
acts = [w["actual"] for w in ws["windows"]]
assert not any(overlap(a, b) for i, a in enumerate(acts) for b in acts[i+1:]), acts
assert pids() == start_pids, "clients died during floating->tiling"
print("ok   switched to tiling: no overlaps, clients resized to targets, same PIDs")

msg("layout floating")
ws = settle(lambda ws: [w["actual"]["x"] for w in ws["windows"]] == [r["x"] for r in float_before]
            and all(matches(w, tol=24) for w in ws["windows"]), "floating restore")
assert pids() == start_pids, "clients died during tiling->floating"
print("ok   switched back to floating: original positions restored, same PIDs")

msg("toggle-floating")  # no-op under the floating layout
msg("layout tiling")
msg("toggle-floating")
ws = settle(lambda ws: sum(w["floating"] for w in ws["windows"]) == 1, "floating exception")
print("ok   floating exception inside tiling layout")

msg("move-to-workspace 2")
msg("workspace 2")
s, ws = windows()
assert len(ws["windows"]) == 1 and ws["layout"] == "floating", ws
msg("workspace 1")
ws = settle(lambda ws: len(ws["windows"]) == 2 and ws["layout"] == "tiling", "workspace 1 restored")
assert pids() == start_pids, "clients died during workspace switches"
print("ok   per-workspace layouts; windows survive workspace switches")

msg("workspace 3"); msg("workspace back")
s, ws = windows()
assert s["active_workspace"] == 1, s["active_workspace"]
msg("focus left")
ws = settle(lambda ws: ws["windows"][0]["focused"], "directional focus to master")
print("ok   workspace back + directional focus")

# Real key presses through X11 -> winit -> keymap (default Skew/Omarchy preset).
if shutil.which("xdotool"):
    def key(combo):
        subprocess.run(["xdotool", "key", combo], check=True, env=xenv, timeout=5)
    xenv = {**os.environ, "DISPLAY": DISP}
    win = subprocess.run(["xdotool", "search", "--name", "^Skew \\(nested\\)$"], capture_output=True, text=True,
                         env=xenv, timeout=5).stdout.split()
    assert win, "nested compositor window not found on the X display"
    subprocess.run(["xdotool", "windowfocus", win[0]], check=True, env=xenv, timeout=5)
    key("super+l")  # Skew: toggle layout (tiling -> floating)
    settle(lambda ws: ws["layout"] == "floating", "Super+L toggles layout")
    key("super+l")
    settle(lambda ws: ws["layout"] == "tiling", "Super+L toggles back")
    key("super+Right")  # Omarchy: focus right
    settle(lambda ws: not ws["windows"][0]["focused"], "Super+Right moves focus")
    key("super+2")
    settle(lambda ws: ws["index"] == 2, "Super+2 switches workspace")
    assert pids() == start_pids
    # Each spawned window takes focus, so Super+W closes exactly that window.
    for combo, app in (("super+space", "skew-test-launcher"), ("super+shift+Return", "skew-test-browser")):
        key(combo)
        settle(lambda ws: any(w["app_id"] == app and w["focused"] for w in ws["windows"]), f"{combo} spawns {app}")
        key("super+w")
        settle(lambda ws: not any(w["app_id"] == app for w in ws["windows"]), f"Super+W closes {app}")
    # The original clients are untouched; stand-in processes may outlive their windows.
    assert start_pids <= pids(), (pids(), start_pids)
    subprocess.run(["pkill", "-f", "app-id=skew-test-"])
    end = time.time() + 5
    while pids() != start_pids and time.time() < end:
        time.sleep(0.1)
    print("ok   key bindings via real key events (Super+L, Super+Right, Super+2, Super+Space, Super+Shift+Return, Super+W)")
else:
    print("skip key-event checks (xdotool not installed)")
# Xwayland: an X11 client is managed like any other window.
if shutil.which("Xwayland") and shutil.which("xterm"):
    msg("workspace 4")
    msg("spawn xterm")
    ws = settle(lambda ws: len(ws["windows"]) == 1 and ws["windows"][0]["x11"] and matches(ws["windows"][0]),
                "xterm mapped through Xwayland", timeout=15)
    msg("layout tiling")
    o = windows()[0]["output"]
    # Default outer gap 8 and border 2 on each side (the border is inset into the tile).
    ws = settle(lambda ws: matches(ws["windows"][0]) and ws["windows"][0]["actual"]["w"] == o["w"] - 2 * 8 - 2 * 2,
                "X11 window tiled to full width")
    msg("close")
    settle(lambda ws: not ws["windows"], "X11 window closed")
    print("ok   Xwayland: X11 window mapped, tiled and closed")
else:
    print("skip Xwayland checks (Xwayland or xterm not installed)")

# Pointer: Super+left-drag moves and Super+right-drag resizes a floating window;
# dragging foot's own title bar (client-drawn) asks the compositor to move it.
if shutil.which("xdotool"):
    xenv = {**os.environ, "DISPLAY": DISP}
    def xdo(*args):
        subprocess.run(["xdotool", *args], check=True, env=xenv, timeout=5)
    win = subprocess.run(["xdotool", "search", "--name", "^Skew \\(nested\\)$"], capture_output=True,
                         text=True, env=xenv, timeout=5).stdout.split()[0]
    def drag(button, x0, y0, x1, y1, mod=None):
        xdo("mousemove", "--window", win, str(x0), str(y0)); time.sleep(0.15)
        if mod: xdo("keydown", mod)
        xdo("mousedown", str(button)); time.sleep(0.1)
        for i in range(1, 6):  # several motion events, like a real drag
            xdo("mousemove", "--window", win, str(x0 + (x1 - x0) * i // 5), str(y0 + (y1 - y0) * i // 5))
            time.sleep(0.05)
        xdo("mouseup", str(button))
        if mod: xdo("keyup", mod)
        time.sleep(0.3)
    msg("workspace 5"); msg("layout floating"); msg("spawn foot")
    ws = settle(lambda ws: len(ws["windows"]) == 1 and ws["windows"][0]["actual"], "foot on workspace 5")
    a = ws["windows"][0]["actual"]
    drag(1, a["x"] + 200, a["y"] + 200, a["x"] + 300, a["y"] + 250, mod="super")
    ws = settle(lambda ws: ws["windows"][0]["actual"]["x"] == a["x"] + 100 and ws["windows"][0]["actual"]["y"] == a["y"] + 50,
                "Super+left-drag moves the window")
    a = ws["windows"][0]["actual"]
    drag(3, a["x"] + a["w"] - 40, a["y"] + a["h"] - 40, a["x"] + a["w"] + 60, a["y"] + a["h"] + 10, mod="super")
    ws = settle(lambda ws: ws["windows"][0]["actual"]["w"] == a["w"] + 100 and ws["windows"][0]["actual"]["h"] == a["h"] + 50
                and ws["windows"][0]["actual"]["x"] == a["x"], "Super+right-drag resizes from the corner")
    a = ws["windows"][0]["actual"]
    drag(3, a["x"] + 40, a["y"] + 40, a["x"] + 90, a["y"] + 70, mod="super")
    ws = settle(lambda ws: ws["windows"][0]["actual"]["w"] == a["w"] - 50 and
                ws["windows"][0]["actual"]["x"] + ws["windows"][0]["actual"]["w"] == a["x"] + a["w"],
                "top-left resize keeps the bottom-right corner")
    a = ws["windows"][0]["actual"]
    msg("workspace 1"); msg("workspace 5")  # geometry is remembered across re-arrange
    settle(lambda ws: ws["windows"][0]["actual"] == a, "resized geometry survives a workspace switch")
    # Compositor title bar (decor.rs, Classic: 34px above the window).
    drag(1, a["x"] + a["w"] // 2, a["y"] - 14, a["x"] + a["w"] // 2 + 80, a["y"] - 14 + 40)
    ws = settle(lambda ws: ws["windows"][0]["actual"]["x"] == a["x"] + 80, "title-bar drag moves the window")
    a = ws["windows"][0]["actual"]
    # The resize band lies just outside the frame.
    drag(1, a["x"] + a["w"] + 3, a["y"] + a["h"] + 3, a["x"] + a["w"] + 63, a["y"] + a["h"] + 33)
    ws = settle(lambda ws: ws["windows"][0]["actual"]["w"] > a["w"] + 30 and ws["windows"][0]["actual"]["x"] == a["x"],
           "frame edge drag resizes the window")
    a = ws["windows"][0]["actual"]
    # Close button: right end of the bar.
    xdo("mousemove", "--window", win, str(a["x"] + a["w"] - 21), str(a["y"] - 17)); time.sleep(0.15)
    xdo("click", "1")
    settle(lambda ws: not ws["windows"], "close button closes the window")
    if shutil.which("Xwayland") and shutil.which("xterm"):  # X11 path: configure + place directly
        msg("spawn xterm")
        ws = settle(lambda ws: len(ws["windows"]) == 1 and ws["windows"][0]["actual"], "xterm on workspace 5", timeout=15)
        a = ws["windows"][0]["actual"]
        drag(3, a["x"] + a["w"] - 20, a["y"] + a["h"] - 20, a["x"] + a["w"] + 80, a["y"] + a["h"] + 40, mod="super")
        settle(lambda ws: ws["windows"][0]["actual"]["w"] > a["w"] + 50 and ws["windows"][0]["actual"]["x"] == a["x"],
               "Super+right-drag resizes an X11 window")
        msg("close")
        settle(lambda ws: not ws["windows"], "xterm closed")
    print("ok   pointer: Super+drag move/resize, title bar move/resize/close, geometry remembered")

    # Floating: a plain click on a covered window raises and focuses it.
    msg("spawn foot --app-id=skew-low"); settle(lambda ws: len(ws["windows"]) == 1 and ws["windows"][0]["actual"], "low")
    msg("spawn foot --app-id=skew-high"); ws = settle(lambda ws: len(ws["windows"]) == 2 and all(w["actual"] for w in ws["windows"]), "high")
    byid = lambda ws, i: next(w for w in ws["windows"] if w["app_id"] == i)
    low, high = byid(ws, "skew-low"), byid(ws, "skew-high")
    assert high["stack"] > low["stack"] and high["focused"]
    # A point inside `low` but outside `high` (cascade offsets them by 32 px).
    cx, cy = low["actual"]["x"] + 10, low["actual"]["y"] + low["actual"]["h"] // 2
    assert not (high["actual"]["x"] <= cx < high["actual"]["x"] + high["actual"]["w"]), "test windows don't overlap as expected"
    xdo("mousemove", "--window", win, str(cx), str(cy)); time.sleep(0.15); xdo("click", "1")
    settle(lambda ws: byid(ws, "skew-low")["focused"] and byid(ws, "skew-low")["stack"] > byid(ws, "skew-high")["stack"],
           "click raises and focuses the covered floating window")
    # Moving over the other window does not change focus in floating.
    xdo("mousemove", "--window", win, str(high["actual"]["x"] + high["actual"]["w"] - 20), str(cy)); time.sleep(0.4)
    assert byid(windows()[1], "skew-low")["focused"], "floating layouts are click-to-focus"
    print("ok   floating: click raises + focuses, hover does not steal focus")

    # Tiling: focus follows the mouse; Super+drag swaps tiles.
    msg("layout tiling")
    ws = settle(lambda ws: all(matches(w) for w in ws["windows"]), "tiled")
    def centre(w): return w["target"]["x"] + w["target"]["w"] // 2, w["target"]["y"] + w["target"]["h"] // 2
    for app in ("skew-low", "skew-high", "skew-low"):
        x, y = centre(byid(ws, app))
        xdo("mousemove", "--window", win, str(x), str(y)); time.sleep(0.1)
        xdo("mousemove", "--window", win, str(x + 5), str(y + 5))
        settle(lambda ws: byid(ws, app)["focused"], f"hover focuses {app} in tiling")
    order = [w["app_id"] for w in windows()[1]["windows"]]
    first, second = byid(ws, order[0]), byid(ws, order[1])
    x0, y0 = centre(first); x1, y1 = centre(second)
    drag(1, x0, y0, x1, y1, mod="super")
    ws = settle(lambda ws: [w["app_id"] for w in ws["windows"]] == order[::-1] and all(matches(w) for w in ws["windows"]),
                "Super+drag swaps tiles")
    assert byid(ws, order[0])["target"] == second["target"], "dragged window took the drop slot"
    msg("close"); settle(lambda ws: len(ws["windows"]) == 1, "one closed")
    msg("close"); settle(lambda ws: not ws["windows"], "closed")
    subprocess.run(["pkill", "-f", "app-id=skew-"])
    print("ok   tiling: focus follows mouse; Super+drag swaps tiles")
else:
    print("skip pointer checks (xdotool not installed)")

# Layer shell: a panel's exclusive zone shrinks the tiling area; closing it restores it.
if shutil.which("waybar") and shutil.which("dbus-run-session"):
    msg("workspace 1")
    top = lambda ws: min(w["target"]["y"] for w in ws["windows"] if not w["floating"])
    gap = top(windows()[1])
    msg("spawn dbus-run-session waybar")
    ws = settle(lambda ws: top(ws) > gap + 10 and all(matches(w, tol=24) for w in ws["windows"]),
                "windows moved below waybar", timeout=15)
    subprocess.run(["pkill", "-x", "waybar"])
    settle(lambda ws: top(ws) == gap, "work area restored after waybar exit")
    print("ok   layer-shell panel reserves space (exclusive zone) and releases it")
else:
    print("skip layer-shell checks (waybar or dbus-run-session not installed)")

# Live config reload: change gaps, add a binding, then break the file.
cfg = os.path.join(os.environ["XDG_CONFIG_HOME"], "skew", "compositor.toml")
msg("workspace 1")
with open(cfg, "w") as f:
    f.write('[layout]\nouter_gap = 30\n[keybindings.bind]\n"Super+B" = "layout floating"\n')
ws = settle(lambda ws: ws["layout"] == "tiling" and min(w["target"]["x"] for w in ws["windows"] if not w["floating"]) == 30 + 2,  # gap + default border
            "config reload applies new gaps")
s, _ = windows()
assert s["config_error"] is None and s["config_path"] == cfg, s
with open(cfg, "w") as f:
    f.write('[layout]\nouter_gap = -1\n')
end = time.time() + 5
while time.time() < end and windows()[0]["config_error"] is None:
    time.sleep(0.2)
s, ws = windows()
assert s["config_error"] and "outer_gap" in s["config_error"], s
assert min(w["target"]["x"] for w in ws["windows"] if not w["floating"]) == 30 + 2, "bad config must not apply"
assert start_pids <= pids(), (pids(), start_pids)
print("ok   live config reload; invalid file rejected, previous config kept")
print("PASS")
PY
