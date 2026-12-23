# Skew Linux branding

The SVGs in `svg/` are the canonical assets, supplied by the project (skew-kit).
Do not edit, redraw or re-export them by hand; everything else here is generated
from them. The glyphs are paths, so no fonts are needed.

| File | What | Use for |
|---|---|---|
| `svg/skew-bird.svg` | The bird, amber `#FFB547`, transparent | App launcher, desktop branding, system info, distribution icon, installer, login/lock screen, boot splash |
| `svg/skew-wordmark.svg` | Lowercase "skew", amber | Wherever the name is shown graphically |
| `svg/skew-lockup.svg` | Bird over warm-white wordmark, for dark backgrounds | Splash screens, onboarding, README |
| `icons/hicolor/*/apps/skew-linux.png` | Bird rasterised at 16–512 px (+ `scalable/` SVG) | freedesktop icon theme; `LOGO=skew-linux` in os-release |
| `png/` | Wordmark 960 px, lockup 640 px (transparent, and `-dark` on `#0E0E10` for light surroundings such as the installer's welcome page) | Places that cannot render SVG |
| `preview/skew-boot.mp4` | Boot animation preview (50 fps, 5 s) | Reference only, never played at boot |

Brand colours: amber `#FFB547` (default accent), background `#0E0E10`, warm white
`#FFF4DF`. The bird's geometry is fixed; its colour may follow the active desktop
theme (docs/DESIGN.md). The boot splash stays amber: it runs before any user theme
is available.

Regenerate rasters (needs `rsvg-convert` from librsvg2-bin):

```bash
for n in 16 22 24 32 48 64 96 128 256 512; do
  rsvg-convert -w $n -h $n branding/svg/skew-bird.svg -o branding/icons/hicolor/${n}x${n}/apps/skew-linux.png
done
rsvg-convert -w 960 branding/svg/skew-wordmark.svg -o branding/png/skew-wordmark-960.png
rsvg-convert -w 640 branding/svg/skew-lockup.svg -o branding/png/skew-lockup-640.png
rsvg-convert -w 640 -b '#0E0E10' branding/svg/skew-lockup.svg -o branding/png/skew-lockup-dark-640.png
```

The boot splash lives in `distro/plymouth/` (see docs/BUILDING.md).
