#!/usr/bin/env bash
# Resolve only the versions declared in this checkout, even in a reused build directory.
# Usage: packages.sh amd64|arm64 DEB_DIR [live-build config directory]
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
arch=${1:?architecture required}
debs=${2:?package directory required}
config=${3:-}
case "$arch" in amd64|arm64) ;; *) echo "Unsupported architecture: $arch" >&2; exit 1 ;; esac
while read -r name kind script; do
  case "$name" in ''|'#'*) continue ;; esac
  case "$kind" in any) kind=$arch ;; all) ;; *) echo "Invalid architecture for $name" >&2; exit 1 ;; esac
  # Development ISOs (iso-dev.yml) use packages built from source as
  # VERSION~dev...; the same SKEW_VERSION_SUFFIX must be given here.
  version=$(cat "$root/${script%/*}/VERSION")${SKEW_VERSION_SUFFIX:-}
  deb="$debs/${name}_${version}_${kind}.deb"
  if [[ ! -f $deb || $(dpkg-deb -f "$deb" Package) != "$name" ||
        $(dpkg-deb -f "$deb" Version) != "$version" ||
        $(dpkg-deb -f "$deb" Architecture) != "$kind" ]]; then
    echo "Missing or incorrect package: $deb" >&2
    exit 1
  fi
  printf '%s\n' "${deb##*/}"
  if [[ -n $config ]]; then
    dest="$config/packages.chroot"
    if [[ $name == skew-play ]]; then
      # Steam is optional and available only for x86.
      [[ $arch == amd64 ]] || continue
      dest="$config/includes.chroot/usr/share/skew/installer/debs"
    fi
    install -Dm644 "$deb" "$dest/${deb##*/}"
  fi
done < "$root/.github/packages.tsv"
