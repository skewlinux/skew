#!/usr/bin/env bash
# Structure test for every package in .github/packages.tsv.
#
# Builds each package with SKEW_PKG_ALLOW_HOST=1 into a temp dir, then checks the
# .deb fields, file list, modes and owners, and runs scripts/check-package-deb.sh.
# This runs on any host, but compiled packages then link against the host's
# libraries: the result proves structure only and must never be published.
# Usage: scripts/packages-test.sh
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd)
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
export SKEW_PKG_ALLOW_HOST=1
HOST_ARCH=$(dpkg --print-architecture)
fails=0
fail() { echo "FAIL: $*"; fails=$((fails + 1)); }

# Files each package must ship (paths relative to the package root).
expected_files() {
  case "$1" in
    skew-compositor) echo usr/bin/skew-compositor ;;
    skew-shell) printf '%s\n' usr/bin/skew-shell usr/bin/skew-control usr/bin/skew-studio usr/bin/skew-packages usr/bin/skew-greeter usr/bin/skew-greeter-session usr/lib/tmpfiles.d/skew-greeter.conf \
      usr/share/applications/skew-packages.desktop \
      usr/share/applications/org.skewlinux.Control.desktop \
      usr/share/applications/skew-studio.desktop usr/lib/skew/skew-get \
      usr/share/polkit-1/actions/org.skewlinux.get.policy ;;
    skew-themed) printf '%s\n' usr/bin/skew-themed \
      usr/share/dbus-1/services/org.skewlinux.Theme1.service \
      usr/share/dbus-1/services/org.freedesktop.impl.portal.desktop.skew.service \
      usr/share/xdg-desktop-portal/portals/skew.portal \
      usr/share/xdg-desktop-portal/skew-portals.conf ;;
    skew-settingsd) printf '%s\n' usr/bin/skew-settingsd \
      usr/share/dbus-1/services/org.skewlinux.Settings1.service ;;
    skew-session) printf '%s\n' usr/bin/skew-session usr/share/wayland-sessions/skew.desktop \
      etc/xdg/skew/foot/foot.ini ;;
    skew-plymouth-theme) echo usr/share/plymouth/themes/skew/skew.plymouth ;;
    skew-wallpapers) echo usr/share/backgrounds/skew/amber-horizon-bird.jpg ;;
    skew-installer) printf '%s\n' usr/bin/skew-install usr/lib/skew/installer/skew-apply \
      usr/share/applications/skew-install.desktop usr/share/skew/installer/branding/skew/stylesheet.qss \
      usr/share/skew/installer/branding/skew/skew-lockup.png ;;
    skew-snapshots) printf '%s\n' usr/sbin/skew-snapshots-setup usr/sbin/skew-rollback \
      etc/grub.d/15_skew_snapshots usr/lib/systemd/system/skew-snapshot-menu.path \
      usr/lib/skew/skew-snapshot-menu-update ;;
    skew-apt-config) printf '%s\n' etc/apt/sources.list.d/skew-backports.sources \
      etc/apt/preferences.d/skew-backports.pref etc/apt/sources.list.d/skew.sources usr/share/keyrings/skew-archive-keyring.asc ;;
    skew-play) printf '%s\n' usr/lib/os-session-select usr/bin/steamos-session-select \
      usr/bin/gamescope-session-plus usr/share/gamescope-session-plus/sessions.d/steam \
      usr/bin/steamos-polkit-helpers/steamos-update ;;
    skew-cli) echo usr/bin/skew ;;
    *) echo "no expectations for $1" >&2; return 1 ;;
  esac
}

# Depends that must be present, beyond "non-empty" (compiled and meta packages).
required_depends() {
  case "$1" in
    skew-shell) echo "qt6-wayland qml6-module-qtquick qml6-module-qtquick-controls qml6-module-qtquick-layouts qml6-module-qtquick-window qml6-module-qtquick-dialogs qml6-module-qt-labs-folderlistmodel" ;;
    skew-compositor) echo "libgl1-mesa-dri xkb-data" ;;
    skew-session) echo "skew-compositor skew-shell skew-themed skew-settingsd" ;;
    *) echo "" ;;
  esac
}

# Packages whose Depends must come from shlibdeps (non-empty).
compiled_packages="skew-compositor skew-shell skew-themed skew-settingsd skew-session"

