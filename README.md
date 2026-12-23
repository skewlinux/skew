<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="branding/svg/skew-lockup.svg">
  <img src="branding/svg/skew-wordmark.svg" width="260" alt="Skew Linux">
</picture>

# Your desktop, reshaped in a keystroke.

**Skew Linux** is a developer-focused, Debian 13 based Linux distribution with its own
Wayland desktop, **Skew Desktop**. Change how your workspace is laid out without
logging out and without restarting a single app.

![Debian 13](https://img.shields.io/badge/Debian-13-A81D33?logo=debian&logoColor=white)
![Wayland](https://img.shields.io/badge/Wayland-native-FFB547)
![Rust](https://img.shields.io/badge/Rust-stable-DEA584?logo=rust&logoColor=white)
![Status](https://img.shields.io/badge/status-early%20development-FFB547)

[Quick start](#quick-start) · [Status](#status) · [Roadmap](docs/ROADMAP.md) · [Contributing](#contributing)

</div>

![Floating and tiling layouts](docs/images/m1-floating-vs-tiling.png)

---

## Why Skew

Most Linux desktops ask you to pick a lane: a floating desktop for browsing, a tiling
manager for coding, a gaming session that is a different machine entirely. Skew takes
the view that your machine should follow the work.

- **Shape without restarts.** Each workspace flips between floating and tiling while
  your apps keep running. Verified by an automated smoke test today.
- **Offline first.** Nothing needs a network to work. No accounts, no sign-in, no
  telemetry. This is a design rule, not a setting.
- **Modular.** Every part is a separate component with a clear boundary: the
  compositor, the design tokens, the session, the boot splash. Replace what you don't
  like.
- **Configured by files.** Plain TOML is the source of truth. Edit it, and the desktop
  reloads live. A GUI (Skew Control) and a `skew` CLI are planned on top of the same files.
- **Built on Debian.** Stable base, familiar packages, and the Debian archive for
  everything Skew doesn't ship itself.

## What's inside

| Component | What it is | Status |
|---|---|---|
| **Skew Desktop** (`skew-compositor`) | Rust compositor on [Smithay](https://github.com/Smithay/smithay). Per-workspace floating and tiling, 9 workspaces, Xwayland, layer-shell | Working |
| **Skew Forma** (`forma` crate) | Design system: colours generated from one seed, WCAG contrast enforced, spring motion | Working (colour and tokens); in progress (compositor effects) |
| **Skew Play** | The SteamOS gaming-mode stack (Steam `-gamepadui` inside gamescope), not a custom UI | Planned |
| **Skew Studio** | Project environments: toolchains, Podman services, `skew init/open/export` | Planned |
| **Skew Bridge** | Guided WinBoat setup for Windows apps, with launcher integration | Planned |
| **Skew Code** | Provider-independent AI coding agent with per-project memory, as a separate repo | Planned for v2.0 |

Desktop modes are the heart of Skew Desktop. **Tiling** and **floating** layouts work today,
per workspace. **Classic** and **Modern** are part of the planned shell (M5).

## Status

What is true today, checked against the [roadmap](docs/ROADMAP.md) and the code.

| Area | Status | Notes |
|---|---|---|
| Nested compositor, floating ↔ tiling switch | Working | Clients survive layout and workspace switches (automated smoke test) |
| Workspaces | Working | 9 workspaces, one shown per output |
| Keyboard shortcut presets | Working | Skew (default), Omarchy, Hyprland, Windows, macOS |
| Live config and theme reload | Working | TOML config, custom bindings, background follows the theme |
| Theme-coloured borders on tiled windows | Working | Drawn from the active theme |
| Xwayland, layer-shell, cursor themes | Working | X11 apps via Xwayland; layer-shell surfaces; xcursor themes |
| DRM/KMS session with greetd and VT switching | Working in a VM | Tested on virtio-gpu in a Debian 13 VM. Real GPUs and multi-monitor not yet tested |
| Plymouth boot splash | Working | `skew-plymouth-theme` package ([D-014](docs/DECISIONS.md)) |
| Rounded corners, shadows, animations | In progress | Forma spring engine and compositor effects (M4) |
| Shell: panel, launcher, dock, system menu | Planned | QML shell, Super+Esc menu, Super+Space search (M5) |
| Classic and Modern modes | Planned | Runtime mode switch lands with the shell (M5) |
| Skew Control settings app | Planned | Appearance and Keyboard pages (M6) |
| Bootable ISO and installer | Planned | live-build ISO, Calamares installer, Btrfs snapshots (M7) |
| Skew's own APT repository and updates | Planned | Signed mirror, `apt upgrade` for every Skew component (M7) |
| Skew Play (gaming mode) | Planned | Boot to gaming mode and back (M9) |
| First public release | Planned | v1.0. There are no releases yet |

## Keybindings

The default **Skew** preset is [Omarchy](https://github.com/basecamp/omarchy)-compatible,
with a few extras. Here is a taste; the full list is in [docs/KEYBINDINGS.md](docs/KEYBINDINGS.md).

| Keys | Action |
|---|---|
| `Super` + `Return` | Terminal |
| `Super` + `Space` | Launcher |
| `Super` + `W` | Close window |
| `Super` + `L` | Toggle floating ↔ tiling for this workspace |
| `Super` + `Arrows` | Move focus |
| `Super` + `Shift` + `Arrows` | Swap windows |
| `Super` + `1`…`9` | Go to workspace |
| `Super` + `Shift` + `1`…`9` | Send window to workspace |
| `Super` + `Left-drag` | Move a floating window (drop a tile on another to swap in tiling) |

Gaming mode has no direct shortcut by design. It will be reached from the system menu or search.

## Quick start

Skew Desktop runs today as a **nested** compositor inside another desktop. You need
Debian 13 or Ubuntu 24.04 and [rustup](https://rustup.rs) (Rust stable 1.80 or newer).

```bash
# Build dependencies
sudo apt install build-essential pkg-config libwayland-dev libxkbcommon-dev \
  libxkbcommon-x11-0 libudev-dev libinput-dev libgbm-dev libseat-dev libegl-dev \
  libgles2-mesa-dev libgl1-mesa-dri

# A terminal to start inside the compositor
sudo apt install foot

# Get the code and run it nested
git clone https://github.com/skewlinux/skew && cd skew
cargo run -- --modifier alt -c foot
```

Use `--modifier alt` when your host desktop grabs the Super key. Inside the nested
session, control the compositor with:

```bash
target/debug/skew-compositor msg state
target/debug/skew-compositor msg layout tiling
```

Checks used during development:

```bash
cargo fmt --all --check && cargo clippy --workspace -- -D warnings
cargo test --workspace
./scripts/nested-smoke-test.sh     # runtime test: Xvfb, foot, weston-terminal (+ xdotool)
./scripts/headless-smoke-test.sh   # no X/GPU: headless backend, two outputs
```

The full guide, including the headless backend and the Debian 13 test VM, is in
[docs/BUILDING.md](docs/BUILDING.md).

## How it's built

| Piece | Where | Notes |
|---|---|---|
| Compositor | `compositor/` | Rust, Smithay. Floating and tiling policies behind one compositor |
| Design tokens | `forma/` | Single source of truth for colour, shape, spacing, motion |
| Boot splash | `distro/plymouth/` | Pre-rendered frames, amber by design |
| Test VM and image | `distro/image/` | Debian 13 with greetd |
| Branding | `branding/` | Canonical SVGs. Never redrawn, only recoloured by theme |

The exact layout is documented in [docs/PROJECT_STRUCTURE.md](docs/PROJECT_STRUCTURE.md).
Architecture lives in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md), and the reasoning behind
each choice in [docs/DECISIONS.md](docs/DECISIONS.md). Skew Forma is specified in
[docs/DESIGN.md](docs/DESIGN.md).

## Roadmap

Milestones are small and each one ends in something you can test. The desktop
architecture comes before the visuals, packaging and optional apps.

| Milestone | Scope | Status |
|---|---|---|
| M0 | Repository, docs, agent instructions | Done |
| M1 | Nested compositor, floating ↔ tiling | Done |
| M2 | Config, Xwayland, layer-shell, input, scaling | Done |
| M3 | Real session: DRM/KMS, libinput, greetd | Done (VM-tested) |
| M4 | Forma in the compositor | In progress |
| M5 | Shell v0 and desktop modes | Planned |
| M6 | Services and Skew Control | Planned |
| M7 | Distribution: ISO, installer, APT, updates | Planned |
| M8 | Skew Studio and the `skew` CLI | Planned |
| M9 | Skew Play | Planned |
| M10 | Skew Bridge | Planned |

The full table, with exit criteria and risks, is in [docs/ROADMAP.md](docs/ROADMAP.md).

## Contributing

Before you start, read
[AGENTS.md](AGENTS.md): it covers the rules every change follows, the build and test
commands, and how work is handed over. The current state of work is in
[.github/handoff.md](.github/handoff.md), and what has shipped is in
[CHANGELOG.md](CHANGELOG.md).

The short version:

- Keep existing working functionality intact and add regression tests for fixed bugs.
- Use the Forma tokens for every colour, radius and motion value. Never hardcode them.
- Mark unfinished work as unfinished. Say what is verified, what compiles but is untested,
  and what is only planned.

---

<div align="center">

**Skew Linux** · formerly Veyra OS · built on Debian 13

</div>
