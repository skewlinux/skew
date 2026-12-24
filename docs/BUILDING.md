# Building and testing

Development happens on any Linux host; the compositor runs nested in your
current session (X11 or Wayland), so no VM is needed for M1.

## Dependencies (Debian 13 / Ubuntu 24.04)

```bash
sudo apt install build-essential pkg-config libwayland-dev libxkbcommon-dev \
  libxkbcommon-x11-0 libudev-dev libinput-dev libgbm-dev libseat-dev libegl-dev \
  libgles2-mesa-dev libgl1-mesa-dri
```

Rust 1.97 via rustup (pinned in `rust-toolchain.toml`; Debian 13's rustc 1.85 is too old for the locked crates). For the runtime test and trying it out:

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
Super+W close, Super+L toggle floating/tiling, Super+Arrows focus, Super+1..0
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

## Skew Shell (Qt6/QML)

Build dependencies (Debian 13 / Ubuntu 24.04):

```bash
sudo apt install cmake g++ pkg-config wayland-protocols libwayland-dev \
  qt6-base-dev qt6-base-private-dev qt6-declarative-dev qt6-svg-dev \
  qt6-wayland-dev qt6-wayland-private-dev qml6-module-qtquick-controls
```

On Debian 13 (`trixie`), install `liblayershellqtinterface-dev` (upstream
LayerShellQt; the runtime plugin is the `layer-shell-qt` package). When
`LayerShellQt >= 6.0` is absent (e.g. Ubuntu 24.04 / Qt 6.4.2), CMake
automatically builds the bundled `Qt6::WaylandClientPrivate` fallback plugin
(`shell/build/wayland-shell-integration/libskew-layer-shell.so`).

Configure, build, and run the shell smoke test:

```bash
cmake -S shell -B shell/build
cmake --build shell/build -j"$(nproc)"
./scripts/shell-smoke-test.sh
```

Set `SKEW_SAVE_SCREENSHOTS=/tmp/skew-m5-shots` to keep the Xvfb PNG captures
from all 10 checks (Classic, `Super+Esc` system menu, Gaming Mode feedback,
Modern, Tiling, `Super+Space` search, live theme reload, and Gallery dark /
light-compact).

## Releasing a package

`.github/workflows/packages.yml` releases one Debian package per tag. The .deb
goes to a release of the public repository
[skewlinux/packages](https://github.com/skewlinux/packages) with the same tag,
never to this repository's releases (ISOs and checksums only). Packages are
versioned independently of Skew, so a hotfix needs no new ISO.

1. Commit the change.
2. Bump the package's version and commit it (Plymouth theme:
   `distro/plymouth/VERSION`).
3. `git tag <package>-<version>`, e.g. `git tag skew-plymouth-theme-1.0.0`.
4. `git push origin <tag>`.

**Never reuse a version.** A published .deb is never replaced (clients would hit
hash mismatches); to fix a release, publish a higher version. The workflow refuses
a tag that already exists in skewlinux/packages.

Tags: no epochs (`:`) and no `-` inside the version (no Debian revisions). Git
forbids `~` in tags, so write it as `_`: tag `skew-code-2.0.0_rc1` releases
version `2.0.0~rc1` (the form to use in the package's version file).

Packages are listed in `.github/packages.tsv` (name, `all` or `any`, build script
run as `<script> <outdir>`). `any` packages are built natively for amd64 and
arm64 (arm64 runners are free only once the repository is public). Packages in the manifest:

| Package | Arch | Contents |
| --- | --- | --- |
| `skew-compositor` | any | `skew-compositor` (Wayland compositor) |
| `skew-shell` | any | `skew-shell`, `skew-control`, Skew Control's desktop entry, bundled layer-shell plugin if LayerShellQt is absent |
| `skew-themed` | any | `skew-themed`, `org.skewlinux.Theme1` and portal activation, `skew.portal`, `skew-portals.conf` |
| `skew-apt-config` | all | Skew archive key, signed trixie source and Debian backports policy |
| `skew-settingsd` | any | `skew-settingsd` (static Go binary), `org.skewlinux.Settings1` activation |
| `skew-session` | all | `skew-session`, `skew.desktop`, `/etc/xdg/skew/foot/foot.ini` (foot defaults for Skew sessions); depends on the four components above and the portal and terminal packages |
| `skew-plymouth-theme` | all | Boot splash |
| `skew-wallpapers` | all | Official wallpapers |

Compiled packages must be built on Debian 13 (trixie), not on the runner's
Ubuntu libraries. Their `build-deb.sh` refuses to run anywhere else. Two ways to
build them:

```bash
sudo distro/packages/build-in-trixie.sh          # every package, in a trixie chroot
distro/packages/skew-shell/build-deb.sh          # one package, on a trixie host
```

`build-in-trixie.sh` creates `target/trixie-chroot` with debootstrap on first
use, installs the build dependencies, and writes the .debs to
`target/trixie-debs`. Crates and Go modules are fetched inside the chroot, so
it needs network access. For a structure-only build on another host, set
`SKEW_PKG_ALLOW_HOST=1`: the .deb then links against the host's libraries, is
labelled with a warning, and must never be published.
`scripts/packages-test.sh` runs that structure test for every package in the
manifest and checks fields, file lists, modes and dependencies.

`skew-code` (separate repository) uses the same workflow: copy
`.github/workflows/packages.yml`, `scripts/parse-package-tag.sh` and
`scripts/check-package-deb.sh` there, write its own `.github/packages.tsv`, add
the secrets, and push tags such as `skew-code-1.5.2` in that repository.

Setup, once:

- skewlinux/packages needs at least one commit (GitHub cannot create releases in
  an empty repository).
- Secret `PACKAGES_TOKEN`: fine-grained token, **Contents: write** on
  skewlinux/packages only.
- Secret `MIRROR_TOKEN`: fine-grained token, **Contents: write** on
  skewlinux/skew-mirror only, which `repository_dispatch` requires. Without it
  `PACKAGES_TOKEN` is used and must also cover skew-mirror.

If publishing fails part-way, delete any draft release left in skewlinux/packages
before re-running. If only the mirror ping fails, use "Re-run failed jobs". A
manual run (Actions, "Release package") takes an existing tag as input. Parser
tests: `scripts/test-parse-package-tag.sh`.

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

## Live ISO

A native live ISO (amd64 BIOS/UEFI tested previously, arm64 UEFI experimental) that boots into the Skew desktop as the live user
`skew` (greetd on VT7). Built with live-build inside the Debian 13 build chroot,
so the host can be Ubuntu. Needs root, debootstrap, and network access to a
Debian mirror over HTTP (default `http://deb.debian.org/debian`). The builder selects
the exact version next to each script in `.github/packages.tsv`. Use a native
runner for each architecture. For a candidate, start with an empty output
directory and run `distro/iso/fetch-packages.sh` as a regular user to download
published packages through an isolated APT configuration. For source changes,
build the packages locally as shown below.

```bash
sudo distro/packages/build-in-trixie.sh     # the Skew .debs (once, or after changes)
sudo distro/iso/build-iso.sh                # -> target/iso/skew-linux-<version>-<arch>.iso + SHA256SUMS
distro/iso/test-iso.sh                      # headless QEMU boot check; screenshots in target/iso/test
```

The live-build work directory is `target/trixie-chroot/var/cache/skew/live`
(several GB; `lb clean --purge` runs before every build). Options live in
`distro/iso/auto/config`; packages in `distro/iso/config/package-lists/`. The
ISO is built with `SKEW_MIRROR` as the mirror for all stages; an https mirror is
not supported yet (the build chroot trusts only the system CA store).
`test-iso.sh` boots with TCG (no KVM) and presses Enter once at the boot menu.

### Candidate verification

Run `scripts/iso-config-test.sh` and `scripts/iso-packages-test.sh` without root.
The manual **Build and test Skew ISO candidates** workflow uses the public
Skew mirror. It produces separate ISO, SHA256SUMS and package manifest artifacts
for each native runner. Artifact creation precedes installation testing.
Inspect the test results before using an image. The workflow never publishes a release.

The amd64 jobs check BIOS/ext4 and UEFI/Btrfs installations, the installed
archive key and source, rollback, GRUB snapshot boot and Studio. The arm64
job only builds the image. Boot and install it on UEFI arm64 hardware before release.

## Updating an existing VM

An installation with skew-apt-config 0.1.0 knows about Debian backports only.
If the VM has a manually added Skew source, check its Signed-By path before
enabling the packaged source. APT rejects two different keyring paths for
the same URI and suite.

For the stock image, download [skew-apt-config 0.1.1](https://github.com/skewlinux/packages/releases/download/skew-apt-config-0.1.1/skew-apt-config_0.1.1_all.deb)
inside the guest. In the download directory run

```sh
sudo apt install ./skew-apt-config_0.1.1_all.deb
sudo apt-get update --error-on=any
apt-cache policy skew-apt-config skew-settingsd skew-shell skew-themed
```

Check for a mirror.skewlinux.dev trixie/main entry. Only higher candidate
versions appear in Skew Control. Choose Check for updates, then Install
updates and sign out and back in to load the new desktop processes.
The archive key fingerprint is `5C2D 8B4C 73A1 837A 16CC E6DD C017 CDBC E64D 5E96`.
