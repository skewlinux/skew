#!/usr/bin/env bash
# Runtime smoke test for milestone M5 (Skew Shell v0 + desktop modes).
#
# Starts skew-compositor nested inside a headless X server (Xvfb) with
# skew-shell and two foot terminals, then exercises SystemMenu (Super+Esc),
# Gaming Mode action logging, application icons, minimize/restore, workspace
# 10, Classic/Modern/Tiling desktop modes, native
# SearchOverlay (Super+Space) and its Install entries, live Forma theme reload, and the Forma
# component gallery (--gallery).
#
# Optional: set SKEW_SAVE_SCREENSHOTS=/path/to/dir to capture PNGs at key steps.
# Usage: scripts/shell-smoke-test.sh [path/to/skew-compositor]
set -euo pipefail

BIN=${1:-target/debug/skew-compositor}
if [ -z "${1:-}" ] && [ ! -x "$BIN" ]; then
  cargo build -p skew-compositor --quiet
fi

if [ ! -x "shell/build/skew-shell" ]; then
  cmake -B shell/build -G Ninja shell && cmake --build shell/build
fi
export PATH="$PWD/shell/build:$PATH"

DISP=${SKEW_TEST_DISPLAY:-:96}
WORK=$(mktemp -d)
export XDG_RUNTIME_DIR=$WORK
export XDG_CONFIG_HOME=$WORK/config
mkdir -p "$XDG_CONFIG_HOME/skew"
# Leave general.launcher unset so Super+Space opens Skew Shell's native search overlay.
cat > "$XDG_CONFIG_HOME/skew/compositor.toml" <<'TOML'
[general]
terminal = "foot"
TOML
chmod 700 "$WORK"

# A fixture desktop file and solid magenta icon for foot, so the test can find
# the icon on screen (XDG_DATA_HOME shadows the system's foot entry).
export XDG_DATA_HOME=$WORK/data
mkdir -p "$XDG_DATA_HOME/applications" "$XDG_DATA_HOME/icons/hicolor/48x48/apps"
cat > "$XDG_DATA_HOME/applications/foot.desktop" <<'DESKTOP'
[Desktop Entry]
Type=Application
Name=Foot
Exec=foot
Icon=skew-test-icon
DESKTOP
convert -size 48x48 xc:'#ff00ff' "PNG32:$XDG_DATA_HOME/icons/hicolor/48x48/apps/skew-test-icon.png"

export SKEW_SHELL_DRY_RUN=1
export SKEW_SHELL_ACTION_LOG="$WORK/actions.log"

SHOT_DIR=${SKEW_SAVE_SCREENSHOTS:-}
if [ -n "$SHOT_DIR" ]; then
  mkdir -p "$SHOT_DIR"
fi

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
export FOREIGN_PIDS="$(pgrep -x -d " " "foot" || true)"
DISPLAY=$DISP LIBGL_ALWAYS_SOFTWARE=1 RUST_LOG=${RUST_LOG:-info} \
  "$BIN" --terminal foot -c skew-shell -c foot -c foot >"$WORK/comp.log" 2>&1 &
COMP_PID=$!

for _ in $(seq 50); do
  SOCK=$(ls "$WORK"/skew-*.sock 2>/dev/null || true)
  [ -n "$SOCK" ] && break
  sleep 0.2
done
[ -n "${SOCK:-}" ] || { echo "FAIL: compositor did not start"; cat "$WORK/comp.log"; exit 1; }
export SKEW_SOCKET=$SOCK

python3 - "$BIN" "$WORK/comp.log" "$DISP" "$SKEW_SHELL_ACTION_LOG" "$SHOT_DIR" <<'PY'
import json, os, shutil, subprocess, sys, time

BIN, LOG, DISP, ACTION_LOG, SHOT_DIR = sys.argv[1:6]

def msg(cmd):
    out = subprocess.run([BIN, "msg", *cmd.split()], capture_output=True, text=True, timeout=5)
    reply = json.loads(out.stdout)
    assert reply.get("ok"), f"{cmd}: {reply}"
    return reply

def snapshot():
    s = msg("state")
    ws = next(
        (w for w in s["workspaces"] if w["index"] == s["active_workspace"]),
        {"index": s["active_workspace"], "windows": [], "layout": None},
    )
    return s, ws

