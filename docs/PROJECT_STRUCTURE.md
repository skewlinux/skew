# Project structure

```
Cargo.toml                 Rust workspace
compositor/                veyra-compositor (Rust, Smithay)
  src/main.rs              CLI, `msg` client, startup
  src/config.rs            CLI flags (TOML in M2)
  src/state.rs             Compositor state, applies layouts to the Space, actions
  src/workspace.rs         Generic workspace model (unit-tested)
  src/layout/              Pure layout policies: floating.rs, tiling.rs
  src/handlers.rs          Wayland protocol handlers
  src/input.rs             Input routing
  src/keymap.rs            Shortcut presets (Veyra/Omarchy/Hyprland/Windows/macOS), combo parsing
  src/grabs.rs             Interactive move grab
  src/ipc.rs               Debug IPC socket (JSON)
  src/winit.rs             Nested backend + rendering
scripts/nested-smoke-test.sh  Headless runtime test
docs/                      Architecture, decisions, roadmap, design, building
.github/handoff.md         Current state for the next session
AGENTS.md                  Permanent agent instructions
```

Planned top-level directories (create only when work starts): `forma/` (design
tokens + colour crate), `shell/` (QML), `services/` (Go), `cli/` (Go `veyra`),
`distro/` (live-build, packaging).
