# Handoff

_Last updated: 2026-12-23_

Project name: **Skew Linux** (renamed from Veyra OS, D-013). Use Skew terminology
everywhere: Skew Desktop, Skew Shell, Skew Forma, Skew Control, Skew Studio,
Skew Bridge, Skew Play, `skew` CLI, D-Bus `org.skewlinux.*`. The repo now lives at
github.com/skewlinux/skew (branch `main`); mateimmo14/VeyraOS is the old home.

## Current milestone
M4 Forma in the compositor: **in progress** (docs/ROADMAP.md).

## Implemented (verified)
- `skew-compositor` (Rust, Smithay 0.7.1, winit nested backend): xdg-shell, popups,
  shm, data device, primary selection, seat, click-to-focus.
- Per-workspace floating/tiling with floating exceptions, 9 workspaces; clients
  survive every switch.
- Shortcut presets (Skew = Omarchy + extras, Omarchy, Hyprland, Windows, macOS) and
  custom bindings. Super+Return terminal, Super+Shift+Return `browser` (default
  chromium), Super+Space `launcher` (default fuzzel until Skew Shell search, M5).
- TOML config `~/.config/skew/compositor.toml`, validation, live reload (1 s mtime poll);
  legacy `~/.config/veyra/`, `preset = "veyra"` and `VEYRA_SOCKET` still accepted.
- Xwayland + X11 WM (`window.rs` WindowExt, `focus.rs`), clipboard bridging.
- Mouse: focus follows mouse in tiling; click raises + focuses in floating (click is
  delivered too); Super+left-drag on a tile swaps it with the tile it's dropped on.
- Interactive move/resize of floating windows (`interactive.rs`): client requests
  (xdg + X11) and Super+left/right-drag; resize keeps the opposite edges anchored
  to whatever size the client commits; geometry is remembered.
- wlr-layer-shell (exclusive zones shrink the tiling area) and xdg-decoration policy
  (tiled → server-side, floating → client-side).
- Branding: canonical SVGs in `branding/svg/`, icons 16–512 px, os-release/issue overlay.
- Boot splash `distro/plymouth/` → `skew-plymouth-theme` .deb, with a custom unlock
  prompt (short "Unlock <disk>" label, rounded field, amber dots that pop in, fade-in,
  Caps Lock hint; images from `source/make-prompt-assets.py`); test VM builder `distro/image/`.

## Verification (2026-12-23, Ubuntu 24.04 container, Mesa llvmpipe, QEMU TCG)
- fmt, clippy `-D warnings`: clean. `cargo test`: 41 passed.
- `scripts/nested-smoke-test.sh`: PASS (layouts, PIDs, workspaces, real keys incl.
  Super+Space/Super+Shift+Return/Super+W, Xwayland xterm, pointer drags: Super+drag
  move/resize incl. top-left anchoring and X11, foot title-bar move and border resize,
  floating click-raise, tiling focus-follows-mouse and tile swap, waybar exclusive zone,
  config reload).
- SVGs: xmllint-valid, copied byte-identical from the kit; 1x splash frames byte-identical.
- Plymouth, X11 renderer (`distro/plymouth/test-x11.sh`, Ubuntu plymouth 24.004.60):
  intro → loop, centred at 1920×1080 and 3840×2160 (2x set), messages, password and
  question prompts return typed answers; runs without label plugin (no text, no crash).
- Debian 13 VM (`build-vm-image.sh` + `run-vm.sh`, virtio-vga 1280×800): theme in
  initramfs (frames, script/label/details plugins, fonts, drm renderer); real boot
  shows intro + loop; systemd ask-password (cryptsetup path) prompt in the splash,
  answer accepted; ESC → verbose log with prompt, ESC back → splash without replaying
  the intro; custom unlock field verified with typing, backspace and Caps Lock;
  Plymouth hands over to getty ("Skew Linux skew-vm tty1").
- Not verified: shutdown/reboot splash, `hide-message` (the Ubuntu plymouthd used in
  the X11 test never dispatches it to scripts), real LUKS, real HiDPI hardware
  (device scale 2), multi-monitor, display-manager handover (no DM in the image), UEFI/GRUB boot.

