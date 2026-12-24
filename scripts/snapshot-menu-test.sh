#!/usr/bin/env bash
# Regression test for skew-snapshot-menu-update (D-028): a snapshot made
# while update-grub runs must cause another run, so the GRUB menu lists it.
# No root, no GRUB: a stand-in update-grub and a scratch snapshot directory.
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
t=$(mktemp -d); trap 'rm -rf "$t"' EXIT
mkdir -p "$t/snaps/1"
sed 's/sleep 20/sleep 0/' "$here/distro/snapshots/skew-snapshot-menu-update" > "$t/menu-update"
cat > "$t/update-grub" <<STUB
#!/bin/sh
echo run >> "$t/runs"
# The first run sees a new snapshot appear part-way through (the race).
[ "\$(wc -l < "$t/runs")" -eq 1 ] && mkdir -p "$t/snaps/2"
exit 0
STUB
chmod +x "$t/update-grub"
SKEW_SNAPSHOT_DIR=$t/snaps SKEW_UPDATE_GRUB=$t/update-grub sh "$t/menu-update"
runs=$(wc -l < "$t/runs")
[ "$runs" -eq 2 ] || { echo "FAIL: snapshot made during update-grub: $runs run(s), want 2"; exit 1; }
rm "$t/runs"
SKEW_SNAPSHOT_DIR=$t/snaps SKEW_UPDATE_GRUB=$t/update-grub sh "$t/menu-update"
runs=$(wc -l < "$t/runs")
[ "$runs" -eq 1 ] || { echo "FAIL: no change: $runs run(s), want 1"; exit 1; }
echo "PASS: snapshot menu catches snapshots made during update-grub"
