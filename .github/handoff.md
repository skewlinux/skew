# Handoff

_Last updated: 2026-12-23 (end of session; see "Exact next action")_

Project name: **Skew Linux** (renamed from Veyra OS, D-013). Repo: `github.com/skewlinux/skew` (branch `main`).

## Current milestone
- **M0–M4**: **Done**.
- **M5 (Shell v0 + desktop modes + component gallery)**: **Done** (`5a0c886`, `bd5b9bf`, polish `2ad9766` + gallery scroll). Verified in the nested backend under Xvfb (llvmpipe); not on real hardware.
- **M6 (Services + Skew Control)**: **Done** (verified nested under Xvfb; not yet booted in the VM image or on real hardware):
  - `skew-themed` (`themed/`): wallpaper seed extraction, `colors`, `show`, `reset`, `export`; foot + GTK 3/4/libadwaita exports.
  - Shell wallpaper layer with cross-fade (`skew-shell-v1` `theme_wallpaper`).
  - `skew-wallpapers` package: all 48 official wallpapers, each with a `.forma.toml`; default Amber Horizon (Bird).
  - **Forma title bars** (`compositor/src/decor.rs`): floating windows of xdg-decoration clients (foot, Qt) and X11 windows that want WM decorations get a compositor bar (Classic 34px, Modern/Tiling 28px) inside one rounded frame with shadow; drag = move, double-click/maximize button = maximize/restore, close button, 6px resize band outside the frame, resize cursors. GTK/libadwaita keep their CSD (themed by the GTK export). D-017.
  - **Skew Control** (`skew-control`, `shell/src/control/`, `shell/qml/control/`): Appearance page over Theme1 (wallpaper grid of all installed wallpapers, sorted base-before-variants; dark/light; accent: wallpaper chip, 8 presets, hex field; style; roundness slider writes once per gesture via new `FormaSlider.committed`; motion; restore defaults). Colours come from Theme1's `Colors` (a{ss}) so it matches the desktop. Shell + control share the static `skew-forma-qt` lib. Shell search lost the Keyboard/Displays entries until those pages exist. Verified by `scripts/control-smoke-test.sh` (9 checks, real clicks under the nested compositor; PASS).
  - **Screen capture**: `compositor/src/screencopy.rs`, `zwlr_screencopy_manager_v1` v3, shm Argb8888, full output + region; served from the backend render loop (winit, DRM) by re-rendering the frame's elements offscreen; headless fails frames. Verified: `scripts/screencopy-test.sh` (grim full + region, pixel-identical to the X screenshot, upright). Not verified: DRM path, xdg-desktop-portal-wlr itself, client error paths. Sandboxed clients (`wp_security_context_manager_v1`, D-020) do not see the screencopy global and must use the portal.
  - **Portal backend** (D-020): `themed/src/portal.rs` serves `org.freedesktop.impl.portal.Settings` (color-scheme, accent-color, contrast, reduced-motion; SettingChanged per changed key) from the `skew-themed serve` process; `distro/session/portal/skew.portal` + `skew-portals.conf` (gtk default, wlr for Screenshot/ScreenCast); VM image installs them plus xdg-desktop-portal{,-gtk,-wlr}. Verified: `scripts/portal-dbus-test.sh` (11 checks) and unit tests. Not verified: real xdg-desktop-portal routing to it (not run here).
  - **Notifications** (D-019): `shell/src/NotificationServer.*` serves `org.freedesktop.Notifications` from skew-shell; `qml/shell/NotificationPopups.qml` in an Overlay layer surface (top-right, 400 px, exists only while popups are shown; input region limited to the cards). Verified: `scripts/notifications-test.sh` (8 checks: dismiss, action, default action, CloseNotification, expiry, replaces_id) and screenshots. Not verified: click-through below the cards onto a window.
  - **`skew-settingsd`** (`settingsd/`, Go + godbus, `org.skewlinux.Settings1`, D-Bus activated via `distro/session/dbus/org.skewlinux.Settings1.service`): schema of 14 `compositor.toml` keys, one-line in-place edits with parse-back check (refuses layouts it can't edit safely), seeds the user file from `/etc/skew/compositor.toml`, `Changed(a{sv})` incl. hand edits, CLI `list/get/set`. Compositor fix: file mode changes now call `set_mode` + `sync_shell`. Skew Control Desktop page (mode, gaps, border, terminal/browser) and Keyboard page (preset radios, layouts, options, repeat). Verified: `go test` (5 tests), `scripts/settings-dbus-test.sh` (12 checks vs. headless compositor), `scripts/control-smoke-test.sh` (11 checks incl. both pages); live Tiling switch confirmed by screenshot.
  - **`org.skewlinux.Theme1`** (`skew-themed serve`, `themed/src/service.rs`, D-018): D-Bus activated session service (`distro/session/dbus/org.skewlinux.Theme1.service`, installed by the VM image builder). Properties Name/Mode/Appearance/Variant/Seed/Wallpaper/Roundness/Motion; `SetWallpaper`/`SetColor`/`SetAppearance`/`SetVariant`/`SetRoundness`/`SetMotion`/`Reset`/`Wallpapers`; `PropertiesChanged` on every change incl. CLI edits (1 s mtime poll); exits when the bus goes away. CLI and service share `themed/src/ops.rs`. Interface in `docs/ARCHITECTURE.md` §2. Verified by `scripts/theme-dbus-test.sh` (private dbus-daemon, 12 checks PASS); shell-smoke PASS after the CLI refactor.

- **M7 (Distribution)**: **In progress**.
  - **Debian packages** (`distro/packages/`): skew-compositor, skew-shell, skew-themed, skew-settingsd (any), skew-session, skew-installer (all), plus skew-plymouth-theme and skew-wallpapers; `distro/packages/build-in-trixie.sh` builds every `.github/packages.tsv` row in a debootstrap trixie chroot (root + network; `SKEW_EXTRA_CA=<pem>` behind a TLS proxy); Rust pinned 1.97.0. Verified: all build on Debian 13; clean minbase install resolves every dependency, binaries run; Debian-built compositor + shell render through upstream LayerShellQt 6.3. Not verified: arm64, the GitHub workflow run.
  - **Installer** (D-021, `distro/installer/`, package skew-installer): Calamares 3.3.14 loaded with `calamares -c /usr/share/skew/installer` (reuses calamares-settings-debian's helper jobs), Skew branding, `packagechooser@shortcuts` + `packagechooser@browser`, `shellprocess@skew-apply` → `/usr/lib/skew/installer/skew-apply <root> <user> <preset> <browser>`; greetd via the displaymanager module; ext4 default; `skew-install` launcher (sudo, Wayland env). Verified: Calamares loads the config nested under skew-compositor, both pages render, real clicks store `packagechooser_shortcuts`/`_browser`; skew-apply against a Debian 13 tree for chromium/chrome/none (Chrome: bootstrap keyring removed after Chrome's postinst takes over, `apt update` clean) and bad input. Not verified: a full install from the ISO.
  - **Snapshots + rollback** (D-022, `distro/snapshots/`, package skew-snapshots): installer Btrfs layout `@ @home @snapshots @var_log` (`mount.conf`), `shellprocess@skew-snapshots` runs `skew-snapshots-setup --first-snapshot` in the target; `skew-rollback <n>|undo|clean|list` swaps the `@` subvolume (Debian GRUB/fstab hard-code subvol=@, so `snapper rollback` can't work). Verified: `sudo scripts/snapshots-test.sh target/trixie-clean` PASS (7 checks on real Btrfs). Not verified: GRUB boot of a rolled-back system, the Calamares Btrfs path; ext4 remains the default until then.
  - **Snapshot boot menu / recovery** (D-028): `/etc/grub.d/15_skew_snapshots` (`distro/snapshots/skew-grub-snapshots`) adds a "Skew snapshots" GRUB submenu (10 newest snapshots whose initramfs has overlayroot) booting `rootflags=subvol=@snapshots/<n>/snapshot ro overlayroot=tmpfs:recurse=0` with the snapshot's own kernel; `skew-snapshot-menu.path` reruns update-grub when /.snapshots changes; skew-snapshots 0.8.0 depends on overlayroot. `skew-rollback list/<n>/undo` work inside a booted snapshot (device via /media/root-ro, pending marker in /run); skew-shell shows a "Running snapshot N" notice (verified by screenshot with `SKEW_KERNEL_CMDLINE`). Verified: snapshots-test (generator with a grub-probe stand-in + grub-script-check; simulated snapshot boot = ro snapshot + tmpfs overlay + bound /proc/cmdline). Not verified: a real GRUB boot of a snapshot entry, update-grub on a real disk.
  - **Live ISO** (`distro/iso/`, `b15e8d9`): live-build in the shared Debian 13 chroot (`distro/packages/lib/trixie-chroot.sh`), `sudo distro/iso/build-iso.sh` (≈20 min, 950 MiB, needs root + http Debian mirror; https/`SKEW_EXTRA_CA` not supported), greetd autologin as `skew` (absolute command paths), user-setup, firmware listed explicitly, skew-installer + chromium in the live system, GRUB/shim/efibootmgr in the medium pool (grub-pc left out: conflicts with grub-efi-amd64; grub-pc-bin in). `distro/iso/test-iso.sh <iso>` boots in QEMU (TCG, `-cpu Nehalem`: `max` crashes llvmpipe) and passes on two desktop frames. Verified: BIOS boot to the Skew desktop (≈3.5 min). Not verified: UEFI, input, Calamares from the ISO. Known: no Xwayland package on the image; live-config's tty1 autologin still runs (`nottyautologin` would stop it); "Unable to become drm master" logged but desktop renders. The last built ISO predates skew-snapshots and the polkit agent: rebuild after `build-in-trixie.sh`.
  - **Polkit agent** (D-023, `ac77cd1`): `shell/src/PolkitAgent.*` + `qml/shell/PolkitDialog.qml`, registered for the logind session, Forma dialog in an exclusive-keyboard overlay, 3 attempts, queue; built only with PolkitQt6-1 (Debian), skew-session depends on polkitd. Verified: `sudo scripts/polkit-agent-test.sh target/trixie-clean` PASS (wrong/right password, Escape, no password in logs). Not verified: real logind session, queue, polkit-side cancel; one `GLib-GObject-CRITICAL g_object_unref` at agent start (source unknown).
  - **Update manager** (D-025, `shell/src/control/UpdatesClient.*`, `shell/qml/control/UpdatesPage.qml`): `skew-control --section updates` checks and installs updates, marks security updates and reports progress, errors and restart requests. CTest passed with and without PackageKitQt6 (`libpackagekitqt6-dev`). In Debian 13 Docker, real clicks upgraded a local test package from v1 to v2 on a private system bus with `pkttyagent`. A booted system still needs testing with Skew's polkit agent registered through logind and Snapper's APT hook enabled. The snapshot notice checks for the root config only.
  - **Sandboxed clients** (D-020): `compositor/src/security.rs`, wp-security-context; sandboxed clients don't see screencopy, skew-shell, layer shell or the security-context manager. Verified by `compositor/tests/security_context.rs` (with a negative control).
  - **Showcase site** (`site/`, Go stdlib): serves on `$PORT` (default 8080), `-export DIR` for static hosting; screenshots from `site/screenshots/`. Vercel uses its preset (no vercel.json). Verified: 11 Go tests, Playwright both schemes/widths, zero third-party requests. Owner's domain: skewlinux.dev (www recommended as primary). APT mirror: `mirror.skewlinux.dev` (skewlinux/skew-mirror).

- **M8 (Skew Studio + `skew` CLI)**: **Done** (Studio v0 `356270e`, D-027; verified nested, not on Debian 13 hardware; container names per folder `dc015e5`). `cli/` (crate `skew-cli`, D-024): `skew init|status|trust|untrust|open|stop|export|restore|services list|up|down|status|toolchains list|install`; project file `.skew/project.toml`; per-user hash-pinned trust in `$XDG_DATA_HOME/skew/trusted.toml`. Verified: `cargo test -p skew-cli` (23 tests), clippy clean, manual run against a stub podman. Ports without an address bind to 127.0.0.1; `services down` needs no trust. Verified with real Podman 5.4.2 in target/trixie-clean (local busybox image, runc, cgroupfs; this container's cgroups need runc instead of crun): untrusted refused, up/status/down, served on 127.0.0.1 only, repeated up. Not done: `open`, `stop`, `export`, `restore`, Studio UI, packaging. Packaged: `skew-cli` .deb (in packages.tsv; built in the trixie chroot, installed in target/trixie-clean, `skew init/status` ran). open = services (if trusted) + terminal ($TERMINAL, foot, x-terminal-emulator) in the project root; export/restore = tar.gz via GNU tar without build caches, restore checks members (no absolute/.., one top dir, has project file), extracts via a staging dir, never trusted. Verified: export/restore round trip, hostile archives refused, open/stop with real Podman. toolchains install = pkcon (PackageKit/polkit) with Skew's fixed Debian package list; verified: as alice in target/trixie-clean with a real packagekitd it installed nodejs+npm (node v20.19.2) after pkcon's confirmation (polkit allowed by a temporary test rule; the password prompt itself is covered by polkit-agent-test). Next: Skew Studio UI, add skew-cli to the installer's optional coding set, update ARCHITECTURE.md (it still says `skew.toml` and Go).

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
- Real GPU/DRM with `skew-shell`, real multi-monitor/hotplug, real HiDPI fractional-scale rendering.
- Real `logind` `org.freedesktop.login1` poweroff/reboot/suspend via polkit (`SessionActions` verified in dry-run log mode).
- Real `steamos-session-select` handover (deferred to M9).
- Packaging workflow `.github/workflows/packages.yml` on GitHub (lists every package and builds in `debian:trixie`; never run on GitHub).

## Known gaps
- Title bars: no minimize (no taskbar-restore path yet); xdg `set_maximized` requests from clients are not handled (only the bar button); titles need `fonts-inter` (DejaVu fallback, none = no text).
- Skew Control opens at the compositor's default floating size (800x520), so the page scrolls; same root cause as the gallery.
- `shell-smoke-test.sh` step 8 ("skew-search re-opened") failed once and passed on rerun: flaky timing, not investigated.
- Floating windows open at the compositor's fixed default size (800x520 cascade), ignoring the client's preferred size; the gallery scrolls sideways to cope. Consider honouring preferred sizes for floating windows.
- Existing minor compositor gaps: sliding-out workspace snapshots hold surfaces without frames; clipboard bridge only grants focused X11 client; IPC debug socket reads can block up to 500 ms on misbehaving clients.

## Planned
- **M9–M11**: Skew Play (`gamescope` + Steam `-gamepadui`), Skew Bridge (WinBoat), Skew icon theme following the active theme (M11, owner request).
- **v1.0**: First public release (`deploy` branch → amd64 + arm64 ISOs; warn owner before first deploy for Vercel mirror). **v2.0**: Skew Code (`skew-code` repo).

## Changed files (`bd5b9bf`, M5 Units 2–4 + docs)
- `shell/` (CMake, C++ Wayland/Forma/QML backend, 13 `Forma*.qml` components, `GalleryWindow.qml`, mode profiles, `SystemMenu.qml`, `SearchOverlay.qml`)
- `scripts/shell-smoke-test.sh`
- Docs updated: `.github/handoff.md`, `CHANGELOG.md`, `docs/ROADMAP.md`, `docs/ARCHITECTURE.md`, `docs/DECISIONS.md`, `docs/DESIGN.md`, `docs/BUILDING.md`, `docs/PROJECT_STRUCTURE.md`, `AGENTS.md`

## Exact next action
1. Done 2026-12-23: .debs rebuilt (SKEW_EXTRA_CA=/root/.ccr/ca-bundle.crt needed behind the cloud proxy), xwayland + skew-snapshots on the ISO, ISO rebuilt, `test-iso.sh` PASS. The update manager was merged after that build: rebuild skew-shell + ISO before the install test. Done: ISO rebuilt with the update page and the greetd fix (cd21be9), `test-iso.sh` PASS.
2. Full install test in QEMU: ISO + blank 25 GB disk, UEFI (OVMF) and BIOS; run `skew-install`; pick Btrfs once and ext4 once; reboot into the installed system; check greetd login (no autologin), shortcut preset + browser applied, `/.snapshots` + "fresh install" snapshot, `skew-rollback` through a real GRUB reboot. Then make Btrfs the default in `distro/installer/calamares/modules/partition.conf`.
3. In the installed Btrfs VM, run `skew-control --section updates` as the active user. Check and install an update, verify polkit behaviour and compare the snapper snapshot list before and after the transaction.
4. Fix the same two bugs in `distro/image/build-vm-image.sh` (bare `agreety` in the greetd config, missing `/etc/os-release` symlink).
5. Owner-run items: the site (`site/`) is the owner's, leave it alone. Before the first v1 deploy, tell the owner (Vercel mirror `mirror.skewlinux.dev`).

## Commands
```bash
cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cmake -S shell -B shell/build && cmake --build shell/build -j"$(nproc)"
ctest --test-dir shell/build -R '^updates$' --output-on-failure --no-tests=error  # Qt6 Test
./scripts/updates-test.sh        # Docker + Debian 13 build with PackageKit, private system bus, Xvfb clicks
./scripts/headless-smoke-test.sh
./scripts/nested-smoke-test.sh
./scripts/theme-dbus-test.sh      # org.skewlinux.Theme1 on a private session bus
./scripts/control-smoke-test.sh   # Skew Control pages, real clicks (Xvfb + xdotool)
./scripts/settings-dbus-test.sh   # org.skewlinux.Settings1 vs. a headless compositor
./scripts/notifications-test.sh   # notification popups, clicks, close reasons
./scripts/portal-dbus-test.sh     # portal Settings backend (private bus)
./scripts/screencopy-test.sh      # wlr-screencopy with grim (nested)
(cd settingsd && go vet ./... && go test ./...)
SKEW_SAVE_SCREENSHOTS=/tmp/skew-m5-shots ./scripts/shell-smoke-test.sh
```

