#!/usr/bin/env bash
# Inspect live-build arguments and ARM installer choices without root or a chroot.
set -eu
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
printf '%s\n' '#!/bin/sh' 'echo "$@"' >"$work/lb"
chmod +x "$work/lb"
export PATH="$work:$PATH" SKEW_VERSION=test
for arch in amd64 arm64; do
  args=$(SKEW_ARCH=$arch distro/iso/auto/config)
  grep -Fq -- "--architectures $arch --linux-flavours $arch" <<<"$args"
  grep -Fq -- "--image-name skew-linux-test-$arch " <<<"$args"
  loaders=grub-efi
  if [ "$arch" = amd64 ]; then loaders=grub-efi,syslinux; fi
  grep -Fq -- "--bootloaders $loaders " <<<"$args"
done
if SKEW_ARCH=unsupported distro/iso/auto/config 2>/dev/null; then exit 1; fi
version=$(cat distro/iso/VERSION)
grep -Fxq "VERSION_ID=\"$version\"" distro/rootfs/usr/lib/os-release
cp -r distro/rootfs/. "$work/"
installer="$work/usr/share/skew/installer"
mkdir -p "$installer"
for arch in amd64 arm64; do
  cp -r distro/installer/calamares/. "$installer/"
  SKEW_TEST_ROOT="$work" SKEW_ARCH=$arch distro/iso/config/hooks/normal/0150-skew-installer.hook.chroot
  (
    cd "$installer"
    grep -Eq "^    version: +$version$" branding/skew/branding.desc
    grep -q 'id: chromium' modules/skew-browser.conf
    grep -q 'id: none' modules/skew-browser.conf
    if [[ $arch == amd64 ]]; then
      grep -q 'id: chrome$' modules/skew-browser.conf
      grep -q 'packagechooser@gaming' settings.conf
    else
      if grep -qE 'id: chrome$|packagechooser@gaming|packagechooser_gaming' settings.conf modules/skew-{browser,apply}.conf; then exit 1; fi
      grep -q ' none"' modules/skew-apply.conf
    fi
  )
done
echo 'ISO configuration and installer checks passed'
