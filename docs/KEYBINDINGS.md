# Keyboard shortcuts

Select a preset with `--keymap skew|omarchy|hyprland|windows|macos` (default `skew`).
Planned: chosen in the installer (M7) and in Skew Control (M6); custom bindings in
`compositor.toml` (M2) using the same `"Mods+Key" = "command"` format as
`compositor/src/keymap.rs`, layered over a preset.

Commands use the IPC grammar (`skew-compositor --help`), so any binding can also be
run as `skew-compositor msg <command>`. In a nested session where the host grabs
Super, `--modifier alt` moves every Super binding to Alt.

Only implemented commands are bound. A source-OS shortcut whose feature doesn't
exist yet is listed under "Not yet bound", not mapped to something different.

## Skew (default) = Omarchy + extras

Every Omarchy binding below, plus these on keys Omarchy leaves free:

| Keys | Command |
|---|---|
| Super+L | layout toggle (floating ↔ tiling for this workspace) |
| Super+Ctrl+Alt+T / F | layout tiling / floating |

## Mouse (all presets)

- Several monitors: each shows its own workspace (workspaces 1–10 are shared);
  moving the pointer to a monitor focuses its workspace, and switching to a
  workspace another monitor shows jumps there.

- Tiling layout: focus follows the mouse.
- Floating layout: clicks go straight to the app and raise + focus the clicked window;
  hovering never changes focus.
- Super+drag works in every desktop mode (gaming mode is a separate gamescope session).

## Omarchy
Source: basecamp/omarchy `default/hypr/bindings/tiling.conf`, `config/hypr/bindings.conf` (checked 2026-12-23).

| Keys | Command |
|---|---|
| Super+Return | terminal (`terminal`) |
| Super+Shift+Return | browser (`browser`, default chromium) |
| Super+Space | search/launcher (`spawn-launcher`: Skew Shell search when connected unless `general.launcher` is overridden; otherwise configured launcher, default fuzzel) |
| Super+Escape | system menu (`system-menu`: power, Skew Control, desktop modes, and "Switch to Gaming Mode") |
| Super+W | close window |
| Super+Shift+V | toggle floating (tiling layout) |
| Super+Arrows | focus left/right/up/down |
| Super+Shift+Arrows | swap left/right/up/down |
| Super+1..0 / Super+Shift+1..0 | workspace 1–10 / move window to workspace (0 is workspace 10) |
| Super+Tab / Super+Shift+Tab | next / previous workspace |
| Super+Ctrl+Tab | former workspace |
| Alt+Tab / Alt+Shift+Tab | cycle windows |
| Super+Left-drag | move a floating window; in tiling, drop a tile on another to swap them |
| Super+Right-drag | resize a floating window from the nearest corner |
| Super+Minus / Super+Equal | shrink / grow the active tiled window (moves the split it shares with its neighbour, as Omarchy's resize) |

Gaming mode deliberately has no direct shortcut, so it is never entered by accident; it is entered only from the Super+Escape system menu or Super+Space search.

Not yet bound: Super+K key help,
Super+J split toggle, Super+P pseudo, Shift/Alt+F11 fullscreen,
Super+scroll workspaces, Super+Shift+B browser,
Super+Shift+F file manager, Print screenshot, Ctrl+Alt+Delete close all, theme/menu keys.

## Hyprland (example config, mainMod = Super)

| Keys | Command |
|---|---|
| Super+Q | terminal |
| Super+R | search/launcher (`spawn-launcher`) |
| Super+C | close window |
| Super+M | quit session |
| Super+V | toggle floating |
| Super+Arrows | focus |
| Super+1..0 / Super+Shift+1..0 | workspace 1–10 / move to workspace |

Not yet bound: Super+E file manager, Super+P pseudo, Super+J split,
Super+S special workspace, Super+mouse move/resize.

## Windows

| Keys | Command |
|---|---|
| Ctrl+Alt+T | terminal (Linux convention; Windows has none) |
| Alt+F4 | close window |
| Alt+Tab / Alt+Shift+Tab | cycle windows |
| Win+Ctrl+Right / Left | next / previous desktop |

Not yet bound: Win (start menu), Win+Arrows snap/maximise, Win+D desktop, Win+E files,
Win+L lock, Win+Tab task view, Win+Shift+S screenshot, Win+1..9 taskbar apps.

## macOS (Cmd = Super)

| Keys | Command |
|---|---|
| Cmd+Return | terminal (addition) |
| Cmd+Space | search/launcher (`spawn-launcher`) |
| Cmd+W | close window |
| Cmd+Tab / Cmd+Shift+Tab, Cmd+` | cycle windows |
| Ctrl+Right / Left, Ctrl+1..0 | next / previous / numbered Space (0 is 10) |

Not yet bound: Cmd+Q quit app, Cmd+H hide, Cmd+M minimise,
Ctrl+Up Mission Control, Cmd+Shift+3/4/5 screenshots.

## All presets
Ctrl+Alt+BackSpace quits the compositor (emergency exit).
