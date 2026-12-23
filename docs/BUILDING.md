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
sudo apt install xvfb foot weston xdotool imagemagick xwayland xterm waybar dbus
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

Shortcuts default to the Skew preset (Omarchy-compatible): Super+Return terminal,
Super+W close, Super+L toggle floating/tiling, Super+Arrows focus, Super+1..9
workspaces. Other presets and the full lists: [KEYBINDINGS.md](KEYBINDINGS.md).
Use `--modifier alt` when the host desktop grabs the Super key.

Control it from a client spawned inside (they inherit `SKEW_SOCKET`), or export it:

```bash
target/debug/skew-compositor msg state
target/debug/skew-compositor msg layout tiling
```

## Runtime smoke test (headless)

```bash
./scripts/nested-smoke-test.sh
```

Starts Xvfb, runs the compositor with two `foot` and one `weston-terminal`, and
checks the arrangement, geometry restore and that client PIDs survive layout and
workspace switches, then injects real key presses with xdotool (skipped if
missing) to test the default bindings end to end, an Xwayland client (xterm), a
layer-shell panel (waybar) and live config reload. Uses Mesa's software renderer,
so it runs in CI containers.

## Boot splash (Plymouth) and test VM

The theme is in `distro/plymouth/skew/` and ships as the `skew-plymouth-theme`
package (installs to `/usr/share/plymouth/themes/skew/`, selects itself on first
install, rebuilds the initramfs through the initramfs-tools trigger).

```bash
distro/plymouth/build-deb.sh                         # -> target/distro/skew-plymouth-theme_*.deb
sudo distro/plymouth/test-x11.sh 1920x1080 /tmp/out  # real plymouthd, X11 renderer, in Xvfb; needs plymouth-x11 plymouth-label
sudo distro/image/build-vm-image.sh                  # Debian 13 test system -> target/vm (debootstrap, debian-archive-keyring)
distro/image/run-vm.sh                               # boot it in QEMU (add skew.test-prompt for a password prompt)
```

Real session (DRM backend) in the VM: build the compositor, pass it to the image
builder, and boot with `skew.session`. It runs on tty1 through seatd
(`skew-session.service`, log in `/var/log/skew-session.log`):

```bash
cargo build --release
sudo SKEW_VM_COMPOSITOR=$PWD/target/release/skew-compositor distro/image/build-vm-image.sh
distro/image/run-vm.sh target/vm skew.session
```

Add `SKEW_VM_GREETD=1` to test the real login path instead: greetd autologs in
the test user `skew` (password `skew`, test image only) on VT7 and runs
`skew-session`, which starts the compositor through logind without root. Boot
without `skew.session`; the session log is
`/home/skew/.local/state/skew/session.log` in the image.

Build dependencies for the DRM backend: `libseat-dev libinput-dev libudev-dev
libgbm-dev libdrm-dev libegl-dev`.

None of these touch the build host's boot configuration: package scripts run in
the target chroot, and the X11 test stages the theme in `/run/plymouth/themes`.
`distro/plymouth/source/` regenerates the 2x frames from the canonical SVGs.
