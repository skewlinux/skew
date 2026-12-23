#!/usr/bin/env bash
# Regenerate distro/plymouth/skew/{1x,2x} from the canonical SVGs.
# Needs node + @napi-rs/canvas (npm install --no-save @napi-rs/canvas in a
# scratch dir; pass it as NODE_PATH), python3 + Pillow.
# By default only 2x is regenerated: 1x holds the supplied frames verbatim
# (canonical). Re-rendering 1x with another @napi-rs/canvas build differs on
# antialiased edges (~1000 px, <=2% value), so do it (SCALES="1 2") only when
# the animation itself changes. SCALE=1 render.cjs is the supplied renderer.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../../.." && pwd)
WORK=$(mktemp -d); trap 'rm -rf "$WORK"' EXIT
cp "$ROOT/branding/svg/skew-bird.svg" "$ROOT/branding/svg/skew-wordmark.svg" "$HERE/render.cjs" "$WORK/"
for s in ${SCALES:-2}; do
  mkdir -p "$WORK/x$s" "$HERE/../skew/${s}x"
  (cd "$WORK" && SCALE=$s OUT=x$s node render.cjs)
  rm -f "$HERE/../skew/${s}x/"*.png
  python3 "$HERE/split-loop.py" "$WORK/x$s" "$HERE/../skew/${s}x" "$s"
done
