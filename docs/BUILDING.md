# Building and testing

Development happens on any Linux host; the compositor runs nested in your
current session (X11 or Wayland), so no VM is needed for M1.

## Dependencies (Debian 13 / Ubuntu 24.04)

```bash
sudo apt install build-essential pkg-config libwayland-dev libxkbcommon-dev \
  libxkbcommon-x11-0 libudev-dev libinput-dev libgbm-dev libseat-dev libegl-dev \
  libgles2-mesa-dev libgl1-mesa-dri
```

Rust stable ≥ 1.80 via rustup. For the runtime test and trying it out:

```bash
sudo apt install xvfb foot weston xdotool imagemagick
```

## Build, lint, unit test

```bash
cargo build
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Run nested

```bash
cargo run -- --modifier alt -c foot
```

Shortcuts default to the Veyra preset (Omarchy-compatible): Super+Return terminal,
Super+W close, Super+L toggle floating/tiling, Super+Arrows focus, Super+1..9
workspaces. Other presets and the full lists: [KEYBINDINGS.md](KEYBINDINGS.md).
Use `--modifier alt` when the host desktop grabs the Super key.

Control it from a client spawned inside (they inherit `VEYRA_SOCKET`), or export it:

```bash
target/debug/veyra-compositor msg state
target/debug/veyra-compositor msg layout tiling
```

## Runtime smoke test (headless)

```bash
./scripts/nested-smoke-test.sh
```

Starts Xvfb, runs the compositor with two `foot` and one `weston-terminal`, and
checks the arrangement, geometry restore and that client PIDs survive layout and
workspace switches, then injects real key presses with xdotool (skipped if
missing) to test the default bindings end to end. Uses Mesa's software renderer, so it runs in CI containers.
