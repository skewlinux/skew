# Architecture Decisions

Format: context → decision → consequences. Status: Accepted / Proposed / Superseded.

## D-001 Debian 13 stable + backports as base — Accepted
Fedora was considered; Debian was chosen.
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

## D-004 Shell as Qt6/QML layer-shell clients — Accepted
Shell UI runs out of process (crash isolation, fast iteration with QML). Uses
`LayerShellQt >= 6.0` where packaged (Debian 13), with a bundled
`Qt6::WaylandClientPrivate` shell-integration plugin (`libskew-layer-shell.so`)
as fallback when Qt6 LayerShellQt is absent (such as Ubuntu 24.04 / Qt 6.4.2).
Compositor exposes standard protocols plus `skew-shell-v1`.

## D-005 Go for services and tooling, D-Bus via godbus — Accepted
Except theming, which shares the Forma colour code with the compositor (D-011).

## D-006 Debug IPC socket in addition to D-Bus — Accepted
A line/JSON Unix socket (like swaymsg/niri msg) makes the compositor scriptable and
testable without a bus. Not a stable public API; D-Bus/Wayland protocols are.

## D-007 TOML config, files are the source of truth — Accepted
GUI and CLI edit the same files through `skew-settingsd`; credentials never in TOML.

## D-008 Gaming mode is the SteamOS gaming-mode stack — Accepted
Requirement: Skew Play *is* the SteamOS gaming mode, not a custom UI.
- Steam's `-gamepadui` (+ `-steamos3` flags) inside an embedded gamescope session,
  following the open-source `gamescope-session` / `gamescope-session-steam` design
  used by ChimeraOS and Bazzite.
- gamescope from `trixie-backports` (3.16.x), Steam via Debian's `steam-installer`
  (contrib); the Steam client is downloaded by the user, never redistributed.
- "Switch to Desktop" in Steam calls `steamos-session-select`; we ship a compatible
  implementation that switches the display-manager session to Skew Desktop and back.
- Risk: Valve can change the flags/hooks Steam expects; track Bazzite/ChimeraOS.

## D-009 Windows apps via WinBoat — Proposed
WinBoat (MIT, beta ~0.9 in early 2026) runs Windows in a container (dockur/windows)
via Docker or Podman and shows apps through FreeRDP RemoteApp. We integrate through
an adapter so WinApps can replace it if WinBoat stalls. No Windows images shipped;
user supplies the licence. Podman mode had no USB passthrough at 0.9; no GPU passthrough.
2026-12-24 (owner): WinBoat is an optional install from the Install tab of
Super+Space search, with **Docker** (USB passthrough; Podman has none in 0.9).
`skew-get` installs docker.io, docker-compose (Compose v2 plugin) and
freerdp3-x11 from Debian and WinBoat's GitHub .deb at a **pinned version and
SHA-256** (a WinBoat release needs a Skew update), and adds the user to the
docker group. The same tab offers Packages (`skew-packages`, PackageKit) and
App Store (Bazaar, io.github.kolunmi.Bazaar, from Flathub).

## D-010 Project trust for `skew.toml` — Proposed
Project commands, services and secret access run only after explicit, per-project,
hash-pinned trust (changes to the file revoke trust), similar to direnv `allow`.

## D-011 Skew Forma uses Material 3 colour science — Proposed
Dynamic colour uses the HCT colour space and tonal-palette scheme generation from
Google's material-color-utilities (Apache-2.0), via the maintained Rust port
(`material-colors` crate) inside a shared `forma` crate. Inter (OFL) is the UI
typeface; icons are Material Symbols Rounded (Apache-2.0) restyled where needed.
We take M3's principles and algorithms, not Google branding.

## D-012 Keyboard shortcut presets; Skew default = Omarchy — Accepted
Requirement: presets for Omarchy, Hyprland, Windows, macOS, Skew and Custom,
selectable at install and in settings; Skew's defaults are Omarchy's, so
Omarchy users don't need to relearn them. Presets are data tables of `combo → IPC command`; custom
bindings layer over a preset in the same format. Unimplemented shortcuts stay unbound
and are listed in docs/KEYBINDINGS.md. Omarchy changes its bindings over time; the
table records the commit date it was checked against.

