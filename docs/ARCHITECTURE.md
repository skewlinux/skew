# Skew Architecture

Status legend: **[impl]** implemented and verified · **[partial]** · **[planned]**.
Decisions referenced as D-NNN live in docs/DECISIONS.md.

## 1. System layers

```
┌──────────────────────────────────────────────────────────────────────┐
│ Apps: Skew Control, Studio, Software, Play launcher, 3rd-party apps │ Qt6/QML, any toolkit
├──────────────────────────────────────────────────────────────────────┤
│ Skew Shell (layer-shell clients): panels, dock, launcher, notifications,  │ Qt6/QML + LayerShellQt
│ quick settings, overview, lock screen                                │ [partial: v0 + modes]
├────────────────────────┬─────────────────────────────────────────────┤
│ skew-compositor       │ Session services (user D-Bus)               │
│ Rust + Smithay         │ skew-settingsd, skew-themed,              │
│ window mgmt, layouts,  │ portal backend, studio daemon               │ Go (Rust where it shares
│ rendering, animation,  ├─────────────────────────────────────────────┤ compositor code)
│ input [impl]           │ System services (system D-Bus, polkit)      │
│                        │ snapshots, updates, hardware, VM lifecycle  │ [planned]
├────────────────────────┴─────────────────────────────────────────────┤
│ Debian 13 base: systemd, PipeWire, NetworkManager, BlueZ, polkit,    │ upstream, unmodified
│ Mesa, Xwayland, APT, Flatpak, Podman, QEMU/KVM, gamescope, Btrfs     │ where possible
└──────────────────────────────────────────────────────────────────────┘
```

## 2. Components and boundaries

| Component | Language | Owns | Talks via |
|---|---|---|---|
| `skew-compositor` | Rust/Smithay | Windows, workspaces, layout policies, rendering, animations, input, outputs | Wayland (std + `skew-shell-v1` private protocol), IPC socket (debug), D-Bus (config) |
| Skew Shell `[partial: v0]` | Qt6/QML | Panels, dock, launcher/search, system menu, notification popups (`org.freedesktop.Notifications`, D-019), component gallery (OSDs/lock screen planned) | Wayland layer-shell, `skew-shell-v1`, D-Bus |
| Skew Control `[partial]` | Qt6/QML (`shell/`, shares Forma QML components via the `skew-forma-qt` library) | Settings app: Appearance, Desktop (mode, gaps, border, default apps) and Keyboard (preset, layouts, options, repeat) pages | D-Bus `org.skewlinux.Theme1`, `org.skewlinux.Settings1` |
| `skew-settingsd` `[impl]` | Go (`settingsd/`) | Typed, validated access to `compositor.toml` (mode, keyboard, preset, gaps, default apps); one-line in-place edits keep comments | D-Bus `org.skewlinux.Settings1` |
| `skew-themed` `[impl]` | Rust (shares Forma crate) | Wallpaper colour extraction, scheme generation, exports (GTK/terminal; Qt planned) | D-Bus `org.skewlinux.Theme1` (D-018), generated files |
| System helpers | Go | Snapshots, updates, VM/WinBoat lifecycle | System D-Bus, gated by polkit |
| `skew` CLI / Studio | Rust CLI and Qt Studio (D-024, D-027) | `.skew/project.toml` projects, trust, toolchains, Podman services | Podman CLI (argv, no shell) |

Rules:
- The compositor never runs shell UI and never performs privileged operations.
- Every privileged action is a narrow system-bus method checked by polkit; no setuid.
- Config files are the source of truth; GUIs edit the same TOML through `skew-settingsd`.
- Secrets (AI keys, SSH passphrases) go to the Secret Service (`org.freedesktop.secrets`), never TOML.

### `org.skewlinux.Theme1` **[impl]** (D-018)
Object `/org/skewlinux/Theme1` on the session bus, served by `skew-themed serve`.
- Properties (read-only, strings unless noted): `Name`, `Mode` (wallpaper | colors |
  palette), `Appearance` (dark | light), `Variant`, `Seed` (`#RRGGBB`), `Wallpaper`
  (path or ""), `Roundness` (d, 0–1.5), `Motion` (off | reduced | default | playful), `Colors` (a{ss}: resolved
  colour roles for the current appearance, e.g. `on-surface` → `#E6E1DC`).
- Methods: `SetWallpaper(s path, s appearance)` (auto | dark | light),
  `SetColor(s hex)`, `SetAppearance(s)`, `SetVariant(s)`, `SetRoundness(d)`,
  `SetMotion(s)`, `Reset()`, `Wallpapers() → a(sss)` (path, name, palette appearance).
- Invalid input fails with `org.freedesktop.DBus.Error.InvalidArgs` and leaves the
  theme untouched. Every change, including CLI/editor edits, emits one
  `PropertiesChanged` with all properties.

