# Changelog

## Unreleased

### Image and update preparation
- Candidate images select exact package versions, include the signed Skew update source and report version 0.7.1. The experimental arm64 configuration uses UEFI and omits the Chrome and Steam installer choices.
- Skew Control warns when the packaged source or archive key is missing. Existing VMs can [install the new configuration](docs/BUILDING.md#updating-an-existing-vm) without reinstalling.
- The launcher lists Windows app names from WinBoat history. Choosing a result opens WinBoat for app selection.
- Skew's theme service exports ten adaptive SVG icons and preserves existing GTK settings.

### Added (M9)
- Skew Play (`skew-play`, D-029): gaming mode is Steam's gaming UI inside gamescope, through ChimeraOS's gamescope-session files. Gaming Mode in the system menu switches to it and Steam's "Switch to Desktop" comes back, in the same login. Each login starts in the last mode used, and a gaming mode that fails at start-up falls back to the desktop. Tested with stand-ins for Steam and gamescope (`scripts/session-switch-test.sh`); not yet with real Steam on a GPU.
- `skew-apt-config` (pulled in by skew-session): enables Debian 13 backports, as D-001 always intended, and takes gamescope from there; other backports packages are only installed when asked for.

### Added (M8)
- Skew Studio (`skew-studio`, in skew-shell), the graphical front end of the `skew` command (D-027): recent projects, open or create a project, review a project's services before trusting it, install missing toolchains, start and stop services, open a terminal, export and restore.
- `skew status --json` and `skew services status --json`, `skew trust --sha256` (trust only the file that was reviewed) and `skew toolchains install --yes`. Errors from `podman` no longer print environment values.
- Application icons in title bars (before the title) and in the panel, dock and top/tiling bars (D-026).
- A minimize button in Classic and Modern title bars; minimized windows are dimmed in the taskbar or dock and restored by clicking them. Clients' own minimize requests are honoured. `skew-shell-v1` is now version 2.
- Ten workspaces: Super+0 is workspace 10 and Super+Shift+0 moves a window there (Ctrl+0 in the macOS preset).
- Workspace bars show only the active workspace (highlighted) and the ones with windows; Super+1..0 still reach all ten.
- `skew` CLI v0 (`cli/`, crate `skew-cli`, D-024): `skew init` creates `.skew/project.toml` (toolchains detected from Cargo.toml, go.mod, package.json, pyproject.toml); `skew status`; `skew trust` / `untrust` for a per-user, hash-pinned trust store; `skew services list|up|down` runs the project's Podman services only in trusted, unchanged projects. Podman gets argv arrays, never a shell.

### Added (M7)
- Skew Control gained an Updates page (D-025) to check for and install system updates through PackageKit, compare versions, spot security updates and follow progress and restart requests.
- skew-shell polkit authentication agent (D-023): admin requests (pkexec, PackageKit, NetworkManager) get a Forma password dialog on an exclusive overlay; three tries, Escape cancels, one request at a time. Built when PolkitQt6-1 is installed (Debian 13: `libpolkit-qt6-1-dev`); skew-session depends on `polkitd`. Verified by `sudo scripts/polkit-agent-test.sh target/trixie-clean`.
- Debian 13 packages for every Skew component (`distro/packages/`), built in a clean trixie chroot; Rust pinned to 1.97.0.
- `skew-installer` package: Calamares installer for the live image with Skew branding and two Skew steps, the keyboard shortcut preset and the web browser (Chromium from Debian, Google Chrome from Google's repository only if picked, or none). Login goes through greetd; the live image's autologin is removed unless chosen.
- `skew-snapshots`: snapper on a Btrfs root with Skew's subvolume layout (snapshots before and after every APT change, a fresh-install restore point) and `skew-rollback <n>` / `undo` / `clean`, which work with Debian's unmodified GRUB.
- GRUB "Skew snapshots" submenu (D-028): boots one of the 10 newest snapshots with its own kernel, and a throwaway layer over it (Debian's overlayroot), so you can check it before rolling back; /home stays writable. The menu updates when snapshots change. In a booted snapshot the shell shows a notice, and `skew-rollback list` / `skew-rollback <n>` work there.
- Compositor: sandboxed clients (wp-security-context) no longer see screen capture, the shell protocol, layer shell or the security-context manager.

### Added (M6)
- `skew-themed` CLI: `wallpaper <image>` extracts a seed colour (Material colour science) and writes the theme; `colors <#hex>`, `show`, `reset`. Official wallpapers can ship a handcrafted `<image>.forma.toml`.
- Wallpapers: the shell draws the theme's wallpaper on the background layer and cross-fades on change (`skew-shell-v1` `theme_wallpaper` event).
- `skew-wallpapers` package: 48 official wallpapers, each with a matching theme; Amber Horizon (Bird) is the default and carries the Skew Amber palette.
- Forma title bars for floating windows, drawn by the compositor in the theme's colours (full in Classic, slim in Modern/Tiling): drag to move, double-click or maximize button, close button, resize from the frame edge. Replaces the white client-drawn bars of foot and Qt apps.
- `org.skewlinux.Theme1` session D-Bus service (`skew-themed serve`, D-Bus activated): theme properties, `SetWallpaper`/`SetColor`/`SetAppearance`/`SetVariant`/`SetRoundness`/`SetMotion`/`Reset`, `Wallpapers` listing, `PropertiesChanged` on every change (also for CLI edits). `skew-themed wallpapers` lists installed wallpapers. Tested by `scripts/theme-dbus-test.sh`.
- Skew Control (`skew-control`), the settings app: Appearance page with a picker for all installed wallpapers, dark/light, accent presets and custom hex, colour style, roundness and motion. Talks only to `org.skewlinux.Theme1` and draws with the desktop's resolved colours (new `Colors` property). Opened by the shell's search and system menu (`--section`). Tested by `scripts/control-smoke-test.sh`.
- Wallpapers: all 48 official wallpapers denoised (edge-preserving selective blur, two passes, plus a sub-level 16-bit dither against banding); grain in flat areas down ~60 %, the set shrinks from 84 MB to 11 MB. Same images, palettes unchanged.
- Screen capture: the compositor implements `wlr-screencopy` v3 (shm), so `grim` screenshots and xdg-desktop-portal-wlr screenshots/screen sharing work. Tested by `scripts/screencopy-test.sh` (nested); DRM path untested.
- Portal backend (D-020): skew-themed serves `org.freedesktop.impl.portal.Settings`, so GTK/libadwaita, Qt, browsers and Flatpak apps follow Skew's dark/light, accent colour and reduced motion live; `skew-portals.conf` routes the other portals to xdg-desktop-portal-gtk and -wlr (Screenshot/ScreenCast still need compositor screencopy). Tested by `scripts/portal-dbus-test.sh`.
- Notifications: `skew-shell` is the `org.freedesktop.Notifications` server (D-019). Forma popups at the top right with actions, critical urgency styling, expiry and the spec's close reasons; only the cards take clicks. Tested by `scripts/notifications-test.sh`.
- `skew-settingsd` (`org.skewlinux.Settings1`, Go): validated settings for desktop mode, default apps, scale, shortcut preset, keyboard layout/options/repeat and tiling gaps; edits change one line of `compositor.toml` and keep comments. Skew Control gained Desktop and Keyboard pages on it. Tested by `scripts/settings-dbus-test.sh`.
- Theme exports: foot colours (ANSI hues harmonised to the theme) and GTK 3/4 + libadwaita colours, rewritten by `skew-themed` on every change and at login.
- Sandboxed clients (`wp_security_context_manager_v1`, Flatpak): apps connected through a security context no longer see the shell, screencopy, layer-shell or security-context globals, so screen capture goes through the portal. Tested by `compositor/tests/security_context.rs`.

### Fixed
- Changing `general.mode` in `compositor.toml` now performs a full mode switch (layouts, decorations, shell profile); before, only an internal flag changed.
- The desktop wallpaper is decoded at the output's physical size, so it is no longer soft on scaled (HiDPI) outputs.
- Nested (winit) backend now sends frame callbacks to layer surfaces; the shell no longer freezes mid-animation or keeps a stale theme.
- Component gallery scrolls sideways when its window is narrower than its layout.

### Added
- `skew-shell` (Qt6/QML) and `skew-shell-v1` Wayland protocol (`protocols/skew-shell-v1.xml`, `compositor/src/skew_shell.rs`): out-of-process shell with live Forma token propagation (`FormaTokens`, `FormaSpring` interruptible solver, `SkewSvgProvider` using canonical `branding/svg/skew-bird.svg`), `LayerWindow` (using `LayerShellQt >= 6.0` or the bundled `Qt6::WaylandClientPrivate` `wlr-layer-shell` plugin fallback), and `scripts/shell-smoke-test.sh`.
- Runtime Desktop Modes (`Classic`, `Modern`, `Tiling`) with shell profiles (`ClassicPanel`, `ModernTopBar` + `ModernDock`, `TilingBar`), IPC commands (`mode`, `system-menu`, `toggle-search`), `Super+Escape` system menu (power actions via `org.freedesktop.login1` D-Bus / polkit, mode switch, "Switch to Gaming Mode"), and `Super+Space` search overlay over `.desktop` apps, settings, and actions.
- 13 shared Forma QML components (`shell/qml/components/Forma*.qml`) and the component gallery (`GalleryWindow.qml`); `forma/tests/shell_defaults_sync.rs` keeps Rust and C++ Forma defaults aligned.
- `skew-session` auto-starts `skew-shell`; `layer_shell.rs` `top_layer_hit`/`layer_is_exclusive` click-through fix; `Super+R` launcher binding in the Hyprland preset.
- `forma` crate: Skew Forma colour schemes (Material 3, WCAG contrast enforcement), `.forma.toml` themes, shape tokens and springs; the compositor background follows `~/.config/skew/theme.forma.toml` live.
- Workspace switches slide (new workspace in from the side of its number, old one out).
- Tiled windows glide to their new place on a Forma spring when the layout changes, new windows fade in and closed ones fade out (from a snapshot of their last frame); all follow the theme's `motion` setting (`off` snaps).
- Rounded corners and a soft shadow on tiled windows (GLES shaders; corner radius follows the theme's `roundness`, window content is clipped to it). Forma gained elevation tokens.
- Compositor-drawn borders around tiled windows in the theme's `primary` (focused) and `outline-variant` colours; width `layout.border_width` (default 2). Both backends now share one render element list (`render.rs`).
- `skew-session` launcher and wayland-sessions entry; greetd login path verified in the test VM (`SKEW_VM_GREETD=1`).
- DRM/KMS backend (`--backend drm`): real session with libseat, libinput, VT switching and monitor hotplug; VM test mode in the image builder.
- Headless backend (`--backend headless`, repeatable `--output WxH`) for CI and multi-output tests; IPC lists outputs and layer surfaces.
- `skew-compositor`: nested Smithay compositor with per-workspace floating and
  tiling layouts, floating exceptions, 9 workspaces, key bindings and a debug IPC socket.
- Keyboard shortcut presets: Skew (Omarchy-based default), Omarchy, Hyprland, Windows, macOS;
  directional focus/swap and workspace next/prev/back commands.
- Headless runtime smoke test (`scripts/nested-smoke-test.sh`).
- Architecture, decisions, roadmap, building, project structure and Skew Forma design docs.
- TOML config with live reload, Xwayland, wlr-layer-shell, xdg-decoration policy.
- Super+Space (launcher) and Super+Shift+Return (browser) with `launcher`/`browser` settings.
- Skew Linux branding: canonical SVGs, icon sizes, os-release/issue metadata.
- Boot splash: `skew-plymouth-theme` package, X11 test harness, Debian 13 test-VM builder.
- Pointer cursor rendering: client cursor surfaces, xcursor theme (`XCURSOR_THEME`, `XCURSOR_SIZE`) with a built-in fallback arrow; the host cursor is hidden in the nested window. wp-cursor-shape-v1 for named client cursors.
- `skew-compositor`: `general.scale` output scale (0.5..=4.0, fractional, live reload) with
  wp-fractional-scale-v1 and wp-viewporter.

### Changed
- Project renamed from Veyra OS to Skew Linux (`veyra-compositor` → `skew-compositor`,
  `VEYRA_SOCKET` → `SKEW_SOCKET`, `~/.config/veyra` → `~/.config/skew`; old names still read).