## D-013 Rename Veyra OS → Skew Linux — Accepted
Decided 2026-12-23. Names: Skew Linux / Skew (distribution), skew (wordmark),
Skew Desktop, Skew Shell, Skew Forma, Skew Control, Skew Studio, Skew Bridge,
Skew Play, `skew` CLI; D-Bus prefix `org.skewlinux.`. Canonical assets are the
supplied SVGs in `branding/svg/` (never redrawn). Migration: the compositor still
reads `~/.config/veyra/` and `/etc/veyra/` after the new paths (with a warning),
accepts `preset = "veyra"`, and `msg` honours `VEYRA_SOCKET`. Git history is kept.

## D-014 Boot splash: Plymouth script theme from pre-rendered frames — Accepted
The supplied prototype (script plugin + PNG frames) is kept: no video decoder at
boot, no dependencies beyond plymouth's script plugin and plymouth-label (text).
The loop is stored as one base image plus 80 small dot strips (exact, verified),
so ~300 KB instead of ~100 MB of decoded frames stays in RAM. The script plugin
has no device-scale API and draws in logical pixels (plymouth upscales on HiDPI),
so a 2x set is used only on large unscaled displays. Plymouth re-runs the script
on every re-show (e.g. ESC and back); the boot-progress clock, which survives, is
used to skip the intro when it already played. The theme selects itself only on
first install so later user choices persist. Password prompts use a custom field
(pre-rendered images, since the script plugin cannot draw shapes) and rewrite
cryptsetup/systemd wording to a short "Unlock <disk>" label.

## D-015 Personalisation is a core architecture feature — Accepted (design), Planned (implementation)
Requirement: no fixed colour scheme. Three modes — palette from a custom
wallpaper, user-picked colours, and handcrafted palettes for official wallpapers —
produce one semantic token set consumed by everything Skew draws, with live
propagation and transitions, enforced contrast, light/dark, persistence, previews
and restore-defaults. The bird's geometry is fixed; its colour may follow the theme.
Engine: the `forma` crate (D-011) inside `skew-themed`, published over D-Bus
(docs/DESIGN.md §3). Audit at time of decision: spec only, no engine code exists yet;
compositor colours (background) are still constants pending M4.

## D-016 Skew Code is a separate v2.0 project — Proposed

Goal: a native AI coding agent harness, planned for Skew Linux 2.0.0 and
not part of v1 scope. It lives in its own `skew-code` repository so other
distributions can use it; the command is `skew-code`, aliased to `skew code` on
Skew, and packages come from the Skew APT mirror. The implementation details in
docs/plans/skew-code.md are preliminary. The language (Go proposed, while the rest
of Skew is Rust) is decided at kickoff.

## D-017 Floating windows get compositor-drawn title bars — Accepted

Problem: the client-drawn title bars of floating windows (foot, Qt's
default decoration) were white and off-theme in Classic and Modern. Every client
that binds xdg-decoration is now told to use server-side decorations; floating
ones get a Forma title bar from the compositor (`compositor/src/decor.rs`), tiled
ones keep the bar-less frame (DESIGN.md §6). Clients without xdg-decoration
(GTK/libadwaita) keep their own headers, coloured by the `skew-themed` GTK export.
The bar sits outside the window geometry so layouts and client sizes are
unchanged. Titles are rasterised with `fontdue` (pure Rust, no system library)
from Inter, the UI font. No minimize button until there is a restore path.

## D-018 Theme settings are served by skew-themed (`org.skewlinux.Theme1`) — Accepted

