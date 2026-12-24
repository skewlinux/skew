# Skew Linux handoff

Updated 2026-12-24. M0–M9 are built. M10 and M11 are partial. The first
public ISO will be v1.0. Candidate 0.7.1 is for validation only.

## Next action

Run **Build and test Skew ISO candidates** on the revision containing
`.github/workflows/iso.yml`. It requires the public mirror to serve signed
metadata and release files. Check both architecture builds and both amd64
install jobs before choosing an image. An uploaded artifact alone does not
establish a passing install. No new ISO was built in the local workspace.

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
signed checksums. The cloud proxy refused the live mirror connection. Verify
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

1. Recheck the new image in QEMU. Previous images passed BIOS/ext4 (22 checks)
   and UEFI/Btrfs with rollback (35 checks). Installed updates using a local
   fixture passed with real polkit and Snapper. Confirm a fresh install sees
   mirror.skewlinux.dev without manual configuration.
2. Run GRUB snapshot boot and Studio on an installed disk. A prior QEMU TCG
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
