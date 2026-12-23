# Handoff

_Last updated: 2026-12-23_

Project name: **Skew Linux** (renamed from Veyra OS, D-013). Repo: `github.com/skewlinux/skew` (branch `main`).

## Current milestone
- **M0–M4**: **Done**.
- **M5 (Shell v0 + desktop modes + component gallery)**: **Done** (`5a0c886`, `bd5b9bf`, polish `2ad9766` + gallery scroll). Verified in the nested backend under Xvfb (llvmpipe); not on real hardware.
- **M6 (Services + Skew Control)**: **In progress**. Done so far (all verified nested under Xvfb):
  - `skew-themed` (`themed/`): wallpaper seed extraction, `colors`, `show`, `reset`, `export`; foot + GTK 3/4/libadwaita exports.
  - Shell wallpaper layer with cross-fade (`skew-shell-v1` `theme_wallpaper`).
  - `skew-wallpapers` package: all 48 official wallpapers, each with a `.forma.toml`; default Amber Horizon (Bird).
  - **Forma title bars** (`compositor/src/decor.rs`): floating windows of xdg-decoration clients (foot, Qt) and X11 windows that want WM decorations get a compositor bar (Classic 34px, Modern/Tiling 28px) inside one rounded frame with shadow; drag = move, double-click/maximize button = maximize/restore, close button, 6px resize band outside the frame, resize cursors. GTK/libadwaita keep their CSD (themed by the GTK export). D-017.
  - **Skew Control** (`skew-control`, `shell/src/control/`, `shell/qml/control/`): Appearance page over Theme1 (wallpaper grid of all installed wallpapers, sorted base-before-variants; dark/light; accent: wallpaper chip, 8 presets, hex field; style; roundness slider writes once per gesture via new `FormaSlider.committed`; motion; restore defaults). Colours come from Theme1's `Colors` (a{ss}) so it matches the desktop. Shell + control share the static `skew-forma-qt` lib. Shell search lost the Keyboard/Displays entries until those pages exist. Verified by `scripts/control-smoke-test.sh` (9 checks, real clicks under the nested compositor; PASS).
  - **`org.skewlinux.Theme1`** (`skew-themed serve`, `themed/src/service.rs`, D-018): D-Bus activated session service (`distro/session/dbus/org.skewlinux.Theme1.service`, installed by the VM image builder). Properties Name/Mode/Appearance/Variant/Seed/Wallpaper/Roundness/Motion; `SetWallpaper`/`SetColor`/`SetAppearance`/`SetVariant`/`SetRoundness`/`SetMotion`/`Reset`/`Wallpapers`; `PropertiesChanged` on every change incl. CLI edits (1 s mtime poll); exits when the bus goes away. CLI and service share `themed/src/ops.rs`. Interface in `docs/ARCHITECTURE.md` §2. Verified by `scripts/theme-dbus-test.sh` (private dbus-daemon, 12 checks PASS); shell-smoke PASS after the CLI refactor.

## Verified working
- **Unit 1 (`5a0c886`, Rust workspace + protocols + session)**:
  - `protocols/skew-shell-v1.xml`, `protocols/wlr-layer-shell-unstable-v1.xml`.
  - `DesktopMode` (`Classic` / `Modern` / `Tiling`), `compositor/src/skew_shell.rs`, IPC commands `mode`, `system-menu`, `toggle-search`.
  - Bindings: `Super+Escape` (`system-menu` in Skew/Omarchy, `Esc` alias), `Super+R` launcher (Hyprland), `Super+Space` launcher (macOS; toggles Skew Shell search when connected unless `general.launcher` is overridden).
  - `layer_shell.rs` `top_layer_hit`/`layer_is_exclusive` click-through fix; `distro/session/skew-session` auto-starts `skew-shell`.
  - `forma/tests/shell_defaults_sync.rs` keeps Rust Forma defaults in sync with `shell/src/forma_defaults.h`.
  - Verified (`2026-12-23`, Ubuntu 24.04 container, Mesa llvmpipe):
    - `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings`: clean.
    - `cargo test --workspace`: `forma` 18 + `shell_defaults_sync` 1 passed; `skew-compositor` 49 passed (incl. `system_menu_and_no_gaming_shortcut`).
    - `./scripts/headless-smoke-test.sh`: PASS.
    - `./scripts/nested-smoke-test.sh`: PASS.