Theme settings (wallpaper, seed colour, appearance, variant, roundness, motion)
live in `theme.forma.toml`, which only `skew-themed` writes. Its D-Bus interface
is therefore served by `skew-themed serve` itself (Rust, `zbus`), not proxied
through the Go `skew-settingsd`: one writer, one validator, shared with the CLI
(`themed/src/ops.rs`). `skew-settingsd` (`org.skewlinux.Settings1`, D-005) covers
everything else (desktop mode, keyboard preset, compositor options). The service
is D-Bus activated (`distro/session/dbus/`), re-reads the file on every call and
polls it once a second, so CLI and editor changes are announced as well; it
exits when the bus goes away. Interface: `docs/ARCHITECTURE.md` §2.

## D-019 Notifications are served by skew-shell, not a separate notifyd — Accepted
The popups are shell UI drawn with Forma, and the shell already holds the QML
engine, layer-shell surfaces and theme. A separate daemon would need its own
copy of all of that plus an IPC channel to the shell, for no isolation gain:
the notification server has no privileges. So `skew-shell` owns
`org.freedesktop.Notifications` (Desktop Notifications Spec 1.2: body, actions,
urgency, replaces_id, expiry, close reasons). If another daemon (mako, dunst)
already owns the name, the shell leaves it alone. Bodies are shown as plain
text (markup tags stripped), text is length-capped and at most five popups
are kept. Planned: icons/images, a history list, do-not-disturb.

## D-020 Portal backend: skew-themed serves Settings, upstream backends the rest — Accepted
Apps (GTK/libadwaita, Qt, Firefox, Chromium, Flatpak) learn dark/light, accent
colour and reduced motion from `org.freedesktop.portal.Settings`. skew-themed
already owns the theme, so it also serves `org.freedesktop.impl.portal.Settings`
(bus name `org.freedesktop.impl.portal.desktop.skew`, same process as Theme1,
`themed/src/portal.rs`): `color-scheme` from the appearance, `accent-color` from
the resolved primary role, `reduced-motion` from the motion level. Everything
else uses maintained upstream backends, selected in
`distro/session/portal/skew-portals.conf`: xdg-desktop-portal-gtk by default
(file chooser, …), xdg-desktop-portal-wlr for Screenshot/ScreenCast. Writing our
own file chooser or screen-cast backend would duplicate those for no gain.
Screenshot/ScreenCast use the compositor's `zwlr_screencopy_manager_v1` v3
(`compositor/src/screencopy.rs`, shm only), the protocol Debian 13's
xdg-desktop-portal-wlr 0.7.1 and grim speak. Sandboxed clients are denied it:
the compositor implements `wp_security_context_manager_v1` (`compositor/src/security.rs`),
and a client accepted through a security context (Flatpak) does not see the
screencopy global, nor `zskew_shell_manager_v1`, `zwlr_layer_shell_v1` or the
security-context manager itself. Such apps capture the screen through the portal,
which asks the user. Tested end to end by `compositor/tests/security_context.rs`
(real compositor, headless backend). Not restricted: the XWayland shell global,
because Smithay offers no client filter for it and only Xwayland binds it.

## D-021 Installer: Calamares with Skew steps, reusing Debian's helpers — Accepted

Skew installs with Calamares 3.3 from Debian 13, configured in `distro/installer/`
and packaged as `skew-installer` (live image only; the packages step removes it
from the installed system). The configuration is loaded with
`calamares -c /usr/share/skew/installer` instead of replacing `/etc/calamares`,
because that directory belongs to calamares-settings-debian, whose tested helper
jobs (sources-media, bootloader-config, dpkg-unsafe-io, sources-final) Skew reuses;
shipping the same paths would be a dpkg file conflict.

Skew's own steps are two `packagechooser` instances in legacy mode (shortcut preset,
browser), whose picks are applied by one `shellprocess` job running
`/usr/lib/skew/installer/skew-apply` on the live system. The preset is written with
`skew-settingsd set keybindings.preset`, the code path Skew Control uses. Chromium is
Debian's; Google Chrome is bootstrapped from Google's repository with their published
key in a dedicated `Signed-By` keyring, which is deleted once Chrome's own postinst has
taken over `google-chrome.sources` with its own keyring. Nothing of Google's is added
unless Chrome is picked. The default file system is Btrfs (see D-022).

