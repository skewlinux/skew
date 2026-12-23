#!/usr/bin/env python3
# Classify one QEMU screendump (PNG) for distro/iso/test-iso.sh.
#
# Prints a single verdict word on stdout: "desktop" when the screen shows the
# Skew desktop, otherwise "not-desktop" (thresholds below, from measurements). Measurements go to stderr so the
# test log shows why. Usage: analyze-screen.py <png>
import sys

from PIL import Image

AMBER = (0xFF, 0xB5, 0x47)  # brand accent, the Skew default

# Measured on the Skew desktop (Amber Horizon wallpaper, Classic panel) at
# 1280x800: amber 0.030, dark 0.43. Plymouth splash: amber 0.008, dark 0.98;
# black screen: dark 1.0; boot menu: dark 0.88. The desktop is the only frame
# with a real share of the brand amber and not mostly dark.
MIN_AMBER = 0.015
MAX_DARK = 0.70


def measure(path):
    img = Image.open(path).convert("RGB")
    small = img.resize((320, 180))
    raw = small.tobytes()  # packed R, G, B bytes
    pixels = [tuple(raw[i:i + 3]) for i in range(0, len(raw), 3)]
    total = len(pixels)
    amber = sum(1 for p in pixels if all(abs(p[i] - AMBER[i]) <= 40 for i in range(3)))
    dark = sum(1 for p in pixels if sum(p) < 90)
    return {"size": img.size, "amber": round(amber / total, 4), "dark": round(dark / total, 4)}


def main():
    stats = measure(sys.argv[1])
    print(stats, file=sys.stderr)
    desktop = stats["amber"] >= MIN_AMBER and stats["dark"] <= MAX_DARK
    print("desktop" if desktop else "not-desktop")


if __name__ == "__main__":
    main()
