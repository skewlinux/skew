#!/usr/bin/env python3
"""Arrange rendered frames into the theme's asset layout and verify it.

Input: a directory of f0..f169.png (640x448 * scale). Output dir receives
f0..f89 (intro, copied byte-for-byte), base.png (frame 90 without the dots)
and l0..l79 (the dots strip of frames 90..169). Exits non-zero unless
base + strip reproduces every loop frame exactly.
Usage: split-loop.py FRAMES_DIR OUT_DIR SCALE
"""
import shutil
import sys

from PIL import Image, ImageChops

STRIP = (296, 354, 344, 374)  # dots region at 1x; must match skew.script STRIP_X/Y

src, out, scale = sys.argv[1], sys.argv[2], int(sys.argv[3])
box = tuple(v * scale for v in STRIP)
for i in range(90):
    shutil.copyfile(f"{src}/f{i}.png", f"{out}/f{i}.png")
base = Image.open(f"{src}/f90.png").convert("RGBA")
base.paste(Image.new("RGBA", (box[2] - box[0], box[3] - box[1])), box[:2])
base.save(f"{out}/base.png", optimize=True)
for k in range(80):
    frame = Image.open(f"{src}/f{90 + k}.png").convert("RGBA")
    strip = frame.crop(box)
    strip.save(f"{out}/l{k}.png", optimize=True)
    rebuilt = base.copy()
    rebuilt.alpha_composite(strip, box[:2])
    if ImageChops.difference(rebuilt, frame).getbbox() is not None:
        sys.exit(f"loop frame {90 + k} is not reproduced by base + strip: dots left the strip?")
print(f"{out}: 90 intro frames, base + 80 loop strips verified")
