# Project structure

```
site/                     Showcase website (Go, stdlib only): serves or exports a static site;
                           screenshots/ is the gallery source (see its README)
Cargo.toml                 Rust workspace
cli/                       skew-cli: the `skew` command (Rust, clap; D-024). project.toml,
                           trust store, toolchain status, Podman services (M8 v0)
  src/project.rs           project.toml: parse, validate, detect toolchains, hash
  src/trust.rs             per-user trust store: evaluate, trust, untrust, require_trusted
  src/services.rs          service validation and podman argv (pure, unit-tested)
  src/commands.rs          init, status, trust, services (print text, run podman)
  src/json.rs              `--json` output read by Skew Studio (D-027)
forma/                     Skew Forma crate: colour roles (Material 3 schemes, WCAG
                           contrast), .forma.toml themes, shape tokens, springs
  palettes/                Built-in handcrafted palettes (default: skew-amber)
distro/wallpapers/         skew-wallpapers .deb: 48 official wallpapers (2720x1530 JPEG) +
                           one <slug>.forma.toml theme each, manifest.json; installs to
                           /usr/share/backgrounds/skew/ (default: amber-horizon-bird)
themed/                    skew-themed: wallpaper seed extraction (image decoding), theme
                           file writes (atomic), CLI: wallpaper/colors/show/reset (M6)
  src/ops.rs               Theme changes shared by the CLI and the D-Bus service
  src/service.rs           `serve`: org.skewlinux.Theme1 on the session bus (zbus)
  src/portal.rs            org.freedesktop.impl.portal.Settings backend (D-020)
settingsd/                 skew-settingsd (Go, godbus): org.skewlinux.Settings1 over
                           compositor.toml; schema.go, tomledit.go (comment-preserving edits)
compositor/                skew-compositor (Rust, Smithay)
  src/theme.rs             Active theme: loads/polls theme.forma.toml
  src/anim.rs              Spring motion for tiled windows on layout changes
  src/render.rs            Render element list shared by winit and DRM backends
  src/screencopy.rs        wlr-screencopy v3 (grim, xdg-desktop-portal-wlr), shm buffers
  src/border.rs            Rounded border + shadow around tiled windows
  src/decor.rs             Forma title bars of floating windows (icon, title, buttons, hit-testing)
  src/icons.rs             app_id → desktop file → icon theme lookup and rasterising (D-026)
  src/shaders.rs           GLES shaders: frame (border/shadow), rounded content clip
  src/main.rs              CLI, `msg` client, startup
  src/config.rs            TOML config + CLI flags, validation, legacy `veyra` path fallback
  src/focus.rs             Keyboard focus target (Wayland surface or X11 window)
  src/window.rs            WindowExt: one interface over xdg and X11 windows
  src/xwayland.rs          Xwayland + X11 window manager
  src/layer_shell.rs       wlr-layer-shell (panels, docks, wallpapers), exclusive zones
  src/state.rs             Compositor state, applies layouts to the Space, actions
  src/workspace.rs         Generic workspace model (unit-tested)
  src/layout/              Pure layout policies: floating.rs, tiling.rs
  src/handlers.rs          Wayland protocol handlers
  src/scale.rs             Output scale, wp-fractional-scale-v1, wp-viewporter
  src/headless.rs          Headless backend: virtual outputs, frame timer, no renderer
  src/cursor.rs            Pointer drawing (client surfaces, xcursor theme), wp-cursor-shape
  src/input.rs             Input routing
  src/keymap.rs            Shortcut presets (Skew/Omarchy/Hyprland/Windows/macOS), combo parsing
  src/grabs.rs             Interactive move grab
  src/ipc.rs               Debug IPC socket (JSON)
  src/skew_shell.rs        `skew-shell-v1` protocol handler (modes, tokens, menu/search triggers)
  src/security.rs          wp-security-context-v1: sandboxed clients lose the privileged globals
  src/winit.rs             Nested backend + rendering
protocols/                 Wayland protocol XMLs (`skew-shell-v1.xml`, `wlr-layer-shell-unstable-v1.xml`)
shell/                     `skew-shell` (Qt6/QML + C++ Wayland/Forma backend), `skew-control`
                           and `skew-studio`
  src/control/             Skew Control: main, ThemeClient (org.skewlinux.Theme1 over QtDBus)
  src/NotificationServer.* org.freedesktop.Notifications server + popup model (D-019)
  src/PolkitAgent.*        polkit authentication agent (password prompts, D-023; built with PolkitQt6-1)
  src/AppIconProvider.*    `image://appicon/<app_id>` for window lists (D-026)
  qml/control/             Skew Control window and pages (Appearance, Desktop, Keyboard)
  control.qrc, data/       Skew Control resources and .desktop entry
  src/studio/              Skew Studio: main, StudioController (runs `skew`), StudioOutput (parsing)
  qml/studio/, studio.qrc  Skew Studio window, project page and dialog (D-027)
  src/packages/            Skew Packages: main, PackagesClient (PackageKit search/install/remove)
  qml/packages/, packages.qrc  Skew Packages window
  data/skew-get            root helper for the Install tab (WinBoat, Bazaar; pkexec, org.skewlinux.get)
  CMakeLists.txt           Qt6/CMake build (`LayerShellQt >= 6.0` or `Qt6::WaylandClientPrivate` fallback)
  src/                     FormaTokens, FormaSpring, SkewShellClient, LayerWindow, WaylandLayerShellPlugin, models
  qml/components/          13 shared `Forma*.qml` UI components, plus `AppIcon.qml`
  qml/gallery/             `GalleryWindow.qml` (all components, states, themes, densities)
  qml/shell/               Mode profiles (`ClassicPanel`, `ModernTopBar`, `ModernDock`, `TilingBar`), `SystemMenu`, `SearchOverlay`, `PolkitDialog`
