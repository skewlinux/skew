<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="branding/svg/skew-lockup.svg">
  <img src="branding/svg/skew-wordmark.svg" width="260" alt="Skew Linux">
</picture>

### One system, every workflow.

**Skew Linux** is a Linux distribution built on Debian 13, with its own Wayland
desktop, **Skew Desktop**. Offline-first, no accounts, no telemetry.

![Debian 13](https://img.shields.io/badge/Debian-13-A81D33?logo=debian&logoColor=white)
![Wayland](https://img.shields.io/badge/Wayland-native-FFB547)
![Status](https://img.shields.io/badge/status-pre--release-FFB547)

</div>

---

## Why Skew

Most Linux desktops ask you to pick a lane: a floating desktop for browsing, a tiling
manager for work, a gaming session that feels like a different machine. Skew takes
the view that your machine should follow what you are doing.

- **One desktop, three modes.** Classic, Modern and Tiling, switched at any time with
  your apps still open.
- **Offline first.** Nothing needs a network to work. No accounts, no sign-in, no
  telemetry. This is a design rule, not a setting.
- **Gaming built in.** Gaming Mode is the SteamOS experience (Steam's console
  interface), one menu entry away, and back to the desktop just as fast.
- **Safe updates.** On Btrfs (the default), every update is preceded by a snapshot.
  Roll back from Skew, or pick an older snapshot straight from the boot menu.
- **Yours to shape.** Colours follow your wallpaper or a colour you pick, and
  shortcuts come in familiar presets (Omarchy, Hyprland, Windows, macOS) or your own.
- **Built on Debian.** A stable base and the whole Debian archive for everything Skew
  doesn't ship itself.

## What's inside

| | |
|---|---|
| **Skew Desktop** | The desktop: windows, workspaces, panel, launcher, dock, search (`Super+Space`) and the system menu (`Super+Esc`) |
| **Skew Control** | Settings: appearance, wallpaper, keyboard shortcuts, system updates |
| **Skew Forma** | The design system behind every colour, corner and animation |
| **Skew Play** | Gaming Mode, the SteamOS gaming stack |
| **Skew Studio** | Project environments and the `skew` command |
| **Skew Bridge** | Optional WinBoat setup and Windows app search |

## Status

Skew is in development. **v1.0** will be the first public ISO release.
Individual packages are already available through the signed Skew archive.
For older installations, see [Updating an existing VM](docs/BUILDING.md#updating-an-existing-vm).

| Area | Status |
|---|---|
| Desktop, shell and the three modes | Working |
| Skew Control and desktop services | Working |
| Installer, live ISO, snapshots and rollback | Working in virtual machines; final checks in progress |
| Skew Studio and the `skew` command | Built and tested in a nested desktop |
| Gaming Mode | Session switching tested with stand-ins. Steam on a GPU remains unverified |
| Skew Bridge | Search opens WinBoat for app selection |
| Skew icon theme | Ten adaptive icons. Live refresh checks pending |

Real hardware coverage (GPUs, laptops, multi-monitor) is still limited. See the
[roadmap](docs/ROADMAP.md) for what comes next.

## Documentation

- [Keyboard shortcuts](docs/KEYBINDINGS.md)
- [Configuration](docs/CONFIGURATION.md)
- [Design system](docs/DESIGN.md)
- [Roadmap](docs/ROADMAP.md)

---

<div align="center">

**Skew Linux** · built on Debian 13

</div>
