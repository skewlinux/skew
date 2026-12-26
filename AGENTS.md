# Skew Linux — Agent Instructions

## Project

Skew is a developer-focused Linux distribution with
a custom adaptive Wayland desktop environment.

## Before starting

1. Read .github/handoff.md.
2. Inspect git status.
3. Read relevant architecture documentation.
4. Identify the current milestone.
5. Inspect only the files relevant to the task.

Existing source code is authoritative when documentation
is outdated. Correct discrepancies when encountered.

## Development rules

- Preserve existing working functionality.
- Respect architectural boundaries.
- Prefer maintainable solutions.
- Reuse established libraries.
- Avoid unnecessary dependencies.
- Avoid unrelated refactoring.
- Never revert user changes.
- Never fabricate test results.
- Never mark unfinished functionality as complete.
- Never commit secrets, credentials or private keys.
- Do not modify the host operating system unnecessarily.
- Test operating system changes in isolated environments.
- Act as project manager. Commit and push verified changes, run candidate builds,
  and manage package releases without asking for routine approval.
- Report release blockers and notify the owner before the first public v1 deploy.

## Code quality

- Follow existing formatting conventions.
- Use descriptive identifiers.
- Handle errors explicitly.
- Document non-obvious engineering decisions.
- Add regression tests for fixed bugs where practical.
- Keep public interfaces stable.
- Validate configuration and external input.

## Architecture

Read docs/ARCHITECTURE.md before making architectural
changes.

Record significant decisions in docs/DECISIONS.md.

Update docs/PROJECT_STRUCTURE.md whenever component
boundaries or important directories change.

## Design (Skew Forma)

All UI follows docs/DESIGN.md. Use Forma tokens for colours, shape, spacing,
typography, elevation and motion; never hardcode them in components. New
components go into the component gallery with all interaction states.
Animations are interruptible springs and must honour reduced/disabled motion.
In code: tokens come from the `forma` crate (scheme roles, `Corner`, `Elevation`,
`SpringParams` presets through `MotionLevel::apply`). Compositor drawing lives in
`compositor/src/render.rs` (element list), `border.rs` (frames), `decor.rs` (floating title bars), `shaders.rs` (GLES
frame and clip shaders) and `anim.rs` (springs, fades, workspace slide).

## Usage efficiency

- Read relevant files only.
- Use targeted searches.
- Avoid repeatedly reading unchanged files.
- Keep reasoning summaries concise.
- Do not generate unnecessary documentation.
- Do not spawn subagents by default.
- Avoid rewriting working components.
- Do not repeatedly retry identical failing approaches.
- Prefer focused tests during development.

## Verification

Run the relevant formatter, compiler, static analysis
and tests whenever available.

Clearly distinguish:

- Verified working
- Compiles but untested
- Partially implemented
- Blocked
- Planned

## Handoff

Update .github/handoff.md after each significant
completed unit of work.

Include:

- Current milestone
- Implemented functionality
- Changed files
- Verification results
- Known issues
- Remaining tasks
- Exact next action
- Relevant commands

Keep the handoff concise and replace obsolete
information instead of appending endless session logs.

Update the handoff incrementally so an unexpected
session termination does not destroy project context.

## Completion

Finish with a short summary of changes, verification
results and remaining blockers.

Do not repeat information already documented unless
important to the user.

## Quick reference

- Base distribution: Debian 13 stable + backports (docs/DECISIONS.md D-001).
- Gaming mode: the SteamOS gaming-mode stack (Steam `-gamepadui` inside a
  gamescope session), not a custom UI (docs/DECISIONS.md D-008).
- Shortcuts: Skew default preset = Omarchy's bindings (docs/KEYBINDINGS.md, D-012).
- Naming: Skew Linux (formerly Veyra OS, D-013). Use Skew names only; `veyra`
  survives solely as a legacy config/env fallback in the compositor.
- Branding: canonical SVGs in branding/svg/ (never redraw them); bird geometry is
  fixed, its colour may follow the theme. Brand amber #FFB547 is the default accent,
  not a fixed scheme: all UI uses theme tokens (D-015).
- Boot splash: distro/plymouth/ (D-014); test VM: distro/image/.
- Status: M0–M6 done (M5 = `skew-shell` v0: `Super+Esc` system menu,
  `Super+Space` search, Classic/Modern/Tiling modes, component gallery);
  M6 done (Skew Control, skew-settingsd, Theme1, notifications, portal
  Settings backend, screencopy); M7 built, not fully verified (GRUB snapshot boot never passed);
  M8–M9 done (built: Studio + `skew` CLI, Skew Play; tested at M10); M10 (Skew Bridge, Install tab) in progress (`.github/handoff.md`). Theme file: `~/.config/skew/theme.forma.toml`.
- Build and test:

  ```bash
  cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings
  cargo test --workspace
  cmake -S shell -B shell/build && cmake --build shell/build -j"$(nproc)"
  ./scripts/nested-smoke-test.sh   # runtime test: Xvfb, foot, weston-terminal (+ xdotool)
  ./scripts/headless-smoke-test.sh # no X/GPU: headless backend, two outputs
  ./scripts/shell-smoke-test.sh    # runtime test: skew-shell modes, menus, search, gallery
  ./scripts/theme-dbus-test.sh     # org.skewlinux.Theme1 D-Bus service (private bus)
  ./scripts/control-smoke-test.sh  # Skew Control pages (real clicks)
  ./scripts/studio-smoke-test.sh   # Skew Studio (real clicks; stub podman and pkcon)
  ./scripts/settings-dbus-test.sh  # org.skewlinux.Settings1 (private bus, headless compositor)
  ./scripts/notifications-test.sh  # org.freedesktop.Notifications popups (real clicks)
  sudo ./scripts/polkit-agent-test.sh target/trixie-clean  # polkit password dialog, pkexec end to end (Debian tree)
  ./scripts/portal-dbus-test.sh    # portal Settings backend (private bus)
  ./scripts/screencopy-test.sh     # wlr-screencopy with grim (nested)
  sudo ./scripts/snapshots-test.sh target/trixie-clean  # Btrfs snapshots, rollback, GRUB snapshot menu (loop device)
  ./scripts/snapshot-menu-test.sh  # GRUB snapshot menu catches snapshots made during update-grub
  ./scripts/session-switch-test.sh # skew-session desktop <-> gaming mode loop (stand-ins for Steam/gamescope)
  (cd settingsd && go vet ./... && go test ./...)
  ```
