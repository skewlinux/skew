# Skew Linux handoff

Updated 2027-01-01. M0–M9 are built. M10 and M11 are partial. v1.0 is not
released. Candidate 0.7.1 is for validation only.

## Merged to main on 2027-01-01

- PR #1: icon export, icon cache refresh, Qt 6.4/6.8 fallback builds.
- PR #2: Btrfs mount bound in the Calamares override (60 s) and the snapshot
  boot test fix. Run 53134417591 passed install and rollback on amd64.
- PR #3: package UI failure recovery (pkexec start failure, stale notice).
- PR #4: skip snapper-boot.service under overlayroot (drop-in in skew-snapshots).
- PR #5: decision records D-030 (Btrfs mount bound) and D-031 (snapper-boot).

Main run 53145831889 passed: both ISO builds and the UEFI install job.
skew-snapshots 0.8.1 is on mirror.skewlinux.dev and tagged skew-snapshots-0.8.1.

## Open draft PRs (do not merge until v1.0 ships)

- PR #6: website v1.0 copy, demo icons from the OS set, sprite fix.
  Reviewed: Review passed at 7e3e626 (comment). Claims "v1.0 is out" and must
  wait for the release page.
- PR #7: glass disc behind the bird on 15 geometry and horizon wallpapers.
  Positions were read by eye. Needs a full-size check on a real display.

## Open items, in order

1. Snapshot-boot journal for grub-common and systemd-remount-fs. Run
   53145831889 passed, but its job log was not checked for these units.
2. Direct Windows app launch (M10). Needs owner approval to start.
3. Skew Control icon: `preferences-desktop` or keep `applications-development`.
4. Real-machine tests: icon refresh in title bars and the dock, clean .deb
   install, WinBoat/Bazaar/Packages on an installed system, Steam on a GPU,
   display hotplug, HiDPI, arm64 boot and install.
5. Website in Firefox and Safari. Chromium is checked.
6. Owner sign-off on the mirror before any v1 deploy. Leave the owner-managed
   site alone.
7. Release day: publish v1.0 and its download page, then merge PR #6.

## Known unknowns

- The original 10-second Calamares mount delay is not explained. The 60-second
  bound is a mitigation. Observed first mounts: 9.73 s, 9.53 s, 8.00 s.
- The three snapshot-boot service failures (grub-common, snapper-boot,
  systemd-remount-fs) were plausibly expected under overlayroot. snapper-boot is
  now skipped there. The other two are not yet triaged.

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
