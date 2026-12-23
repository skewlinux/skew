#!/usr/bin/env bash
# Check that a build produced exactly one .deb matching the release tag.
# Usage: scripts/check-package-deb.sh <dir> <package> <version> <architecture>
set -euo pipefail

[ $# -eq 4 ] || { echo "usage: $0 <dir> <package> <version> <architecture>" >&2; exit 2; }
shopt -s nullglob
debs=("$1"/*.deb)
[ ${#debs[@]} -eq 1 ] || { echo "expected exactly one .deb in $1, found ${#debs[@]}" >&2; exit 1; }

status=0
check() { # field expected
  local got
  got=$(dpkg-deb -f "${debs[0]}" "$1")
  if [ "$got" != "$2" ]; then
    echo "${debs[0]}: $1 is '$got', the release needs '$2'" >&2
    status=1
  fi
}
check Package "$2"
check Version "$3"
check Architecture "$4"
exit $status
