# Handoff

_Last updated: 2026-12-23_

## Current milestone
M1 (nested compositor with floating ↔ tiling switching): **done, verified**.
Next: **M2 compositor foundations** (docs/ROADMAP.md).

## Implemented (verified)
- `veyra-compositor` (Rust, Smithay 0.7.1, winit backend): xdg-shell toplevels and
  popups, shm, data device, seat (keyboard + pointer), click-to-focus.
- Per-workspace layout policy: floating (cascade, remembered geometry) and tiling
  (master/stack, gaps, adjustable ratio), floating exceptions in tiling, 9 workspaces,
  move-to-workspace. Clients keep running across all switches.
- Client-initiated interactive move for floating windows (stores new geometry).
- Shortcut presets (`--keymap`): Veyra (= Omarchy + extras, default), Omarchy, Hyprland,
  Windows, macOS; directional focus/swap, workspace next/prev/back (docs/KEYBINDINGS.md).
  `--modifier alt` remaps Super for nested use.
- Debug IPC socket + `veyra-compositor msg` (state/layout/workspace/focus/…).

## Verification (2026-12-23, Ubuntu 24.04 container, Mesa llvmpipe)
- `cargo fmt --check`, `cargo clippy -D warnings`: clean.
- `cargo test --workspace`: 22 passed (layout, directional neighbour, workspace, config, keymap presets, IPC parsing).
- `scripts/nested-smoke-test.sh`: PASS: 2×foot + weston-terminal mapped; tiling
  with no overlap and clients resized to targets; floating positions restored;
  floating exception; per-workspace layouts; workspace back; directional focus; real
  key events via xdotool (Super+L, Super+Right, Super+2); same client PIDs throughout.
- Screenshot: docs/images/m1-floating-vs-tiling.png.
- Not tested: pointer move grab and click-to-focus (no pointer injection yet); no human
  has used it interactively yet.

## Known issues / gaps
- Interactive resize not implemented (`resize_request` ignored).
- No cursor rendering (client cursor images ignored); no server-side decorations.
- No Xwayland, layer-shell, fractional scaling or config file yet (M2).
- Single output (winit). Relative pointer motion ignored (winit gives absolute only).
- IPC reads block the loop for up to 500 ms per misbehaving client (debug-only socket).
- Floating stacking is reset on re-arrange to the order of the stack before it; focused window raised.
- foot 1.16 crashes if it gets keyboard focus before its first configure; focus waits for that configure (state.rs `update_focus`).

## Next actions (M2, in order)
1. TOML config (`~/.config/veyra/compositor.toml`) with validation and live reload,
   replacing `config.rs` flags (keep flags as overrides); `[keybindings] preset = "veyra"`
   plus `[keybindings.bind] "Super+X" = "command"` via `Keymap::from_table`.
2. Xwayland (Smithay `xwayland` feature) + X11 window management in both layouts.
3. wlr-layer-shell (exclusive zones shrink `work_area`), xdg-decoration.
4. Interactive resize (floating) and Mod+drag move/resize.
5. Headless backend for multi-output tests; extend smoke test.

## Commands
```bash
cargo build && cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
./scripts/nested-smoke-test.sh
cargo run -- --modifier alt -c foot
```

## Decisions made this session
Debian 13 base (D-001), SteamOS gaming mode (D-008), shortcut presets with Omarchy as Veyra default (D-012), Forma design system (docs/DESIGN.md,
D-011), logo in branding/assets (teal #40CDB2, violet #9172F8).