## Known issues / gaps
- Cursor rendering (`cursor.rs`): client cursor surfaces (hotspot) and xcursor theme
  (`XCURSOR_THEME`/`XCURSOR_SIZE`, loaded at size×scale) with built-in fallback arrow; host
  cursor hidden. Verified by screenshots at scale 1 and 1.5. Fallback arrow and animated
  cursors only unit-tested. wp-cursor-shape-v1 done (foot's set_shape(text) verified).
- Output scale (`general.scale`, fractional, live reload) + wp-fractional-scale/viewporter
  (`scale.rs`): verified via IPC + WAYLAND_DEBUG in the nested window; no real HiDPI hardware.
  `preferred_buffer_scale` inert (Smithay 0.7.1 advertises wl_compositor v5).
- Headless backend (`headless.rs`, `--backend headless --output WxH`...): no renderer/input,
  outputs side by side, 60 Hz frame timer; windows still use the first output (per-output
  workspaces = M3). IPC `outputs` + `layers`. `scripts/headless-smoke-test.sh` passes (no X).
- Compositor background colour is a constant; theme engine (D-015) is spec only.
- Clipboard bridge untested (xwm only grants the focused X11 client).
- IPC reads can block the loop up to 500 ms per misbehaving client (debug socket).
- foot crashes if focused before its first configure; focus waits (state.rs `update_focus`).

## Next actions
1. M3 done: `drm.rs` (`--backend drm`: libseat, primary GPU, all connected monitors,
   libinput, VT switch, udev hotplug), per-output workspaces, `distro/session/`
   (`skew-session` + wayland-sessions entry; backend auto-detects winit/drm).
   VERIFIED in the Debian 13 VM: root+seatd service, and greetd autologin as user
   `skew` through logind (foot shown as skew@skew-vm). Untested: real GPUs/NVIDIA,
   real multi-monitor, hotplug, HiDPI.
2. M4: `forma` crate done (scheme.rs/theme.rs/shape.rs/motion.rs/color.rs, 17 tests);
   compositor `theme.rs` loads/polls theme.forma.toml, background follows it (verified:
   headless IPC stage + Xvfb pixel check #0E0E10 → light surface). IPC `theme` field.
   Borders done (`border.rs`, inset into the tile by `layout.border_width`, default 2).
   Rounded corners + shadow done: `shaders.rs` (pixel shader: SDF rounded border ring +
   elevation-1 shadow; texture shader: clips window content to the nested radius, with
   opaque regions minus corners and no direct scanout). `render.rs` builds the element
   list by hand (mirrors space_render_elements) so popups stay unclipped.
   Verified: unit tests, smoke tests, Xvfb screenshots (dark + light theme, roundness 1.5).
   Unverified: real GPU/DRM scanout path, fractional scale rendering, rotated buffers
   (left unclipped by design).
   Layout motion done: `anim.rs` (Animator: per-window x/y springs, SNAPPY through the
   motion level; tiled windows only; dropped if something else moves the window;
   `tick_animations` runs per frame in render.rs and headless.rs, restores stacking).
   Verified: IPC trajectory under Xvfb after a live gap change (x 10→62 in ~200 ms;
   motion=off snaps), smoke tests pass.
   Open fade done (Animator::appear from add_window; held at 0 until the first buffer;
   frame colours fade too). Verified: xwd frame sequence under Xvfb shows a gradual fade.
   Close fade done: render.rs snapshots each window's surface textures every frame
   (`SurfaceShot`, pruned after 250 ms so hidden windows' buffers are released);
   remove_window → Animator::close fades the snapshot (`FadingSurface`, keeps the
   rounded clip). Verified: xwd sequence under Xvfb after `msg close`.
   Next: workspace-switch slide (old and new workspace both drawn, offset by a spring),
   then M4 wrap-up (ROADMAP row, Forma component gallery note) and M5 shell.
Release plan (ROADMAP v1.0): first public release is v1.0; pushing to `deploy` builds
amd64 + arm64 ISOs. Tell the owner BEFORE the first v1 deploy (Vercel mirror). Updates
are plain APT: debs live in public skewlinux/packages releases (tag `<package>-<version>`,
never overwritten); skew releases carry only ISOs. skew-mirror (Vercel, being built) serves
signed indexes and 302s `/pool/<tag>/<file>` there.
Package workflow `.github/workflows/packages.yml` (tag-triggered, BUILDING.md "Releasing a
package"): only `skew-plymouth-theme` listed. Parser, deb check, actionlint pass; never run on
GitHub. Needs secrets PACKAGES_TOKEN + MIRROR_TOKEN and a first commit in skewlinux/packages.
TODO: skew-compositor / skew-session packaging.
v2.0: Skew Code (separate `skew-code` repo, docs/plans/skew-code.md, D-016), deferred.
Queued owner requests: Super+Esc system menu incl. "Switch to Gaming Mode" (M5);
theme engine with three personalisation modes (D-015, M4/M6); installer browser
choice Chromium/Chrome (M7).

## Commands
```bash
cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
./scripts/nested-smoke-test.sh
distro/plymouth/build-deb.sh
sudo distro/plymouth/test-x11.sh 1920x1080 /tmp/ply
sudo distro/image/build-vm-image.sh && SKEW_VM_DISPLAY=none distro/image/run-vm.sh target/vm skew.test-prompt
```
