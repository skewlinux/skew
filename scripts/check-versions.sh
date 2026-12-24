#!/usr/bin/env bash
# Is every package whose files changed since its last release tag on a new
# version? A changed package left on a published version number never reaches
# installed systems: apt sees "same version" and keeps the old build.
#
# For each package in .github/packages.tsv: find its newest <name>-<version>
# tag, diff the package's source paths (below) against it, and compare with
# the VERSION file. Prints one line per package; exits 1 if any changed
# package still carries a released version. With --tags, prints the tags to
# push to release every package whose VERSION has no tag yet.
set -euo pipefail
cd "$(dirname "$0")/.."

# Source paths per package: what ends up in (or decides the contents of) its .deb.
paths() {
  case $1 in
    skew-compositor) echo compositor data/compositor.toml forma Cargo.lock distro/packages/skew-compositor ;;
    skew-shell) echo shell distro/packages/skew-shell ;;
    skew-themed) echo themed forma Cargo.lock distro/packages/skew-themed ;;
    skew-settingsd) echo settingsd distro/packages/skew-settingsd ;;
    skew-apt-config) echo distro/apt distro/packages/skew-apt-config ;;
    skew-session) echo distro/session distro/packages/skew-session ;;
    skew-plymouth-theme) echo distro/plymouth ;;
    skew-wallpapers) echo distro/wallpapers ;;
    skew-installer) echo distro/installer distro/packages/skew-installer ;;
    skew-snapshots) echo distro/snapshots distro/packages/skew-snapshots ;;
    skew-play) echo distro/play distro/packages/skew-play ;;
    skew-cli) echo cli distro/packages/skew-cli ;;
    *) echo "check-versions: no source paths for $1" >&2; exit 2 ;;
  esac
}

mode=${1:-check}
bad=0
while read -r name _arch script; do
  case $name in ''|'#'*) continue ;; esac
  version=$(cat "$(dirname "$script")/VERSION")
  last=$(git tag --list "$name-[0-9]*" --sort=-v:refname | head -1)
  if [ -z "$last" ]; then
    status="never released"
  elif [ "$last" = "$name-$version" ]; then
    # shellcheck disable=SC2046 # word splitting of the path list is intended
    # -I: the dev-version line added to every build script (ISO builds
    # only; a release build's version is unchanged) is not a package change.
    if git diff --quiet -I 'SKEW_VERSION_SUFFIX' -I '^VERSION=\$\(cat "\$HERE/VERSION"\)$' "$last" HEAD -- $(paths "$name"); then
      status="released, unchanged"
    else
      status="CHANGED since $last but VERSION is still $version: bump it"
      bad=1
    fi
  else
    status="new version $version (last released ${last#"$name-"})"
  fi
  if [ "$mode" = --tags ]; then
    case $status in "new version"*|"never released") echo "$name-$version" ;; esac
  else
    printf '%-20s %-8s %s\n' "$name" "$version" "$status"
  fi
done < .github/packages.tsv
[ "$mode" = --tags ] || exit "$bad"
