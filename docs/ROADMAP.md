# Roadmap

Each milestone ends with something independently testable. Order follows the rule:
prove the desktop architecture before visuals, packaging or optional apps.

| # | Milestone | Exit criteria | Status |
|---|---|---|---|
| M0 | Repository, docs, agent instructions | Docs let a new agent continue | Done |
| M1 | Nested compositor, floating ↔ tiling | Smoke test: clients survive layout + workspace switches | **Done** |
| M2 | Compositor foundations | Done: TOML config + live reload (incl. custom bindings), Xwayland, layer-shell, xdg-decoration policy, keyboard layouts, launcher/browser bindings. interactive move/resize + Super+drag, cursor rendering (+ wp-cursor-shape), fractional output scale, headless multi-output backend (`--backend headless`) | **Done** |
| M3 | Real session | Done: DRM/KMS backend (`--backend drm`), libinput, libseat + VT switching, monitor hotplug, verified on virtio-gpu in the Debian 13 VM; per-output workspaces (global 1–9, one shown per output, focus follows the pointer across outputs); `skew-session` launched by greetd as an ordinary user through logind, verified in the VM. Not yet tested: real GPUs, real multi-monitor, hotplug | Done |
| M4 | Forma in the compositor | Done: `forma` token crate (Material 3 seed schemes, handcrafted palettes, WCAG contrast enforcement, `.forma.toml` themes, corner and elevation tokens, analytic interruptible springs + motion levels); compositor follows the theme live: background, tiled-window frames (border in primary/outline-variant, rounded corners with clipped content, level-1 shadow), spring motion for layout changes, open/close fades, workspace-switch slide, reduced/off motion. Verified under Xvfb (screenshots, IPC trajectories). Moved to M6: wallpaper-mode seed extraction (`skew-themed`). Not yet tested on real GPUs | Done |
| M5 | Shell v0 + modes | QML panel/launcher/dock/bar; Super+Esc system menu (power, Skew Control, desktop modes, Gaming Mode) and Super+Space search over apps, settings and those actions; `skew-shell-v1`; runtime Classic/Modern/Tiling switch; component gallery | Done (verified nested/Xvfb; not on real hardware) |
| M6 | Services + Skew Control | settingsd, themed (incl. wallpaper-mode seed extraction, D-015), notifications, portal backend; Appearance page (intensity/roundness/motion sliders); Keyboard page with shortcut preset picker | Done (verified nested/Xvfb; not on real hardware) |
| M7 | Distribution | live-build ISO (boot splash done: D-014), Calamares (shortcut preset step; browser choice Chromium from Debian or Google Chrome from Google's repo, added only if picked), Btrfs + snapper rollback, APT repo, update manager, recovery | In progress: Debian packages and Calamares installer done; live ISO in progress; Btrfs + snapper, update manager, recovery planned |
| M8 | Skew Studio + `skew` CLI | `skew init/open/stop/export/restore`, trust model, toolchains, Podman services | Planned |
| M9 | Skew Play | Boot to SteamOS gaming mode, switch to desktop and back (entered from the Super+Esc menu or search, never a direct shortcut) | Planned |
| M10 | Skew Bridge | Guided WinBoat setup, launcher integration | Planned |
| v1.0 | First release | Owner decision: no public pre-releases; the first published release is v1.0, once M3–M10 are ready. A GitHub Actions workflow builds amd64 and arm64 ISOs on native runners (`ubuntu-24.04` / `ubuntu-24.04-arm`, free only while the repo is public) and publishes a release when commits are pushed to a `deploy` branch (owner's model, as in their ciorbaOS repo; `main` stays the development branch). Before the first v1.0 deploy, tell the owner so they can set up the Vercel APT mirror. Skew's own APT packages are served from a Vercel project (skewlinux/skew-mirror) at `https://mirror.skewlinux.dev`, the owner's own domain (so the host can change without touching installed sources lists); Debian packages keep coming from Debian mirrors. Updates are plain APT: every Skew component (compositor, session, Plymouth theme, skew-code, …) ships as a .deb, so `apt upgrade` updates everything. skew's own GitHub Releases carry only ISOs and checksums. Packages live in the separate public repo skewlinux/packages: one release per package version, tagged `<package>-<version>` (no epochs, since tags can't contain ':'), versioned independently of skew so one package can be hotfixed without a new ISO. A published .deb is never replaced; a hotfix is a higher version and a new release. Packages release by tag: pushing `<package>-<version>` runs a package workflow in skew (separate from the ISO deploy; BUILDING.md) that builds that one package, uploads it with the PACKAGES_TOKEN secret, refuses to overwrite an existing tag and pings skew-mirror via repository_dispatch. skew-mirror (Vercel) re-indexes every release, keeping older versions for pinning and downgrades, serves the signed indexes, and 302s `/pool/<tag>/<file>` to skewlinux/packages release assets (that repo only, so it is not an open redirect). APT checks each .deb against the signed index hashes, so the redirect doesn't weaken trust. skewlinux/packages must stay public. Verify apt redirects to GitHub's signed storage URLs on Debian 13 during release testing. Watch Vercel Hobby limits (100 GB/month transfer, team can be paused when exceeded; 100 MB CLI upload). Repo + ISO checksums signed with a key held in an Actions secret | Planned |
| v2.0 | Skew Code | Native, provider-independent AI coding agent harness with automatic per-project memory; separate `skew-code` repo, `skew-code` command (`skew code` on Skew), shipped from the Skew APT mirror. Major v2 feature, deferred until after v1.0. See docs/plans/skew-code.md | Planned |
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
