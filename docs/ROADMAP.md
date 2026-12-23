# Roadmap

Each milestone ends with something independently testable. Order follows the rule:
prove the desktop architecture before visuals, packaging or optional apps.

| # | Milestone | Exit criteria | Status |
|---|---|---|---|
| M0 | Repository, docs, agent instructions | Docs let a new agent continue | Done |
| M1 | Nested compositor, floating ↔ tiling | Smoke test: clients survive layout + workspace switches | **Done** |
| M2 | Compositor foundations | TOML config + live reload (incl. custom key bindings over a preset); Xwayland; layer-shell; xdg-decoration (SSD); interactive resize; cursor; keyboard layouts; fractional scale; headless backend for multi-output tests | Next |
| M3 | Real session | DRM/KMS, libinput, libseat; multi-monitor; per-output workspaces; launches from greetd/SDDM in a VM | Planned |
| M4 | Forma in the compositor | `forma` token crate; dynamic colour engine; rounded corners, borders, shadows; spring animation engine (open/close, tiling rearrange, workspace switch); reduced motion | Planned |
| M5 | Shell v0 + modes | QML panel/launcher/dock/bar; `veyra-shell-v1`; runtime Classic/Modern/Tiling switch; component gallery | Planned |
| M6 | Services + Veyra Control | settingsd, themed, notifications, portal backend; Appearance page (intensity/roundness/motion sliders); Keyboard page with shortcut preset picker | Planned |
| M7 | Distribution | live-build ISO, Calamares (with shortcut preset step), Btrfs + snapper rollback, APT repo, update manager, recovery | Planned |
| M8 | Veyra Studio + `veyra` CLI | `veyra init/open/stop/export/restore`, trust model, toolchains, Podman services | Planned |
| M9 | Veyra Play | Boot to SteamOS gaming mode, switch to desktop and back | Planned |
| M10 | Veyra Bridge | Guided WinBoat setup, launcher integration | Planned |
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
