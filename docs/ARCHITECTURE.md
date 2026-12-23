# Veyra Architecture

Status legend: **[impl]** implemented and verified · **[partial]** · **[planned]**.
Decisions referenced as D-NNN live in docs/DECISIONS.md.

## 1. System layers

```
┌──────────────────────────────────────────────────────────────────────┐
│ Apps: Veyra Control, Studio, Software, Play launcher, 3rd-party apps │ Qt6/QML, any toolkit
├──────────────────────────────────────────────────────────────────────┤
│ Shell (layer-shell clients): panels, dock, launcher, notifications,  │ Qt6/QML + LayerShellQt
│ quick settings, overview, lock screen                                │ [planned]
├────────────────────────┬─────────────────────────────────────────────┤
│ veyra-compositor       │ Session services (user D-Bus)               │
│ Rust + Smithay         │ veyra-settingsd, veyra-themed, notifyd,     │
│ window mgmt, layouts,  │ portal backend, studio daemon               │ Go (Rust where it shares
│ rendering, animation,  ├─────────────────────────────────────────────┤ compositor code)
│ input [impl: nested]   │ System services (system D-Bus, polkit)      │
│                        │ snapshots, updates, hardware, VM lifecycle  │ [planned]
├────────────────────────┴─────────────────────────────────────────────┤
│ Debian 13 base: systemd, PipeWire, NetworkManager, BlueZ, polkit,    │ upstream, unmodified
│ Mesa, Xwayland, APT, Flatpak, Podman, QEMU/KVM, gamescope, Btrfs     │ where possible
└──────────────────────────────────────────────────────────────────────┘
```

## 2. Components and boundaries

| Component | Language | Owns | Talks via |
|---|---|---|---|
| `veyra-compositor` | Rust/Smithay | Windows, workspaces, layout policies, rendering, animations, input, outputs | Wayland (std + `veyra-shell-v1` private protocol), IPC socket (debug), D-Bus (config) |
| Shell | Qt6/QML | Panels, dock, launcher, notifications UI, OSDs, lock screen | Wayland layer-shell, foreign-toplevel, ext-workspace, `veyra-shell-v1`; D-Bus |
| `veyra-settingsd` | Go | Reads/writes TOML config, validation, change signals | D-Bus `org.veyra.Settings1` |
| `veyra-themed` | Rust (shares Forma crate) | Wallpaper colour extraction, scheme generation, exports (GTK/Qt/terminal) | D-Bus `org.veyra.Theme1`, generated files |
| System helpers | Go | Snapshots, updates, VM/WinBoat lifecycle | System D-Bus, gated by polkit |
| `veyra` CLI / Studio | Go + Qt | `veyra.toml` projects, toolchains, containers | D-Bus, Podman API |

Rules:
- The compositor never runs shell UI and never performs privileged operations.
- Every privileged action is a narrow system-bus method checked by polkit; no setuid.
- Config files are the source of truth; GUIs edit the same TOML through `veyra-settingsd`.
- Secrets (AI keys, SSH passphrases) go to the Secret Service (`org.freedesktop.secrets`), never TOML.

## 3. Compositor design

### 3.1 Desktop modes = layout policy + shell profile

The three desktop experiences are **not** three compositors:

| Mode | Default layout policy | Shell profile |
|---|---|---|
| Classic | Floating | Floating taskbar, app menu, tray, titlebar buttons |
| Modern | Floating | Centered dock, overview, widgets, gestures |
| Tiling | Tiling | Minimal floating bar, accent borders, compact density |
| Gaming | — (separate gamescope session, D-008) | Steam gamepad UI |

A *layout policy* decides window geometry. A *shell profile* decides which
layer-shell surfaces, shortcuts and decorations are active. Switching mode
changes both at runtime; client processes are untouched because a layout
switch only issues new `xdg_toplevel.configure` sizes and positions.

### 3.2 Window model **[impl]**

- `layout/` — pure functions: `(windows, area, params) -> rects`. No Wayland types.
  Floating: remembered geometry, cascade for new windows. Tiling: master/stack with gaps.
- `workspace.rs` — `Workspace<W>`: ordered windows, focus, layout kind, floating
  exceptions, remembered floating geometry. Generic, unit-tested.
- `state.rs` — maps placements onto Smithay's `Space`, sends configures, manages focus.
- 9 workspaces, each with an independent layout policy. Inactive workspaces are
  unmapped from the `Space`; clients keep running.

Planned: per-output workspace sets (M3), more tiling layouts (dwindle, columns,
monocle, groups/tabs), animated transitions (M4), layout-policy trait if a third
policy needs per-policy state.

### 3.3 Backends
- winit (nested in X11/Wayland) **[impl]** — development and CI.
- headless (offscreen, for multi-output tests) **[planned M2]**.
- DRM/KMS + libinput + libseat **[planned M3]**.

### 3.4 IPC
- Debug socket `$XDG_RUNTIME_DIR/veyra-<wayland-socket>.sock`, one line in, one JSON
  line out. `veyra-compositor msg <cmd>` **[impl]**. Scripting/testing only.
- Shell ↔ compositor: Wayland protocols (standard first; `veyra-shell-v1` for mode
  switching, overview, Forma tokens) **[planned M5]**.
- Desktop services: D-Bus (session bus for user, system bus + polkit for privileged).

### 3.5 Rendering and motion (Forma in the compositor) **[planned M4]**
Rounded corners, borders, shadows and selective blur are compositor shaders
(GLES), driven by Forma tokens. Window open/close/minimise, tiling rearrangement
and workspace transitions are spring animations evaluated per output frame
(presentation-time driven, so they follow refresh rate and cost nothing when idle).
Animations are interruptible: retargeting a spring keeps its current velocity.
Reduced/disabled motion collapses springs to instant or short cross-fades.

## 4. Configuration

TOML under `~/.config/veyra/` (user) and `/etc/veyra/` (defaults). One file per
domain (`compositor.toml`, `appearance.toml`, `modes/<mode>.toml`). Validated
on load; invalid files keep the last good config and report the error. Live reload
via inotify. **[planned M2]** — M1 uses CLI flags.

## 5. Design system
See docs/DESIGN.md (Veyra Forma). Tokens are defined once and generated into Rust,
QML and exported themes, so no component hardcodes colours, radii or motion values.

## 6. Distribution **[planned M7]**
Debian 13 stable + backports (D-001). Veyra packages in an own APT repo.
Live ISO via `live-build`; installer via Calamares; Btrfs root with snapper +
grub-btrfs for snapshots and rollback; Flatpak (Flathub) for apps.

## 7. Optional subsystems
- **Veyra Play** — SteamOS gaming mode (D-008) **[planned M9]**.
- **Veyra Bridge** — WinBoat integration (D-009) **[planned M10]**.
- **Veyra Studio** — `veyra.toml` projects with explicit trust (D-010) **[planned M8]**.