def layer_names(s):
    return {l["namespace"] for l in s.get("layers", [])}

def all_pids():
    out = subprocess.run(["pgrep", "-x", "-d", " ", "foot"], capture_output=True, text=True)
    return set(out.stdout.split())

FOREIGN = set(os.environ.get("FOREIGN_PIDS", "").split())

def pids():
    return all_pids() - FOREIGN

def settle(pred, what, timeout=10):
    end = time.time() + timeout
    last = None
    while time.time() < end:
        s, ws = snapshot()
        last = (s, ws)
        if pred(s, ws):
            return s, ws
        time.sleep(0.2)
    print(open(LOG).read()[-3000:])
    raise SystemExit(f"FAIL: timed out waiting for {what}: {json.dumps(last, indent=1)}")

def overlap(a, b):
    return a["x"] < b["x"] + b["w"] and b["x"] < a["x"] + a["w"] and a["y"] < b["y"] + b["h"] and b["y"] < a["y"] + a["h"]

def matches(w, tol=0):
    a, t = w["actual"], w["target"]
    return a and t and all(abs(a[k] - t[k]) <= tol for k in "xywh")

def capture(name):
    if not SHOT_DIR:
        return
    if not (shutil.which("xwd") and shutil.which("convert")):
        print(f"skip screenshot {name} (xwd or convert not installed)")
        return
    out_path = os.path.join(SHOT_DIR, f"{name}.png")
    p1 = subprocess.Popen(["xwd", "-display", DISP, "-root", "-silent"], stdout=subprocess.PIPE)
    p2 = subprocess.run(["convert", "xwd:-", out_path], stdin=p1.stdout, check=True, timeout=10)
    p1.stdout.close()
    p1.wait(timeout=5)
    assert p1.returncode == 0 and p2.returncode == 0, f"capture failed for {name}"

assert shutil.which("xdotool"), "xdotool is required for shell-smoke-test.sh"
xenv = {**os.environ, "DISPLAY": DISP}

def xdo(*args):
    subprocess.run(["xdotool", *args], check=True, env=xenv, timeout=5)

def key(combo):
    xdo("key", combo)

def focus_nested_window():
    wins = subprocess.run(
        ["xdotool", "search", "--name", "^Skew \\(nested\\)$"],
        capture_output=True, text=True, env=xenv, timeout=5,
    ).stdout.split()
    assert wins, "nested compositor window not found on the X display"
    xdo("windowfocus", wins[0])
    return wins[0]

# 1. Classic mode startup: shell connected, skew-panel reserving space, 2 foot windows mapped.
s, ws = settle(
    lambda s, ws: (
        s["shell_connected"] is True
        and s["mode"] == "classic"
        and "skew-panel" in layer_names(s)
        and s["output"] is not None
        and s["output"]["h"] < 800
        and len(ws["windows"]) == 2
        and all(w["app_id"] == "foot" and w["actual"] for w in ws["windows"])
    ),
    "classic mode startup with skew-panel and 2 foot windows",
    timeout=15,
)
start_pids = pids()
assert len(start_pids) == 2, f"expected 2 foot PIDs, got {start_pids}"
time.sleep(0.4)
capture("01-classic")
print("ok   classic mode: shell connected, skew-panel reserves bottom area, 2 foot windows mapped")

def screen():
    xwd = subprocess.Popen(["xwd", "-display", DISP, "-root", "-silent"], stdout=subprocess.PIPE)
    out = subprocess.run(["convert", "xwd:-", "-depth", "8", "rgb:-"], stdin=xwd.stdout,
                         capture_output=True, check=True, timeout=10)
    xwd.wait(timeout=5)
    return out.stdout  # 1280x800, 3 bytes per pixel

