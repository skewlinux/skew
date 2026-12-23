# Handoff

_Last updated: 2026-12-23_

Project name: **Skew Linux** (renamed from Veyra OS, D-013). Repo: `github.com/skewlinux/skew` (branch `main`).

## Current milestone
- **M0–M4**: **Done**.
- **M5 (Shell v0 + desktop modes + component gallery)**: **Partially implemented** — Unit 1 (`5a0c886`) and Units 2–4 (`shell/`, `scripts/shell-smoke-test.sh`) pass automated smoke tests; 3 visual polish items observed in Xvfb screenshots remain before marking M5 complete.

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
  - Zero `#RRGGBB` literals, `NumberAnimation`/`PropertyAnimation`, or `QtQuick.Effects` in `shell/qml/`.
  - `cmake --build shell/build`: PASS (`shell/build/skew-shell`, `shell/build/wayland-shell-integration/libskew-layer-shell.so`).
  - `SKEW_SAVE_SCREENSHOTS=/tmp/skew-m5-shots ./scripts/shell-smoke-test.sh`: PASS (all 10 checks: classic, `Super+Esc` open/close/re-open, Switch to Gaming Mode logged, modern, tiling non-overlapping PIDs intact, `Super+Space` search open/filter/close/re-open/switch to classic, live theme reload on compositor, gallery dark & light-compact).
- **Prior milestones retained**: M1–M4 compositor, branding (`branding/svg/`), Plymouth splash (`distro/plymouth/`), Debian 13 test VM (`distro/image/`, `greetd` + `skew-session` DRM).

## Compiles but untested
- Qt6 `LayerShellQt >= 6.0` build path on Debian 13 (built via `Qt6::WaylandClientPrivate` plugin fallback on Ubuntu 24.04 / Qt 6.4.2).
- Real GPU/DRM with `skew-shell`, real multi-monitor/hotplug, real HiDPI fractional-scale rendering.
- Real `logind` `org.freedesktop.login1` poweroff/reboot/suspend via polkit (`SessionActions` verified in dry-run log mode).
- Real `steamos-session-select` handover (deferred to M9).
- Packaging workflow `.github/workflows/packages.yml` on GitHub (only `skew-plymouth-theme` listed; `skew-compositor` / `skew-session` / `skew-shell` packaging TODO).

## Partially implemented
- **M5 visual polish (3 issues observed in Xvfb screenshots under `/tmp/skew-m5-shots`)**:
  1. FIXED: the winit backend sent no frame callbacks to layer surfaces, so Qt stalled mid-spring (also caused 2). Was: `SystemMenu.qml` (`02-system-menu.png`, `03-gaming-mode-feedback.png`) and `SearchOverlay.qml` (`06-search-gaming.png`) rendered partially translucent (`opacity` mid-spring or stuck below `1.0` under software llvmpipe).
  2. FIXED (same cause, panel now turns light). Was: in `07-live-theme-light.png`, the compositor background updated to light (`Test Light`, `roundness=0.25`), while `ClassicPanel` remained dark (investigate live `theme_color`/`theme_done` propagation or `FormaTokens` repaint in `SkewShellClient`).
  3. In `08-gallery-dark.png` and `09-gallery-light-compact.png`, `GalleryWindow` opened at the compositor's default floating window size (`800x520`), clipping the right edge of the `1200x760` gallery layout (needs responsive wrapping / horizontal scroll or wider initial configure).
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
1. Fix the remaining M5 polish issue (`GalleryWindow` sizing/wrapping at `800x520`), re-run `./scripts/shell-smoke-test.sh` with screenshots, and verify visually.
2. Mark M5 complete, then start **M6** (`skew-settingsd`, `skew-themed`, and Skew Control).

## Commands
```bash
cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cmake -S shell -B shell/build && cmake --build shell/build -j"$(nproc)"
./scripts/headless-smoke-test.sh
./scripts/nested-smoke-test.sh
SKEW_SAVE_SCREENSHOTS=/tmp/skew-m5-shots ./scripts/shell-smoke-test.sh
```