### `org.freedesktop.impl.portal.Settings` **[impl]** (D-020)
Bus name `org.freedesktop.impl.portal.desktop.skew`, object
`/org/freedesktop/portal/desktop`, served by `skew-themed serve`. Namespace
`org.freedesktop.appearance` only: `color-scheme` (u, 1 dark / 2 light),
`accent-color` ((ddd), primary role), `contrast` (u, 0), `reduced-motion`
(u). `SettingChanged` only for keys that changed. Portal routing:
`distro/session/portal/skew-portals.conf` (gtk default, wlr for
Screenshot/ScreenCast via the compositor's wlr-screencopy v3).

### `org.skewlinux.Settings1` **[impl]** (D-018)
Object `/org/skewlinux/Settings1` on the session bus, served by `skew-settingsd`
(D-Bus activated, exits with its bus). Keys are dotted `compositor.toml` paths.
- `GetAll() → a{sv}`, `Get(s key) → v`, `Set(s key, v value)`,
  `Schema() → a(sssdd)` (key, kind, comma-separated choices, min, max).
- Signal `Changed(a{sv})`: all values, after every change, including hand edits
  (1 s poll).
- Keys: `general.mode|terminal|browser|scale`, `keybindings.preset`,
  `input.keyboard.layout|variant|options|repeat_rate|repeat_delay`,
  `layout.outer_gap|inner_gap|border_width|split_ratio` (`master_ratio` accepted as the old name); ranges match
  `compositor/src/config.rs`. Invalid values fail with `InvalidArgs`.
- A write changes one line (or adds one) and must parse back to the new value
  before it replaces the file; otherwise it is refused and the file is untouched.
  The first write seeds the user file from `/etc/skew/compositor.toml`.

## 3. Compositor design

### 3.1 Desktop modes = layout policy + shell profile **[partial: v0]**

The three desktop experiences are **not** three compositors:

| Mode | Default layout policy | Shell profile |
|---|---|---|
| Classic | Floating | Floating taskbar, app menu, tray, titlebar buttons |
| Modern | Floating | Centered dock, overview, widgets, gestures |
| Tiling | Tiling | Minimal floating bar, accent borders, compact density |
| Gaming | — (separate gamescope session, D-008) | Steam gamepad UI |

A *layout policy* decides window geometry. A *shell profile* decides which
layer-shell surfaces, shortcuts and decorations are active. Switching mode
changes both at runtime (`DesktopMode` + `skew-shell-v1` + `mode` IPC); client
processes are untouched because a layout switch only issues new
`xdg_toplevel.configure` sizes and positions. Runtime Classic/Modern/Tiling
switching with `ClassicPanel`, `ModernTopBar`+`ModernDock`, and `TilingBar` is
implemented; 3 visual polish issues remain in screenshot verification.

### 3.2 Window model **[impl]**

- `layout/` — pure functions: `(windows, area, params) -> rects`. No Wayland types.
  Floating: remembered geometry, new windows centred then cascaded. Tiling: Hyprland-style dwindle (`layout/dwindle.rs`): a binary tree per workspace; a new window splits the focused one (side by side if wider than tall, else stacked, recomputed on every layout; new on the right/bottom); a closed window's sibling takes its space and the focus.
- `workspace.rs` — `Workspace<W>`: ordered windows, focus, layout kind, floating
  exceptions, remembered floating geometry. Generic, unit-tested.
- `state.rs` — maps placements onto Smithay's `Space`, sends configures, manages focus.
- 9 workspaces, each with an independent layout policy, per-output workspace sets.
  Inactive workspaces are unmapped from the `Space`; clients keep running.

Planned: more tiling layouts (dwindle, columns, monocle, groups/tabs),
layout-policy trait if a third policy needs per-policy state.

### 3.3 Backends
- winit (nested in X11/Wayland) **[impl]** — development and CI.
- headless (offscreen, for multi-output tests) **[impl]**.
- DRM/KMS + libinput + libseat **[impl: VM-verified]**.

### 3.4 IPC
- Debug socket `$XDG_RUNTIME_DIR/skew-<wayland-socket>.sock`, one line in, one JSON
  line out. `skew-compositor msg <cmd>` **[impl]**. Scripting/testing only.
- Shell ↔ compositor: Wayland protocols (`wlr-layer-shell` **[impl]**;
  `skew-shell-v1` for mode switching, system-menu/search triggers, live Forma
  tokens **[impl]**, overview planned).
- Desktop services: D-Bus (session bus for user, system bus + polkit for privileged).

### 3.5 Rendering and motion (Forma in the compositor) **[impl]**
Rounded corners, borders, shadows and selective blur are compositor shaders
(GLES), driven by Forma tokens. Window open/close/minimise, tiling rearrangement
and workspace transitions are spring animations evaluated per output frame
(presentation-time driven, so they follow refresh rate and cost nothing when idle).
Animations are interruptible: retargeting a spring keeps its current velocity.
Reduced/disabled motion collapses springs to instant or short cross-fades.

## 4. Configuration

TOML under `~/.config/skew/` (user) and `/etc/skew/` (defaults). One file per
domain (`compositor.toml`, `appearance.toml`, `modes/<mode>.toml`). Validated
on load; invalid files keep the last good config and report the error. Live reload
via inotify. **[planned M2]** — M1 uses CLI flags.

## 5. Design system
See docs/DESIGN.md (Skew Forma). Tokens are defined once and generated into Rust,
QML and exported themes, so no component hardcodes colours, radii or motion values.

## 6. Distribution **[planned M7]**
Debian 13 stable + backports (D-001). Skew packages in an own APT repo.
Live ISO via `live-build`; installer via Calamares; Btrfs root with snapper +
grub-btrfs for snapshots and rollback; Flatpak (Flathub) for apps.

## 7. Optional subsystems
- **Skew Play** — SteamOS gaming mode in gamescope, switched to and from in one login; skew-play package, installer "Gaming" step (D-008, D-029) **[impl]**.
- **Skew Bridge** — WinBoat integration (D-009): optional install from the Install tab of Super+Space search (`skew-get`, Docker, pinned WinBoat) **[partial M10]**; search lists WinBoat usage names and opens WinBoat for app selection.
- **Skew Studio** — `.skew/project.toml` projects with hash-pinned trust (D-010, D-024). `skew` CLI v0 and Studio UI `skew-studio`, a front end of the CLI (D-027) **[impl]**.
