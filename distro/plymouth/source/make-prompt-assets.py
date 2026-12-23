#!/usr/bin/env python3
"""Render the unlock prompt's images (Plymouth cannot draw shapes).

field.png: rounded input field, 288x44 at 1x, surface just above the #0E0E10
background with a faint warm-white (#FFF4DF) outline.
dot.png: one typed character, amber #FFB547, 8 px at 1x.
Drawn at 4x and downsampled for clean antialiasing.
Usage: make-prompt-assets.py THEME_DIR   (writes 1x/ and 2x/)
"""
import sys

from PIL import Image, ImageDraw

SS = 4  # supersampling
FIELD_W, FIELD_H, DOT = 288, 44, 8
SURFACE = (28, 27, 31, 255)        # tone above the #0E0E10 background
OUTLINE = (255, 244, 223, 38)      # warm white, ~15 %
AMBER = (255, 181, 71, 255)


def render(w, h, draw_fn, scale):
    big = Image.new("RGBA", (w * scale * SS, h * scale * SS), (0, 0, 0, 0))
    draw_fn(ImageDraw.Draw(big), scale * SS)
    return big.resize((w * scale, h * scale), Image.LANCZOS)


def field(d, k):
    r = FIELD_H * k / 2
    d.rounded_rectangle((0, 0, FIELD_W * k - 1, FIELD_H * k - 1), radius=r, fill=OUTLINE)
    d.rounded_rectangle((k, k, FIELD_W * k - 1 - k, FIELD_H * k - 1 - k), radius=r - k, fill=SURFACE)


def dot(d, k):
    d.ellipse((0, 0, DOT * k - 1, DOT * k - 1), fill=AMBER)


for scale in (1, 2):
    out = f"{sys.argv[1]}/{scale}x"
    render(FIELD_W, FIELD_H, field, scale).save(f"{out}/field.png", optimize=True)
    render(DOT, DOT, dot, scale).save(f"{out}/dot.png", optimize=True)
print("field.png, dot.png written for 1x and 2x")
