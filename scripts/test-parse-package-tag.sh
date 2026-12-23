#!/usr/bin/env bash
# Tests for scripts/parse-package-tag.sh.
set -uo pipefail
PARSE="$(dirname "$0")/parse-package-tag.sh"
failures=0

accepts() { # tag package version
  local got want
  want=$(printf 'package=%s\nversion=%s' "$2" "$3")
  if got=$("$PARSE" "$1" 2>&1) && [ "$got" = "$want" ]; then
    echo "ok    $1 -> ($2, $3)"
  else
    echo "FAIL  $1: got: $got"; failures=$((failures + 1))
  fi
}

rejects() { # tag
  local got
  if got=$("$PARSE" "$1" 2>/dev/null); then
    echo "FAIL  '$1' accepted: $got"; failures=$((failures + 1))
  else
    echo "ok    '$1' rejected"
  fi
}

accepts skew-code-1.5.2 skew-code 1.5.2
accepts skew-compositor-1.0.1 skew-compositor 1.0.1
accepts skew-plymouth-theme-1.0.0~rc1 skew-plymouth-theme '1.0.0~rc1'
accepts skew-plymouth-theme-1.0.0_rc1 skew-plymouth-theme '1.0.0~rc1'
accepts skew-code-1.5.2+hotfix1 skew-code 1.5.2+hotfix1
rejects foo-1:2.0
rejects noversion
rejects skew-code-
rejects skew-code-v1.5.2
rejects -1.0
rejects Skew-1.0
rejects skew-code-1.0-beta
rejects 'skew-code-1.0 x'
rejects 'skew-code-1.0/x'
rejects $'skew-code-1.0\nx=y'
rejects ''

[ "$failures" -eq 0 ] || { echo "$failures test(s) failed"; exit 1; }
echo "all tag parser tests passed"
