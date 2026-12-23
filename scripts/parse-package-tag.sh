#!/usr/bin/env bash
# Split a package release tag into Debian package name and version.
# Usage: scripts/parse-package-tag.sh <tag>
# Prints "package=<name>" and "version=<version>"; exits 1 on a bad tag.
#
# The version starts after the last "-" that is followed by a digit, so it
# cannot contain "-" (no Debian revisions). Epochs (":") are rejected. Git ref
# names cannot contain "~", so write it as "_" in the tag (1.0.0_rc1 is Debian
# version 1.0.0~rc1).
set -euo pipefail
export LC_ALL=C

fail() { echo "bad package tag '${tag}': $1" >&2; exit 1; }

[ $# -eq 1 ] || { echo "usage: $0 <package>-<version>" >&2; exit 2; }
tag=$1

[[ $tag != *:* ]] || fail "':' is not allowed (no Debian epochs)"
[[ $tag =~ ^(.*)-([0-9].*)$ ]] || fail "no version; expected <package>-<version>"
package=${BASH_REMATCH[1]}
version=${BASH_REMATCH[2]//_/\~}
[[ $package =~ ^[a-z0-9][a-z0-9+.-]+$ ]] || fail "invalid package name '${package}'"
[[ $version =~ ^[0-9][0-9A-Za-z.+~]*$ ]] || fail "invalid version '${version}'"

printf 'package=%s\nversion=%s\n' "$package" "$version"