Verified: Calamares 3.3.14 loads the configuration (nested under Skew's compositor);
both Skew pages render and real clicks store `packagechooser_shortcuts` /
`packagechooser_browser`; `skew-apply` run against a Debian 13 tree for all three
browser choices (Chrome: handover leaves only Chrome's keyring, `apt update` clean)
and rejects bad input before changing anything. Not yet verified: a full installation
from the live ISO (needs the ISO to carry skew-installer and GRUB in its pool).

## D-022 Snapshots: snapper + rollback by swapping the @ subvolume — Accepted

On a Btrfs root the installer creates `@` (/), `@home`, `@snapshots` (/.snapshots)
and `@var_log` (/var/log); `skew-snapshots` sets up snapper (`skew-snapshots-setup`:
number cleanup, 10 snapshots + 5 important, no hourly timeline, a "fresh install"
restore point) and snapper's own APT hook snapshots before and after every package
change.

`snapper rollback` is not used: it changes the Btrfs default subvolume, but Debian's
GRUB (`rootflags=subvol=@` from 10_linux) and fstab (`subvol=@`) name the subvolume
explicitly, which overrides the default, so the old system would boot anyway
(Debian bug #932127; openSUSE relies on its own GRUB patches). grub-btrfs (snapshot
boot menu) is not packaged in Debian 13. Instead `skew-rollback <n>` renames the
current `@` to `@rollback-<UTC time>` and creates a writable snapshot of snapshot
<n> as the new `@`. GRUB and fstab keep pointing at `@`; `/boot` is inside `@`, so
kernel, modules and grub.cfg roll back together. `skew-rollback undo` swaps back,
`clean` deletes kept systems, and both refuse to stack changes while a rollback is
waiting for a reboot. Personal files (/home), logs and the snapshots are separate
subvolumes and never roll back.

Verified by `scripts/snapshots-test.sh` (real Btrfs in a loop device, 7 checks:
layout, setup, APT hook with a real system bus, rollback across a remount from
fstab, undo, clean, refusals). Not yet verified: booting a rolled-back system
through GRUB (needs a full install) and the Calamares Btrfs path. Btrfs is the
installer default (partition.conf), because the snapshots, rollback and the boot
menu (D-028) need it; ext4 and XFS remain selectable and simply have no snapshots.


## D-023 Polkit agent lives in skew-shell — Accepted

**Context.** Admin actions (PackageKit updates, NetworkManager, `pkexec`) ask polkitd
for authentication, and the request goes to a registered agent. Skew had none, so those
requests failed with "No authentication agent found".

**Decision.** `shell/src/PolkitAgent.*` implements the polkit listener in skew-shell
(PolkitQt6-1 `Agent::Listener`/`Session`) and draws the password prompt in
`qml/shell/PolkitDialog.qml` with Forma components, on an exclusive overlay surface that
exists only while a request is active (the same pattern as the system menu).
Rationale: the dialog gets the Forma look without a KDE or LXQt agent and their
dependencies; the shell already owns the keyboard and overlay plumbing.

**Consequences and risks.**
- A shell crash means no agent until the shell restarts; requests in that gap fail.
- One request is handled at a time; others wait in a queue (a dialog that stays up
  is never replaced under the user).
- Only the unix-user identity matching the current uid is preferred; otherwise the first
  unix-user identity offered (usually an admin).
- The password passes from the field to polkit's PAM conversation only; it is not
  stored, logged or forwarded. The QML field and the Qt strings still hold it in memory
  until the dialog closes.
- Without `libpolkit-qt6-1-dev` the shell builds without the agent (`SKEW_HAVE_POLKIT`),
  so the Ubuntu host build keeps working.
- Test hook: `SKEW_POLKIT_AGENT_PROCESS=<pid>` registers for a process instead of the
  shell's logind session, like `pkttyagent --process`. `scripts/polkit-agent-test.sh`
  uses it.

Verified: `scripts/polkit-agent-test.sh` in the Debian 13 tree (wrong password shows the
error and pkexec keeps waiting, the right one grants, Escape refuses and closes the
dialog, the password appears in no log). Not verified: a real logind session
(`UnixSessionSubject` registration), PackageKit or NetworkManager as the requester,
and a Skew session on real hardware.

## D-024 `skew` CLI v0 and the project trust model — Accepted

**Context.** M8 (Skew Studio) needs a project file, toolchain detection and Podman
services. D-010 proposed hash-pinned, per-project trust for project definitions;
ARCHITECTURE.md §2 sketched a Go + Qt CLI around `skew.toml`.

**Decision.** The first slice is the `cli/` crate (`skew-cli`, binary `skew`), in Rust
with clap (derive), in the same workspace as the compositor and themed. It implements
`init`, `status`, `trust`, `untrust`, `services list|up|down`. The project file is
`DIR/.skew/project.toml` (name, toolchains, services, created). Services are
`[[services]]` tables: name, image, ports (`HOST:CONTAINER`, optionally `IPV4:` prefix and
`/tcp|/udp`), env. Podman runs as `podman run -d --name skew-<project>-<id>-<service> ...` and
`podman rm -f`, from an argv array with no shell. Every string is validated first; a
project file that fails validation never loads.

Trust (implements D-010): a per-user store at `$XDG_DATA_HOME/skew/trusted.toml`
(mode 0600, atomic writes) holds the canonical project directory and the SHA-256 of
that project's `project.toml` bytes. `services up` refuses unless the current bytes
match. `services down` needs no trust: stopping runs nothing from the project and only
removes containers named `skew-<project>-<id>-<service>`, where `<id>` is 8 hex digits of the SHA-256 of the canonical project directory, so copies of a project in other folders have their own containers. Ports without an address are
published on 127.0.0.1 only (Podman's default is every interface, which would expose a
dev database and its password to the local network). Editing the file revokes trust, and moving the directory does too.
Nothing inside a project can write the store. `init` never grants trust; `skew trust`
prints the services it approves. `status` and `services list` only read.

**Deviations from the design docs, chosen on purpose.**
- File location: `.skew/project.toml` instead of the `skew.toml` named in D-010 and
  ARCHITECTURE.md. A hidden directory keeps the project's own root uncluttered and leaves
  room for future state. ARCHITECTURE.md §2 and §7 still say `skew.toml` and must be
  updated when M8 is accepted.
- Language: Rust instead of Go (D-005). The CLI shares the workspace, lint and test setup
  with the other system tools, and the trust and argv logic needs no Go services. The
  Go-based services remain as D-005 says. ARCHITECTURE.md §2 still says Go + Qt.

**Consequences and risks.**
- Ports without an address are published on all interfaces (Podman's default). Use
  `127.0.0.1:HOST:CONTAINER` to keep a service local.
- Trust checks a hash, not the content. A reviewed project file cannot change without the
  user re-running `skew trust`, but the services it approves run with the user's rights
  under Podman.
- A corrupt trust store is an error, never treated as empty, so revoked trust cannot
  quietly come back.
- Not in v0: `open`, `stop`, `export`, `restore`, toolchain installation, secrets, and
  upward search for the project root (commands take DIR, default `.`).

Verified: `cargo test -p skew-cli` (22 unit tests: round-trip, toolchain detection,
trust including the changed-hash case, argument validation, podman argv), and a manual run
against a stub `podman` (argv, `trust`/`untrust`, refusal after an edit). Verified later with real Podman 5.4.2 in a Debian 13 tree: trust refusal, up, status,
down, loopback-only publishing and a repeated up.


**Later additions (same session).** `open` starts services only for a trusted project and
opens a terminal in the project root; `stop` = `services down`. `export` writes a tar.gz
(GNU tar, argv only) without build output and dependency caches; `restore` lists the archive
first and refuses absolute paths, `..`, more than one top-level entry or a missing project
file, extracts through a staging directory and never carries trust (a restored project is at
a new path). `toolchains install` installs Skew's fixed Debian packages per toolchain with
`pkcon`, so PackageKit and polkit handle privileges and skew never runs as root.

## D-025 Skew Control uses PackageKit for system updates — Accepted

**Context.** Debian 13 provides PackageKit 1.3.1 with an APT backend and Qt 6
bindings. Its transactions expose package IDs, security classifications,
progress and restart requests while keeping package management outside the desktop.

**Decision.** `skew-control --section updates` runs as the desktop user.
`UpdatesClient` refreshes the cache, asks PackageKit for updates and looks up
installed versions by package name and architecture. The install action submits
the listed package IDs to `updatePackages` with the trusted-packages flag.
The client outlives the page so changing pages preserves transaction state.

**Consequences and risks.**
- PackageKit and polkit decide authorisation. On the installed Debian 13 VM,
  refresh ran without a prompt and `system-update` required authentication. Requests for
  admin authentication, including installs and removals, go to the existing
  shell agent (D-023). Skew adds no polkit rules.
- Snapper's APT hook owns snapshots (D-022). Control shows a notice when
  `/etc/snapper/configs/root` exists. This check cannot confirm that a snapshot
  succeeded. Granting snapper `ALLOW_GROUPS` would also allow privileged file
  changes through `undochange`.
- Without `libpackagekitqt6-dev` the build omits the Updates entry. The Debian
  build includes the binding and requires the `packagekit` daemon when linked,
  since Debian's binding only suggests it.


## D-026 Application icons and minimize — Accepted

**Context.** Title bars and the shell's window lists showed names only, and a
window could not be hidden.

**Decision.**
- Icons resolve `app_id` → desktop file (id, id ignoring case,
  `StartupWMClass`, last part of a reverse-DNS id) → `Icon=` → icon theme
  (GTK's `gtk-icon-theme-name`, its parents, hicolor, Adwaita) → `pixmaps`.
  The compositor does this in `icons.rs` with its own small theme lookup, which
  takes explicit directories and so is testable; the shell mirrors the matching
  in `AppIconProvider` and lets `QIcon::fromTheme` find the file.
- One new dependency, `resvg` without default features: it rasterises SVG
  icons and its `tiny-skia` decodes PNG. No XPM.
- Title bars show no icon when none is found; the shell shows the generic
  application icon.
- Minimizing is a flag in the workspace model: the window stays on its
  workspace but is not arranged, focused or drawn. Only Classic and Modern
  allow it (button and client requests), because only they have a taskbar or
  dock to restore from; switching to Tiling restores every window.
- `skew-shell-v1` version 2 adds the `minimized` bit to `window_state`. It is
  not sent to version 1 clients.

**Consequences and risks.** Without a running shell a minimized window has
nothing to restore it from. Icons are cached for the compositor's lifetime, so
a changed icon theme or a newly installed icon needs a new session.

## D-027 Skew Studio drives the `skew` CLI — Accepted

**Context.** M8 needs a graphical way to open projects, review trust and run
services. The trust model and the Podman argv already live in the `skew` CLI
(D-024); a second implementation in the app could disagree with it.

**Decision.**
- `skew-studio` (`shell/src/studio/`, `shell/qml/studio/`, built with the shell and
  shipped in skew-shell) is a Qt Quick front end that runs the `skew` binary with
  `QProcess` and an argument list, never a shell. It does not read `project.toml`
  or the trust store itself.
- The CLI gained a stable JSON form, `skew status --json` and
  `skew services status --json` (`schema: 1`; environment values are never in it).
  Toolchain state is part of `status --json`, so there is no
  `toolchains list --json`. Human output is unchanged.
- `skew trust --sha256 HASH` trusts only if `project.toml` still has that hash.
  Studio passes the hash of what it showed, so a file edited after the review is
  refused rather than trusted unseen.
- `skew toolchains install --yes` runs `pkcon -y`. Studio passes it only after its
  own dialog listing the packages. The flag was chosen over writing `y` to stdin,
  which depends on pkcon's prompt wording and order. polkit still authorises.
- A failed `podman` command no longer prints environment values in its error
  (`KEY=***`), because Studio shows errors on screen.
- "Stop all" stays available for an untrusted or changed project, as `skew stop`
  needs no trust (D-024). "Start all" needs trust and Podman.
- Recent projects are stored in `~/.config/skew/studio.ini` (QSettings).

**Consequences and risks.**
- `pkcon -y` accepts every question of that transaction, including removals APT
  needs to resolve it. The package list is Skew's fixed one.
- Found while building Studio and fixed: containers were named
  `skew-<project>-<service>`, so a restored copy and its original showed and
  stopped the same containers. Names now include an id of the project
  directory (D-024).
- File and folder dialogs are Qt's own, using the Fusion style and Forma colours.

Verified: `cargo test -p skew-cli`, `studio-output-test`, and
`scripts/studio-smoke-test.sh` (nested under Xvfb, with stub podman, pkcon and
terminal). Not verified: Debian 13 (Qt 6.8), real Podman or PackageKit through
Studio, a Skew session on real hardware.

## D-028 Boot a snapshot from GRUB with overlayroot — Accepted

**Context.** M7 asks for a way back when an update leaves the system
unbootable or broken. `skew-rollback` (D-022) needs a working system to run
in. The usual tool, grub-btrfs, is not packaged in any Debian release, and
its "writable snapshot" support covers mkinitcpio and dracut, not Debian's
initramfs-tools.

**Decision.**
- `/etc/grub.d/15_skew_snapshots` (package skew-snapshots) adds a
  "Skew snapshots" submenu with the 10 newest snapshots. Each entry boots the
  snapshot's own kernel and initramfs (boot files live in @, so each snapshot
  has its /boot) with `ro rootflags=subvol=@snapshots/<n>/snapshot
  overlayroot=tmpfs:recurse=0`.
- Debian's `overlayroot` package (cloud-initramfs-tools) puts a tmpfs layer
  over the read-only snapshot. `recurse=0` limits it to /, so /home, /var/log
  and /.snapshots stay real and files saved in /home are kept.
- Only snapshots whose initramfs postdates overlayroot's boot script are
  listed; older ones would boot read-only and fail half-way.
- `skew-snapshot-menu.path` reruns `update-grub` when /.snapshots changes,
  20 s after the burst a pre/post pair makes. It is not needed often:
  snapshots only come from APT runs and by hand (D-022).
- From a booted snapshot, `skew-rollback <n>` makes it the system. It finds
  the Btrfs device through `/media/root-ro` and tracks a pending rollback
  with a marker in /run, since @ is not the running root there.
- The generator prints nothing and exits 0 on any problem. A failing
  /etc/grub.d script fails `update-grub`, and with it kernel updates.

**Consequences and risks.** overlayroot depends on cryptsetup, so it is
pulled in. Changes to / in a booted snapshot live in RAM and are lost at
the next boot. A large upgrade there can fill the tmpfs. Snapshots from
before overlayroot was installed (such as "fresh install" on systems set up
without it) are not in the menu. They can still be rolled back to with
`skew-rollback`.

## D-029 Skew Play: switching modes inside one login — Accepted

**Context.** D-008 settled that gaming mode is Steam's `-gamepadui` inside
gamescope, following ChimeraOS's `gamescope-session`. Neither
gamescope-session package is in Debian. Steam reaches the OS through
`steamos-session-select`, `steamos-update` and pkexec helpers. Skew logs in
through greetd (D-021), which runs one command per login.

**Decision.**
- `skew-session`, the command greetd already runs, is a loop. It runs
  desktop mode (skew-compositor + Skew Shell) or gaming mode
  (`gamescope-session-plus steam`). The mode in
  `~/.local/state/skew/session-mode` is where the next login starts.
- `/usr/lib/os-session-select` is Skew's hook. ChimeraOS's
  `steamos-session-select` calls it. It records the new mode, creates
  `$XDG_RUNTIME_DIR/skew-session-switch`, then ends the running mode:
  `skew-compositor msg quit` on the desktop, `steam -shutdown` in gaming
  mode. The loop then starts the other mode, with no new login, because
  greetd's agreety would otherwise ask for the password on every switch.
  A mode that ends without the flag is a log out. Steam's names (plasma,
  desktop, gamescope) are mapped to the two modes.
- `skew-session` puts `SKEW_SESSION_MODE` into the systemd user environment
  while gaming mode runs. gamescope-session-plus starts Steam as a user
  service, which does not inherit skew-session's environment.
- A gaming mode that ends within a minute without the flag (Steam or
  gamescope failing to start) falls back to the desktop and records it.
- Package `skew-play` ships ChimeraOS's MIT files unmodified, at pinned
  commits (`distro/play/upstream/UPSTREAM`). It depends on gamescope (>= 3.16,
  trixie-backports) and recommends steam-installer (contrib, needs i386).
  Steam itself is never redistributed.
- ChimeraOS's polkit policy is not shipped. It lets any user (`allow_any`)
  run the `steamos-polkit-helpers` as root without a password. In Skew those
  helpers only report "no OS update" or succeed, so Skew's helpers run as
  the user. OS updates stay in Skew Control (D-025).

**Consequences and risks.** Valve can change the flags and hooks Steam
expects; track ChimeraOS and Bazzite and recopy the files. gamescope comes
from backports through package skew-apt-config (a dependency of
skew-session): it enables trixie-backports, as D-001 requires, and pins only
gamescope there at 500. Debian's own gamescope 3.11 would win otherwise. Gaming mode has not yet run
with real Steam on a GPU. Switching ends every app of the mode being left,
as on SteamOS.

## D-030 Btrfs mounts in the Skew installer are bounded — Accepted

**Context.** In CI, Calamares 3.3.14's `mount` module gave `/dev/vda2` a fixed
10-second limit under QEMU TCG. The mount did not finish, the Btrfs
subvolume step then ran on an unmounted path, and the install stopped
(run 51643234697). Calamares' `libcalamares.utils.mount` hard-codes that limit.

**Decision.**
- The live ISO stages a Skew-only override of Debian's mount module for
  Btrfs mounts. The timeout is 60 seconds. On failure the installer stops
  with a mount error instead of continuing.
- Other filesystems and Debian's stock module are unchanged. The override
  is applied only in the Skew live image; the hook refuses to build if the
  Calamares layout is not the expected one.
- The install test prints mount timings and guest diagnostics on failure.

**Consequences and risks.** The cause of the slow mount is not known. The
timeout is a mitigation. Run 53134417591 passed Btrfs install, rollback and
snapshot boot; its first two mounts took 9.53 and 8.00 seconds, just under
the old limit. Whether slow real disks or hosts need the longer limit is a
test question, not yet answered.

## D-031 snapper-boot is skipped under overlayroot — Accepted

**Context.** A snapshot booted from GRUB runs with `overlayroot=tmpfs`
(D-028), so `/` is a RAM layer over a read-only snapshot. snapper cannot
create a snapshot there, and `snapper-boot.service` failed in CI.

**Decision.** `skew-snapshots` ships a drop-in for `snapper-boot.service`
with `ConditionKernelCommandLine=!overlayroot`, matching the condition the
snapshot-menu units already use. Normal boots still take the boot snapshot.

**Consequences.** The drop-in ships in skew-snapshots 0.8.1, published to the
mirror on 2027-01-01, and affects only snapshots taken after the upgrade.
A snapshot boot has not yet confirmed it. `grub-common.service` and
`systemd-remount-fs.service` also failed in the snapshot boot; their cause is
not yet known and needs a journal from a snapshot boot.