def icons_in(x0, y0, x1, y1):
    """Centres of the fixture's magenta icons inside a screen area, left to right."""
    img = screen()
    cols = {}
    for y in range(max(y0, 0), min(y1, 800)):
        for x in range(max(x0, 0), min(x1, 1280)):
            r, g, b = img[(y * 1280 + x) * 3:(y * 1280 + x) * 3 + 3]
            if r > 230 and g < 30 and b > 230:
                cols.setdefault(x, []).append(y)
    runs = []
    for x in sorted(cols):
        if runs and x - runs[-1][-1] <= 1:
            runs[-1].append(x)
        else:
            runs.append([x])
    return [((r[0] + r[-1]) // 2, sum(cols[r[len(r) // 2]]) // len(cols[r[len(r) // 2]]))
            for r in runs if len(r) >= 8]

def wait_icons(area, count, what):
    end = time.time() + 8
    found = []
    while time.time() < end:
        found = icons_in(*area)
        if len(found) == count:
            return found
        time.sleep(0.3)
    capture("fail-icons")
    raise SystemExit(f"FAIL: {what}: expected {count} icons, found {found}")

def click(x, y):
    xdo("mousemove", "--window", win, str(x), str(y))
    time.sleep(0.2)
    xdo("click", "1")

PANEL = (0, 736, 1280, 800)

# 1b. Icons in the panel and title bar; minimize from the title bar, restore
# from the panel; Super+0 is workspace 10.
win = focus_nested_window()
panel_icons = wait_icons(PANEL, 2, "classic panel")
top = max(ws["windows"], key=lambda w: w["stack"])
a = top["actual"]
title_icons = wait_icons((a["x"], a["y"] - 34, a["x"] + 60, a["y"]), 1, "title bar")
assert a["x"] + 12 <= title_icons[0][0] <= a["x"] + 30, title_icons
print("ok   app icon shows in the title bar and in the panel entries")

index = ws["windows"].index(top)  # panel entries are in the same order
# Minimize button: third circle from the right of the 34px bar.
click(a["x"] + a["w"] - 77, a["y"] - 17)
s, ws = settle(
    lambda s, ws: ws["windows"][index]["minimized"] and ws["windows"][index]["stack"] is None,
    "title bar minimize hides the window",
)
assert not ws["windows"][index]["focused"] and ws["windows"][1 - index]["focused"], ws
assert pids() == start_pids, "clients died on minimize"
wait_icons(PANEL, 1, "panel dims the minimized entry")
capture("01b-minimized")
print("ok   title bar minimize: window hidden, focus on the other, panel entry dimmed")

msg("workspace 2")
msg("workspace 1")
s, ws = snapshot()
assert ws["windows"][index]["minimized"] and ws["windows"][index]["stack"] is None, ws
click(*panel_icons[index])
settle(
    lambda s, ws: not ws["windows"][index]["minimized"]
    and ws["windows"][index]["focused"]
    and ws["windows"][index]["stack"] is not None,
    "panel click restores and focuses the minimized window",
)
wait_icons(PANEL, 2, "restored panel entry")
print("ok   minimized window survives workspace switches; panel click restores it")

key("super+0")
settle(lambda s, ws: s["active_workspace"] == 10, "Super+0 switches to workspace 10")
time.sleep(0.6)
capture("01c-workspace-10")
key("super+1")
settle(lambda s, ws: s["active_workspace"] == 1 and len(ws["windows"]) == 2, "Super+1 back")
print("ok   Super+0 switches to workspace 10")

# 2. Super+Escape opens skew-system-menu.
win = focus_nested_window()
key("super+Escape")
settle(lambda s, ws: "skew-system-menu" in layer_names(s), "skew-system-menu open")
time.sleep(0.8)
capture("02-system-menu")
print("ok   Super+Escape opens skew-system-menu")

# 3. Escape closes skew-system-menu.
key("Escape")
settle(lambda s, ws: "skew-system-menu" not in layer_names(s), "skew-system-menu closed by Escape")
print("ok   Escape closes skew-system-menu")

# 4. Super+Escape opens skew-system-menu a second time.
key("super+Escape")
settle(lambda s, ws: "skew-system-menu" in layer_names(s), "skew-system-menu re-opened")
time.sleep(0.8)
print("ok   Super+Escape re-opens skew-system-menu")

# 5. Click "Switch to Gaming Mode" inside SystemMenu, verify action log + feedback, then close.
# Centered 512px SystemMenu card on 1280x800; adjust GAMING_MODE_CLICK_Y after inspecting 02-system-menu.png if needed.
GAMING_MODE_CLICK_X = 640
GAMING_MODE_CLICK_Y = 462
xdo("mousemove", "--window", win, str(GAMING_MODE_CLICK_X), str(GAMING_MODE_CLICK_Y))
time.sleep(0.15)
xdo("click", "1")

end = time.time() + 5
while time.time() < end:
    if os.path.exists(ACTION_LOG) and "gaming-mode" in open(ACTION_LOG).read().splitlines():
        break
    time.sleep(0.1)
else:
    log_txt = open(ACTION_LOG).read() if os.path.exists(ACTION_LOG) else "<missing>"
    raise SystemExit(f"FAIL: 'gaming-mode' not recorded in {ACTION_LOG}: {log_txt!r}")

time.sleep(0.3)
capture("03-gaming-mode-feedback")
key("Escape")
settle(lambda s, ws: "skew-system-menu" not in layer_names(s), "skew-system-menu closed after Gaming Mode")
print("ok   Switch to Gaming Mode activated from SystemMenu and logged")

# 6. Modern mode: floating layout, skew-bar + skew-dock, no skew-panel, same PIDs.
msg("mode modern")
s, ws = settle(
    lambda s, ws: (
        s["mode"] == "modern"
        and ws["layout"] == "floating"
        and {"skew-bar", "skew-dock"} <= layer_names(s)
        and "skew-panel" not in layer_names(s)
    ),
    "modern mode layers and floating layout",
)
assert pids() == start_pids, "clients died during classic->modern"
time.sleep(0.4)
wait_icons((0, 720, 1280, 800), 1, "modern dock")
wait_icons((640, 0, 1280, 48), 1, "modern top bar")
capture("04-modern")
print("ok   modern mode: floating layout, skew-bar + skew-dock active, PIDs intact")

# 7. Tiling mode: tiling layout, skew-bar, no skew-dock, 2 non-overlapping foot windows, same PIDs.
msg("mode tiling")
s, ws = settle(
    lambda s, ws: (
        s["mode"] == "tiling"
        and ws["layout"] == "tiling"
        and "skew-bar" in layer_names(s)
        and "skew-dock" not in layer_names(s)
        and len(ws["windows"]) == 2
        and all(w["actual"] and w["target"] for w in ws["windows"])
        and all(matches(w, tol=24) for w in ws["windows"])
    ),
    "tiling mode layers and tiled windows",
)
acts = [w["actual"] for w in ws["windows"]]
assert not overlap(acts[0], acts[1]), f"tiled windows overlap: {acts}"
assert pids() == start_pids, "clients died during modern->tiling"
time.sleep(0.4)
capture("05-tiling")
print("ok   tiling mode: skew-bar active, no skew-dock, 2 non-overlapping tiled windows")

# 8. Super+Space native SearchOverlay: search gaming, Escape close, re-open, switch to classic.
key("super+space")
settle(lambda s, ws: "skew-search" in layer_names(s), "skew-search opened")
time.sleep(0.3)
xdo("type", "--delay", "25", "gaming")
time.sleep(0.5)
capture("06-search-gaming")

key("Escape")
settle(lambda s, ws: "skew-search" not in layer_names(s), "skew-search closed by Escape")

key("super+space")
settle(lambda s, ws: "skew-search" in layer_names(s), "skew-search re-opened")
time.sleep(0.3)
xdo("type", "--delay", "25", "classic")
time.sleep(0.2)
key("Return")
settle(
    lambda s, ws: "skew-search" not in layer_names(s) and s["mode"] == "classic",
    "skew-search closed and mode switched to classic",
)
print("ok   Super+Space search overlay: opens, filters, closes, re-opens, switches to classic")

# 8b. Install entries (dry run: SessionActions logs install:<what> and shows
# the would-be action in the status line, so the overlay stays open).
for query, action in (("winboat", "install:winboat"), ("flathub", "install:store"),
                      ("debian packages", "install:packages")):
    key("super+space")
    settle(lambda s, ws: "skew-search" in layer_names(s), f"skew-search opened for {query}")
    time.sleep(0.3)
    xdo("type", "--delay", "25", query)
    time.sleep(0.4)
    key("Return")
    end = time.time() + 5
    while time.time() < end:
        if os.path.exists(ACTION_LOG) and action in open(ACTION_LOG).read().splitlines():
            break
        time.sleep(0.1)
    else:
        raise SystemExit(f"FAIL: {action!r} not recorded after searching {query!r}")
    key("Escape")
    settle(lambda s, ws: "skew-search" not in layer_names(s), f"skew-search closed after {query}")
key("super+space")
settle(lambda s, ws: "skew-search" in layer_names(s), "skew-search opened for install")
time.sleep(0.3)
xdo("type", "--delay", "25", "install")
time.sleep(0.5)
capture("06b-search-install")
key("Escape")
settle(lambda s, ws: "skew-search" not in layer_names(s), "skew-search closed after install")
print("ok   Install entries (WinBoat, App Store, Packages) reachable from search")

# 9. Live Forma theme reload.
theme_file = os.path.join(os.environ["XDG_CONFIG_HOME"], "skew", "theme.forma.toml")
with open(theme_file, "w") as f:
    f.write(
        'name = "Test Light"\n'
        'mode = "colors"\n'
        'appearance = "light"\n'
        'seed = "#2563EB"\n'
        'roundness = 0.25\n'
        'motion = "reduced"\n'
    )
settle(lambda s, ws: abs(s["theme"]["roundness"] - 0.25) < 1e-6, "live theme reload (Test Light)")
time.sleep(0.6)
capture("07-live-theme-light")
print("ok   live theme reload: Test Light (roundness=0.25) applied")

# 9b. Wallpaper mode: skew-themed extracts the seed, the shell draws the image.
themed = os.path.join(os.path.dirname(BIN), "skew-themed")
if not os.path.exists(themed):
    subprocess.run(["cargo", "build", "-q", "-p", "skew-themed"], check=True)
wall = os.path.join(os.environ["XDG_RUNTIME_DIR"], "teal wall.png")  # space: URL encoding
subprocess.run(["convert", "-size", "320x200", "xc:#108090", wall], check=True)
subprocess.run([themed, "wallpaper", wall], check=True, stdout=subprocess.DEVNULL)
s, _ = settle(lambda s, ws: (s["theme"].get("wallpaper") or "").endswith("teal wall.png"),
              "theme wallpaper set by skew-themed")
assert "skew-wallpaper" in layer_names(s), layer_names(s)
p = s["theme"]["colors"]["primary"]
r, g, b = (int(p[i:i + 2], 16) for i in (1, 3, 5))
assert g > r and b > r, f"teal wallpaper should give a teal primary, got {p}"

def pixel(x, y):
    xwd = subprocess.Popen(["xwd", "-display", DISP, "-root", "-silent"], stdout=subprocess.PIPE)
    out = subprocess.run(["convert", "xwd:-", "-crop", f"1x1+{x}+{y}", "-format",
                          "%[fx:int(255*r)] %[fx:int(255*g)] %[fx:int(255*b)]", "info:"],
                         stdin=xwd.stdout, capture_output=True, text=True, check=True)
    xwd.wait(timeout=5)
    return tuple(int(v) for v in out.stdout.split())

end = time.time() + 5
while time.time() < end and pixel(1200, 60) != (0x10, 0x80, 0x90):
    time.sleep(0.2)
assert pixel(1200, 60) == (0x10, 0x80, 0x90), f"desktop pixel {pixel(1200, 60)} is not the wallpaper"
capture("07b-wallpaper")
print("ok   wallpaper: seed extracted (primary " + p + "), image drawn on the background layer")

# 10. Restore default theme and test skew-shell --gallery on workspace 2.
os.remove(theme_file)
settle(
    lambda s, ws: s["theme"]["name"] == "Skew Amber" and abs(s["theme"]["roundness"] - 1.0) < 1e-6,
    "default amber theme restored",
)

msg("workspace 2")
msg("layout floating")
msg("spawn skew-shell --gallery")
settle(
    lambda s, ws: ws["index"] == 2 and len(ws["windows"]) == 1 and ws["windows"][0]["actual"] is not None,
    "skew-shell --gallery (dark) mapped",
    timeout=15,
)
time.sleep(1.2)
capture("08-gallery-dark")
msg("close")
settle(lambda s, ws: not ws["windows"], "gallery (dark) closed")

msg("spawn skew-shell --gallery --light --density compact --roundness 1.5")
settle(
    lambda s, ws: ws["index"] == 2 and len(ws["windows"]) == 1 and ws["windows"][0]["actual"] is not None,
    "skew-shell --gallery (light compact) mapped",
    timeout=15,
)
time.sleep(1.2)
capture("09-gallery-light-compact")
msg("close")
settle(lambda s, ws: not ws["windows"], "gallery (light compact) closed")
print("ok   skew-shell --gallery rendered in dark and light-compact modes")
print("PASS")
PY