data/compositor.toml       Annotated example config (validated by a unit test)
scripts/nested-smoke-test.sh  Headless runtime test (compositor + Xwayland + waybar)
scripts/studio-smoke-test.sh  Skew Studio runtime test (real clicks, stub podman/pkcon)
scripts/shell-smoke-test.sh   Headless runtime test (`skew-shell` modes, menus, search, theme reload, gallery)
scripts/*package*             Release tag parser (+ tests) and .deb checker
scripts/packages-test.sh      Builds every package in packages.tsv (host, structure test) and checks the .debs
.github/workflows/packages.yml  Tag-triggered release of one .deb to skewlinux/packages
.github/packages.tsv          Releasable packages and their build scripts
branding/                  Canonical SVGs (bird, wordmark, lockup), generated icons/PNGs, boot preview
distro/plymouth/           Boot splash theme, .deb builder, X11 test, frame sources
distro/packages/            .deb builders for Skew's components (one directory per package: VERSION,
                           debian/control template, build-deb.sh); lib/deb.sh shared helpers;
                           build-in-trixie.sh builds them all in a Debian 13 chroot
distro/image/              Debian 13 test-VM image builder and QEMU runner
distro/iso/                Native live-build images, signed package downloads, QEMU install and recovery checks
.github/workflows/iso.yml  Manual candidate builds and amd64 installation checks
distro/installer/          Calamares settings + branding (loaded with `calamares -c`), skew-apply
                           (applies the shortcut, browser and gaming choices), skew-install launcher
distro/rootfs/             Files overlaid on the image (os-release, issue)
distro/snapshots/          skew-snapshots-setup (snapper on Btrfs), skew-rollback (swap @, undo, clean),
                           GRUB snapshot menu (skew-grub-snapshots + path unit, D-028)
distro/apt/                Skew APT config: archive key, signed source, backports and pins (package skew-apt-config)
distro/play/               Skew Play (gaming mode, D-029): os-session-select hook, non-root
                           steamos-polkit-helpers, ChimeraOS gamescope-session files (upstream/)
distro/session/            skew-session launcher, wayland-session entry, app defaults (xdg/),
                           session D-Bus activation files (dbus/), xdg-desktop-portal
                           backend file + routing config (portal/)
docs/                      Architecture, decisions, roadmap, design, building
  plans/                    Proposals for future milestones (not implemented)
.github/handoff.md         Current work status
AGENTS.md                  Contributor rules and commands
```
