# Skew Linux handoff

Updated 2026-12-24. M0–M9 are built. M10 and M11 are partial. The first
public ISO will be v1.0. Candidate 0.7.1 is for validation only.

## Current development work

- Fixed two package UI failure paths: an optional install whose `pkexec` fails
  to start now reports the error and releases the install lock, and a failed
  PackageKit refresh no longer leaks an old success notice into later searches.
  Both have regressions that failed before the fixes; the Qt build and all six
  CTest suites pass, as does `cargo fmt --all --check && cargo test --workspace`.

- Icon export now creates missing GTK config directories before writing new
  settings files, while leaving existing settings untouched. Direct export on a
  fresh configuration is covered by a regression test; this alone does not
  resolve live icon refresh in cached title bars or the dock.
- Local Rust 1.97 checks: `cargo test -p skew-themed` (10 passed),
  `cargo clippy -p skew-themed --all-targets -- -D warnings` (passed).
- Generated icon themes now invalidate compositor title-bar textures when the
  completed theme index is replaced. The shell watches the theme directory,
  invalidates Qt's icon cache and reloads QML dock/panel images. Qt offscreen
  regression tests cover regenerated icons; real desktop validation remains open.
  Moved the icon tile accent below the glyph to avoid overlapping its artwork.
- `skew-shell` package metadata now requires `qt6-svg-plugins`, because Qt loads
  the SVG icon engine as a runtime plugin that shlibdeps cannot detect.
- The bundled layer-shell fallback now compiles with Debian Qt 6.8 and maps the
  wallpaper and panel against the headless compositor. There was no session bus
  or installed wallpaper in that isolated smoke test; graphical validation remains
  open. Packages-client tests cover both available and unavailable PackageKit.
- Verification: `cargo test --workspace` passed, including the headless security
  context test; compositor Clippy passed. PackageKit-enabled Qt build and all
  five CTest suites passed. The fallback plugin built and the PackageKit-absent
  packages-client test passed in isolated build trees.
- GitHub Actions targeted retries: BIOS/Studio run 51644067757 succeeded;
  UEFI recovery run 51643234697 failed at the Btrfs install/rollback step.
  Investigate its logs before drawing a conclusion about root cause.

## Next action

Candidate [run 51621770343](https://github.com/skewlinux/skew/actions/runs/51621770343)
built 0.7.1 for amd64 and arm64 from 5844492. Both runners downloaded the
exact packages through the public mirror. Artifacts expire after seven days.
The original BIOS test lacked ImageMagick. b780f5b switched to Pillow.
91192f7 advances past Gaming before confirming installation.

[Installation results](https://github.com/skewlinux/skew/actions/runs/51634592791)
on the same image confirmed both amd64 installs, installed APT files and
UEFI rollback. Studio mapped successfully. Later checks failed separately.
Check the targeted retries before deciding release readiness.

- [UEFI recovery](https://github.com/skewlinux/skew/actions/runs/51643234697)
  checks grub.cfg as root and logs service diagnostics if a snapshot is missing.
- [BIOS and Studio](https://github.com/skewlinux/skew/actions/runs/51644067757)
  fixes duplicate services declarations in the test project. The corrected
  CLI checks passed locally with the published binary.
- To repeat one job, use `gh workflow run iso.yml --ref main -f candidate_run=51621770343 -f firmware=uefi`
  or choose bios. Leave candidate_run blank for new images.

- Candidate builds use `distro/iso/fetch-packages.sh` with isolated APT settings.
  `distro/iso/packages.sh` selects the exact versions in the repository and
  stages Steam separately on amd64. For unreleased source changes, use
  `sudo distro/packages/build-in-trixie.sh` instead of fetching.
- `distro/iso/build-iso.sh` and `auto/config` select the native architecture.
  amd64 supports BIOS and UEFI. The experimental arm64 configuration uses
  UEFI and omits Chrome and Steam. Its boot and installation remain untested.
- `distro/iso/install-test.py` checks the installed source and key against
  `distro/apt/`. The standalone test VM builder now links /etc/os-release.
- Local checks passed for both configurations, mixed-version package staging,
  signed amd64 downloads from a local mirror copy, session switching with
  stand-ins, and the snapshot menu regeneration race.

## Published packages

Main commits 14aff08 and 392acc3, GitHub Actions runs 13–16, all successful.
The signed mirror at b5b1277 listed all upgrades for amd64 and arm64.
Isolated APT recognized the upgrades and all seven downloads matched their
signed checksums. GitHub runners reached the mirror. Verify
delivery on an installed guest. See [VM update instructions](../docs/BUILDING.md#updating-an-existing-vm).

- skew-apt-config 0.1.1 ships the source and scoped archive key. Existing
  stock VMs need the configuration installed once. The older 0.1.0 enabled
  Debian backports only.
- skew-settingsd 0.7.1 disables Go VCS stamping after the arm64 build of 0.7.0
  failed with Git exit 128. Never reuse a release tag.
- skew-shell 0.7.1 warns about missing APT configuration. Launching a result
  from WinBoat usage history opens WinBoat for app selection. The history
  contains names and counts only. Never execute strings from that file.
- skew-themed 0.7.1 exports ten adaptive icons. Existing GTK settings are
  preserved. Qt parser and updater tests, Rust theme tests, fmt and clippy passed.

## Release checks still open

1. Installed updates using a local
   fixture passed with real polkit and Snapper. Confirm a fresh install sees
   mirror.skewlinux.dev without manual configuration.
2. Review the recovery and Studio retries. A prior QEMU TCG
   install hit Calamares' 10-second Btrfs mount timeout once. Live shutdown
   also sometimes hangs in TCG. Keep the failing screenshots and logs.
3. Check WinBoat, Bazaar and Packages on a real installation. Direct Windows
   app launching remains open. Check icon refresh in cached title bars and
   the dock. Verify Steam switching on a GPU, DRM, hotplug and HiDPI.
4. Test arm64 UEFI boot and installation. Review the mirror with the owner
   before any v1 deploy. Leave the owner-managed site alone.

## Reproduction

See [build instructions](../docs/BUILDING.md), [roadmap](../docs/ROADMAP.md)
and [decisions](../docs/DECISIONS.md). Run from the repository root.

```bash
scripts/iso-config-test.sh
scripts/iso-packages-test.sh
distro/iso/fetch-packages.sh
sudo distro/iso/build-iso.sh
distro/iso/test-iso.sh
sudo distro/iso/install-test.sh --firmware bios --fs ext4
sudo distro/iso/install-test.sh --firmware uefi --fs btrfs --rollback
sudo distro/iso/snapshot-boot-test.py target/install-test/uefi-btrfs/disk.raw --out target/install-test/snapboot
sudo distro/iso/studio-test.py target/install-test/bios-ext4/disk.raw --firmware bios --out target/install-test/studio
```
