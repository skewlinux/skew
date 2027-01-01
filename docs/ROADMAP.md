# Roadmap

Each milestone ends with something independently testable. Order follows the rule:
prove the desktop architecture before visuals, packaging or optional apps.

| # | Milestone | Exit criteria | Status |
|---|---|---|---|
| M0 | Repository and docs | Architecture, design and build docs in place | Done |
| M1 | Nested compositor, floating ↔ tiling | Smoke test: clients survive layout + workspace switches | **Done** |
| M2 | Compositor foundations | Done: TOML config + live reload (incl. custom bindings), Xwayland, layer-shell, xdg-decoration policy, keyboard layouts, launcher/browser bindings. interactive move/resize + Super+drag, cursor rendering (+ wp-cursor-shape), fractional output scale, headless multi-output backend (`--backend headless`) | **Done** |
| M3 | Real session | Done: DRM/KMS backend (`--backend drm`), libinput, libseat + VT switching, monitor hotplug, verified on virtio-gpu in the Debian 13 VM; per-output workspaces (global 1–10, one shown per output, focus follows the pointer across outputs); `skew-session` launched by greetd as an ordinary user through logind, verified in the VM. Not yet tested: real GPUs, real multi-monitor, hotplug | Done |
| M4 | Forma in the compositor | Done: `forma` token crate (Material 3 seed schemes, handcrafted palettes, WCAG contrast enforcement, `.forma.toml` themes, corner and elevation tokens, analytic interruptible springs + motion levels); compositor follows the theme live: background, tiled-window frames (border in primary/outline-variant, rounded corners with clipped content, level-1 shadow), spring motion for layout changes, open/close fades, workspace-switch slide, reduced/off motion. Verified under Xvfb (screenshots, IPC trajectories). Moved to M6: wallpaper-mode seed extraction (`skew-themed`). Not yet tested on real GPUs | Done |
| M5 | Shell v0 + modes | QML panel/launcher/dock/bar; Super+Esc system menu (power, Skew Control, desktop modes, Gaming Mode) and Super+Space search over apps, settings and those actions; `skew-shell-v1`; runtime Classic/Modern/Tiling switch; component gallery | Done (verified nested/Xvfb; not on real hardware) |
| M6 | Services + Skew Control | settingsd, themed (incl. wallpaper-mode seed extraction, D-015), notifications, portal backend; Appearance page (intensity/roundness/motion sliders); Keyboard page with shortcut preset picker | Done (verified nested/Xvfb; not on real hardware) |
| M7 | Distribution | live-build ISO (boot splash done: D-014), Calamares (shortcut preset step; browser choice Chromium from Debian or Google Chrome from Google's repo, added only if picked), Btrfs + snapper rollback, APT repo, update manager, recovery | Done (built; tested at M10): Debian packages, Calamares installer (Btrfs default), live ISO, Btrfs + snapper rollback (D-022), update manager (D-025), GRUB snapshot menu for recovery (D-028). Verified: full install from the ISO in QEMU, BIOS + ext4 and UEFI + Btrfs + `skew-rollback` (`distro/iso/install-test.sh`), the update manager on an installed system. Left for M10: booting a snapshot from the GRUB menu (`distro/iso/snapshot-boot-test.py`, with the cc62d65 fix) |
| M8 | Skew Studio + `skew` CLI | `skew init/open/stop/export/restore`, trust model, toolchains, Podman services | Done (built; tested at M10): `skew` CLI done (`init`, `status`, `trust`/`untrust`, `services list/up/down/status`, `open`, `stop`, `export`, `restore`, `toolchains list/install`; packaged as skew-cli; D-024). Skew Studio v0 done (`skew-studio` in skew-shell, D-027; verified nested under Xvfb, not on Debian 13 or real hardware) |
| M9 | Skew Play | Boot to SteamOS gaming mode, switch to desktop and back (entered from the Super+Esc menu or search, never a direct shortcut) | Done (built; tested at M10): switching in one login (skew-session loop, os-session-select hook), the skew-play package (ChimeraOS gamescope-session, gamescope from backports), Gaming Mode in the Super+Esc menu and search (no shortcut), and the installer's "Gaming" step (skew-play from the medium, Steam from contrib with i386; needs a network) (D-029). Switching tested with stand-ins; not yet run with real Steam on a GPU |
| M10 | Skew Bridge | Guided WinBoat setup, launcher integration | In progress: Install tab in Super+Space search (D-009): "Windows Apps (WinBoat)" installs WinBoat 0.9.2 (pinned SHA-256) with Docker, Compose v2 and FreeRDP 3 from Debian through `skew-get` (pkexec), then opens it; the same tab has Packages (new `skew-packages`, PackageKit) and App Store (Bazaar from Flathub). Smoke-tested nested (dry run); not run against a real install. Search lists names from WinBoat usage history and opens WinBoat. Direct Windows app launch still pending |
| v1.0 | First release | No public pre-releases; the first published release is v1.0, once M3–M10 are ready. ISOs for amd64 and arm64 with checksums; Skew's packages come from Skew's signed APT repository, so `apt upgrade` updates every Skew component (release process: docs/BUILDING.md) | Planned |
| v2.0 | Skew Code | Native, provider-independent AI coding agent harness with automatic per-project memory; `skew-code` command (`skew code` on Skew), shipped from the Skew APT mirror. Major v2 feature, deferred until after v1.0. See docs/plans/skew-code.md | Planned |
| M11 | Skew icon theme | A Skew icon theme drawn to match the wallpapers and Forma: app, folder, mime and symbolic icons that follow the active theme (scheme and accent recolour them when the theme changes, like every other part of the UI, D-015); generated from Forma tokens rather than fixed colours, installed as the default icon theme so the title bars and panel (window icons) pick it up; canonical bird logo unchanged | In progress. Ten adaptive SVG icons, GTK defaults for new settings files, and cache refresh in the compositor and shell are implemented. Real desktop verification remains pending. |
| Later | Software center, clipboard history, command palette, plugins, AI integrations | | Planned |

## Major engineering risks
1. **Scope.** A full DE + distro is years of work; milestones stay small and shippable.
2. **Xwayland.** Steam, many games and legacy apps need it — first item in M2.
3. **GPU diversity (NVIDIA).** Needs newer drivers than Debian stable; test early in M3.
4. **Smithay API churn.** Pin versions, upgrade deliberately.
5. **Portals/screen capture/accessibility.** Wayland screen readers and portals need
   real work; reuse xdg-desktop-portal-wlr/gtk where possible before writing our own.
6. **Animation performance on modest hardware.** Blur and shadows must degrade
   gracefully; budget frame time, measure on llvmpipe and an iGPU.
7. **External dependencies** (Steam flags, WinBoat maturity) can change under us;
   both are behind adapters.
