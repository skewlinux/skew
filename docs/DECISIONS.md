# Architecture Decisions

Format: context → decision → consequences. Status: Accepted / Proposed / Superseded.

## D-001 Debian 13 stable + backports as base — Accepted
Originally proposed: Fedora. Owner chose Debian.
- Debian 13 (trixie) ships Qt 6.8.2 and the 6.12 kernel, which are good enough for a
  Wayland desktop. Kernel/Mesa/gamescope updates come from `trixie-backports`.
- Testing/sid was rejected for the default: no timely security support, breaks often.
- Consequences: APT instead of DNF; `live-build` + Calamares instead of Anaconda;
  snapper + grub-btrfs for snapshots (Fedora's defaults do not apply). We package our
  Rust components with vendored crates rather than through Debian's per-crate Rust packaging.
- Risk: NVIDIA and very new GPUs need newer Mesa/kernels than stable; backports must
  be enabled by default, and we may host our own Mesa builds later.

## D-002 Compositor in Rust on Smithay — Accepted
Alternatives: wlroots (C), KWin/Mutter fork. Smithay is proven by niri and
cosmic-comp, gives memory safety, and lets us own window management fully.
Pinned to 0.7.x; Smithay has breaking releases, so upgrades are deliberate.

## D-003 One compositor, pluggable layout policies — Accepted (validated in M1)
Modes are layout policy + shell profile, not separate compositors. M1 proves the
policy switch keeps clients alive (scripts/nested-smoke-test.sh).

## D-004 Shell as Qt6/QML layer-shell clients — Proposed
Shell UI runs out of process (crash isolation, fast iteration with QML). Uses
LayerShellQt (in Debian). Compositor exposes standard protocols plus `veyra-shell-v1`.

## D-005 Go for services and tooling, D-Bus via godbus — Accepted
Except theming, which shares the Forma colour code with the compositor (D-011).

## D-006 Debug IPC socket in addition to D-Bus — Accepted
A line/JSON Unix socket (like swaymsg/niri msg) makes the compositor scriptable and
testable without a bus. Not a stable public API; D-Bus/Wayland protocols are.

## D-007 TOML config, files are the source of truth — Accepted
GUI and CLI edit the same files through `veyra-settingsd`; credentials never in TOML.

## D-008 Gaming mode is the SteamOS gaming-mode stack — Accepted
Owner requirement: Veyra Play *is* the SteamOS gaming mode, not a custom UI.
- Steam's `-gamepadui` (+ `-steamos3` flags) inside an embedded gamescope session,
  following the open-source `gamescope-session` / `gamescope-session-steam` design
  used by ChimeraOS and Bazzite.
- gamescope from `trixie-backports` (3.16.x), Steam via Debian's `steam-installer`
  (contrib); the Steam client is downloaded by the user, never redistributed.
- "Switch to Desktop" in Steam calls `steamos-session-select`; we ship a compatible
  implementation that switches the display-manager session to Veyra Desktop and back.
- Risk: Valve can change the flags/hooks Steam expects; track Bazzite/ChimeraOS.

## D-009 Windows apps via WinBoat — Proposed
WinBoat (MIT, beta ~0.9 in early 2026) runs Windows in a container (dockur/windows)
via Docker or Podman and shows apps through FreeRDP RemoteApp. We integrate through
an adapter so WinApps can replace it if WinBoat stalls. No Windows images shipped;
user supplies the licence. Podman mode had no USB passthrough at 0.9; no GPU passthrough.

## D-010 Project trust for `veyra.toml` — Proposed
Project commands, services and secret access run only after explicit, per-project,
hash-pinned trust (changes to the file revoke trust), similar to direnv `allow`.

## D-011 Veyra Forma uses Material 3 colour science — Proposed
Dynamic colour uses the HCT colour space and tonal-palette scheme generation from
Google's material-color-utilities (Apache-2.0), via the maintained Rust port
(`material-colors` crate) inside a shared `forma` crate. Inter (OFL) is the UI
typeface; icons are Material Symbols Rounded (Apache-2.0) restyled where needed.
We take M3's principles and algorithms, not Google branding.

## D-012 Keyboard shortcut presets; Veyra default = Omarchy — Accepted
Owner requirement: presets for Omarchy, Hyprland, Windows, macOS, Veyra and Custom,
selectable at install and in settings; Veyra's defaults are Omarchy's so the owner
doesn't need to relearn them. Presets are data tables of `combo → IPC command`; custom
bindings layer over a preset in the same format. Unimplemented shortcuts stay unbound
and are listed in docs/KEYBINDINGS.md. Omarchy changes its bindings over time; the
table records the commit date it was checked against.