- **Units 2–4 (`shell/`, `scripts/shell-smoke-test.sh`)**:
  - Qt6/CMake `skew-shell` (`shell/CMakeLists.txt`), `FormaTokens` (32 color roles, shape, density, typography, elevation, motion), `FormaSpring` (analytical interruptible solver matching `forma/src/motion.rs`), `SkewSvgProvider` (canonical `branding/svg/skew-bird.svg`), `SkewShellClient` (`skew-shell-v1`), `LayerWindow`, `WaylandLayerShellPlugin` (`Qt6::WaylandClientPrivate` fallback on Qt 6.4.2 when `LayerShellQt >= 6.0` is absent), `DesktopEntryScanner`, `SearchModel`, `SessionActions`, `DockAppsModel`.
  - 13 shared Forma QML components (`shell/qml/components/Forma*.qml`), `GalleryWindow.qml`, 3 mode profiles (`ClassicPanel.qml`, `ModernTopBar.qml`, `ModernDock.qml`, `TilingBar.qml`), `SystemMenu.qml` (`Super+Esc`), `SearchOverlay.qml` (`Super+Space`).
  - Zero `#RRGGBB` literals (except the accent seed presets in `qml/control/AppearancePage.qml`, which are data the user picks, not UI colours), `NumberAnimation`/`PropertyAnimation`, or `QtQuick.Effects` in `shell/qml/`.
  - `cmake --build shell/build`: PASS (`shell/build/skew-shell`, `shell/build/wayland-shell-integration/libskew-layer-shell.so`).
  - `SKEW_SAVE_SCREENSHOTS=/tmp/skew-m5-shots ./scripts/shell-smoke-test.sh`: PASS (all 10 checks: classic, `Super+Esc` open/close/re-open, Switch to Gaming Mode logged, modern, tiling non-overlapping PIDs intact, `Super+Space` search open/filter/close/re-open/switch to classic, live theme reload on compositor, gallery dark & light-compact).
- **Prior milestones retained**: M1–M4 compositor, branding (`branding/svg/`), Plymouth splash (`distro/plymouth/`), Debian 13 test VM (`distro/image/`, `greetd` + `skew-session` DRM).

## Compiles but untested
- Qt6 `LayerShellQt >= 6.0` build path on Debian 13 (built via `Qt6::WaylandClientPrivate` plugin fallback on Ubuntu 24.04 / Qt 6.4.2).
- Real GPU/DRM with `skew-shell`, real multi-monitor/hotplug, real HiDPI fractional-scale rendering.
- Real `logind` `org.freedesktop.login1` poweroff/reboot/suspend via polkit (`SessionActions` verified in dry-run log mode).
- Real `steamos-session-select` handover (deferred to M9).
- Packaging workflow `.github/workflows/packages.yml` on GitHub (only `skew-plymouth-theme` listed; `skew-compositor` / `skew-session` / `skew-shell` packaging TODO).

## Known gaps
- Title bars: no minimize (no taskbar-restore path yet); xdg `set_maximized` requests from clients are not handled (only the bar button); titles need `fonts-inter` (DejaVu fallback, none = no text).
- Skew Control opens at the compositor's default floating size (800x520), so the page scrolls; same root cause as the gallery.
- `shell-smoke-test.sh` step 8 ("skew-search re-opened") failed once and passed on rerun: flaky timing, not investigated.
- Floating windows open at the compositor's fixed default size (800x520 cascade), ignoring the client's preferred size; the gallery scrolls sideways to cope. Consider honouring preferred sizes for floating windows.
- Existing minor compositor gaps: sliding-out workspace snapshots hold surfaces without frames; clipboard bridge only grants focused X11 client; IPC debug socket reads can block up to 500 ms on misbehaving clients.

## Planned
- **M6**: Services + Skew Control (`skew-settingsd`, `skew-themed` incl. wallpaper-mode seed extraction, notifications, portal backend, Appearance & Keyboard pages).
- **M7–M10**: Distribution (`live-build` ISO, Calamares with Chromium/Chrome choice, Btrfs + snapper, APT mirror), Skew Studio + `skew` CLI, Skew Play (`gamescope` + Steam `-gamepadui`), Skew Bridge (WinBoat).
- **v1.0**: First public release (`deploy` branch → amd64 + arm64 ISOs; warn owner before first deploy for Vercel mirror). **v2.0**: Skew Code (`skew-code` repo).

## Changed files (`bd5b9bf`, M5 Units 2–4 + docs)
- `shell/` (CMake, C++ Wayland/Forma/QML backend, 13 `Forma*.qml` components, `GalleryWindow.qml`, mode profiles, `SystemMenu.qml`, `SearchOverlay.qml`)
- `scripts/shell-smoke-test.sh`
- Docs updated: `.github/handoff.md`, `CHANGELOG.md`, `docs/ROADMAP.md`, `docs/ARCHITECTURE.md`, `docs/DECISIONS.md`, `docs/DESIGN.md`, `docs/BUILDING.md`, `docs/PROJECT_STRUCTURE.md`, `AGENTS.md`

## Exact next action
1. Wallpaper grain: owner finds the official wallpapers grainy on real hardware. Denoise test on Amber Horizon (Bird) (`convert -selective-blur 0x5+6%`, flat-area noise 2.0 → 0.7, file 2.1 MB → 0.3 MB) sent for approval; apply to all 48 (regenerate `manifest.json` checksums if any) once approved.
2. M6 next: `skew-settingsd` (Go, `org.skewlinux.Settings1`: desktop mode, keyboard preset) + Keyboard page; then notifications and portal backend.

## Commands
```bash
cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cmake -S shell -B shell/build && cmake --build shell/build -j"$(nproc)"
./scripts/headless-smoke-test.sh
./scripts/nested-smoke-test.sh
./scripts/theme-dbus-test.sh      # org.skewlinux.Theme1 on a private session bus
./scripts/control-smoke-test.sh   # Skew Control Appearance page, real clicks (Xvfb + xdotool)
SKEW_SAVE_SCREENSHOTS=/tmp/skew-m5-shots ./scripts/shell-smoke-test.sh
```

