#!/usr/bin/env bash
# Exercise staging without root, a network connection or a compiler.
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/debs" "$work/pkg/DEBIAN"
chmod 755 "$work/pkg" "$work/pkg/DEBIAN"
fixture() {
  cat >"$work/pkg/DEBIAN/control" <<CONTROL
Package: $1
Version: $2
Architecture: $3
Maintainer: Test <test@example.invalid>
Description: ISO staging test
CONTROL
  dpkg-deb --build --root-owner-group "$work/pkg" "$work/debs/${1}_${2}_${3}.deb" >/dev/null
}
while read -r name kind script; do
  case "$name" in ''|'#'*) continue ;; esac
  version=$(cat "${script%/*}/VERSION")
  if [[ $kind == any ]]; then
    fixture "$name" "$version" amd64
    fixture "$name" "$version" arm64
  else
    fixture "$name" "$version" all
  fi
done <.github/packages.tsv
fixture skew-apt-config 0.1.0 all
fixture skew-unlisted 1.0 all
for arch in amd64 arm64; do
  stage="$work/$arch"
  distro/iso/packages.sh "$arch" "$work/debs" "$stage" >"$work/manifest"
  live="$stage/packages.chroot"
  test -f "$live/skew-cli_$(cat distro/packages/skew-cli/VERSION)_$arch.deb"
  test -f "$live/skew-apt-config_$(cat distro/packages/skew-apt-config/VERSION)_all.deb"
  test ! -e "$live/skew-apt-config_0.1.0_all.deb"
  test ! -e "$live/skew-unlisted_1.0_all.deb"
  play="skew-play_$(cat distro/packages/skew-play/VERSION)_all.deb"
  test ! -e "$live/$play"
  optional="$stage/includes.chroot/usr/share/skew/installer/debs/$play"
  if [[ $arch == amd64 ]]; then test -f "$optional"; else test ! -e "$optional"; fi
done
# Neither a stale version nor a renamed ARM package may satisfy an amd64 build.
shell="skew-shell_$(cat distro/packages/skew-shell/VERSION)"
cp "$work/debs/${shell}_arm64.deb" "$work/debs/${shell}_amd64.deb"
if distro/iso/packages.sh amd64 "$work/debs" >/dev/null 2>&1; then exit 1; fi
echo 'ISO package staging checks passed'