while read -r name arch script; do
  dir="$ROOT/$(dirname "$script")"
  version=$(cat "$dir/VERSION")
  want_arch=$arch
  [ "$arch" = any ] && want_arch=$HOST_ARCH
  outdir="$WORK/out/$name"
  echo "== $name ($arch) $script"
  # Reproduce the release container where git status exits 128.
  if [ "$name" = skew-settingsd ]; then
    GIT_DIR="$WORK/missing.git" "$ROOT/$script" "$outdir" >/dev/null </dev/null
  else
    "$ROOT/$script" "$outdir" >/dev/null </dev/null
  fi
  deb=$(ls "$outdir"/*.deb)
  "$ROOT/scripts/check-package-deb.sh" "$outdir" "$name" "$version" "$want_arch" \
    || fail "$name: check-package-deb.sh"

  got_pkg=$(dpkg-deb -f "$deb" Package); got_ver=$(dpkg-deb -f "$deb" Version)
  got_arch=$(dpkg-deb -f "$deb" Architecture)
  [ "$got_pkg" = "$name" ] || fail "$name: Package is $got_pkg"
  [ "$got_ver" = "$version" ] || fail "$name: Version is $got_ver, VERSION says $version"
  [ "$got_arch" = "$want_arch" ] || fail "$name: Architecture is $got_arch, want $want_arch"

  listing=$(dpkg-deb -c "$deb")
  # Column 1 mode, 2 owner, 6 path (dpkg-deb -c prints ./-prefixed paths).
  owners_bad=$(awk '$2 != "root/root"' <<< "$listing")
  [ -z "$owners_bad" ] || fail "$name: entries not owned by root:
$owners_bad"
  paths=$(awk '{ print $6 }' <<< "$listing")
  while IFS= read -r rel; do
    grep -qxF "./$rel" <<< "$paths" || fail "$name: missing $rel"
  done < <(expected_files "$name")
  # Modes: directories 755. Program directories (/usr/bin, /usr/sbin,
  # /etc/grub.d, whose scripts GRUB runs) 755. Where helper programs and data
  # sit side by side (/usr/lib, gamescope-session-plus's scripts) 755 or 644.
  # Everything else 644. Symlinks only to absolute system paths.
  while read -r mode _owner _size _date _time path rest; do
    case "$mode" in
      d*) [ "$mode" = drwxr-xr-x ] || fail "$name: $path is $mode" ;;
      -*)
        case "$path" in
          ./usr/bin/* | ./usr/sbin/* | ./etc/grub.d/*) want=-rwxr-xr-x ;;
          ./usr/lib/* | ./usr/share/gamescope-session-plus/*) want='-rwxr-xr-x|-rw-r--r--' ;;
          *) want=-rw-r--r-- ;;
        esac
        case "|$want|" in *"|$mode|"*) ;; *) fail "$name: $path is $mode, want $want" ;; esac ;;
      l*)
        case "$rest" in
          "-> /usr/"*) ;;
          *) fail "$name: symlink $path $rest (want an absolute /usr target)" ;;
        esac ;;
      *) fail "$name: unexpected entry type in $path ($mode)" ;;
    esac
  done <<< "$listing"

  depends=$(dpkg-deb -f "$deb" Depends || true)
  if [[ " $compiled_packages " == *" $name "* ]]; then
    [ -n "$depends" ] || fail "$name: Depends is empty"
  fi
  for dep in $(required_depends "$name"); do
    grep -qw -- "$dep" <<< "$depends" || fail "$name: Depends lacks $dep"
  done
  if [ "$name" = skew-shell ]; then
    # Either LayerShellQt is linked (Depends) or the bundled plugin is installed.
    if ! grep -q 'liblayershellqt6' <<< "$depends" \
       && ! grep -qE '^\./usr/lib/[^/]+/qt6/plugins/wayland-shell-integration/libskew-layer-shell\.so$' <<< "$paths"; then
      fail "skew-shell: neither LayerShellQt nor the bundled layer-shell plugin"
    fi
  fi
  if [ "$name" = skew-installer ]; then
    # Calamares shows the first erase-disk file system whatever the default
    # is; the default must be first or the screen and the install disagree.
    conf="$ROOT/distro/installer/calamares/modules/partition.conf"
    default_fs=$(sed -n 's/^defaultFileSystemType: *"\([a-z0-9]*\)".*/\1/p' "$conf")
    first_fs=$(sed -n 's/^availableFileSystemTypes: *\[ *"\([a-z0-9]*\)".*/\1/p' "$conf")
    [ -n "$default_fs" ] && [ "$default_fs" = "$first_fs" ] \
      || fail "partition.conf: availableFileSystemTypes must start with defaultFileSystemType ($default_fs), starts with ${first_fs:-?}"
    # Every packagechooser step that is shown must reach skew-apply, in the
    # order skew-apply takes its arguments (preset, browser, gaming).
    cal="$ROOT/distro/installer/calamares"
    for id in shortcuts browser gaming; do
      grep -q "^  - packagechooser@$id\$" "$cal/settings.conf" || fail "settings.conf: packagechooser@$id not shown"
    done
    grep -q 'packagechooser_shortcuts]} ${gs\[packagechooser_browser]} ${gs\[packagechooser_gaming]}"' \
      "$cal/modules/skew-apply.conf" || fail "skew-apply.conf: choices not passed as preset, browser, gaming"
    grep -q '/gaming.png$' <<< "$paths" || fail "skew-installer: gaming.png missing"
  fi
  echo "   Depends: ${depends:-(none)}"
done < <(awk 'NF == 3 && $1 !~ /^#/' "$ROOT/.github/packages.tsv")

if [ "$fails" -eq 0 ]; then
  echo "PASS: all packages in .github/packages.tsv"
else
  echo "FAIL: $fails check(s) failed"
  exit 1
fi
