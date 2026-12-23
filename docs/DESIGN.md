# Skew Forma — design language

Forma is Skew's design system. It applies Material You / Material 3 Expressive
ideas (personal dynamic colour, expressive shape and motion) to a desktop, with
macOS-level finish and Hyprland-style fluid window motion. It has to work for
dense developer workflows, not just look good in screenshots.

Status: **M4 done** (`forma` crate + compositor frames/motion); **M5 implemented** (`skew-shell`, 13 `Forma*.qml` components, component gallery, 3 visual polish items pending from screenshot review). Appearance page and `skew-themed` remain M6.

## 1. Identity

Taken from the Skew bird (`branding/svg/skew-bird.svg`, see branding/README.md):
- **Brand colours.** Amber `#FFB547` is the default seed/accent; near-black
  `#0E0E10` and warm white `#FFF4DF` anchor the default dark scheme. These are
  defaults, not a fixed scheme: the whole desktop follows the active theme (§3).
  The bird's geometry never changes; its colour may follow the theme (the boot
  splash stays amber because it runs before any user theme exists).
- **Asymmetric soft geometry.** The bird's three pieces mix tight and generous
  radii. Forma does the same: large radii outside, tight radii inside, and
  occasionally one emphasised corner (active tiles, the focused dock item).
- **Leaning motion.** The bird's forward lean and the slanted wordmark suggest forward motion: transitions
  travel along a direction (workspace slides, dock-directed minimise) instead of
  just fading.

Recognisable without the logo: tonal surfaces carrying the theme's hue (amber by default),
nested corner radii, springy but brief motion, and thin accent borders in tiling.

## 2. Tokens (single source of truth)

All visual values are semantic tokens defined once (`forma/tokens/*.toml`,
M4) and generated into Rust (compositor), a QML singleton (shell/apps), and
exported themes (GTK 3/4 CSS, Qt palette, terminal colours: foot, Alacritty,
kitty, Ghostty). Components never contain literal colours, sizes or durations.

| Group | Examples |
|---|---|
| Colour roles | `surface`, `surface-container-{lowest..highest}`, `on-surface`, `primary`, `on-primary`, `primary-container`, `secondary…`, `tertiary…`, `outline`, `outline-variant`, `error…`, `scrim`, `shadow` |
| Shape | `corner-none/xs(4)/sm(8)/md(12)/lg(16)/xl(24)/full`, scaled by the Roundness setting |
| Spacing | 4px base grid: `space-1`=4 … `space-8`=32; density shifts the scale one step |
| Type | Inter (fallback Geist): `display`, `headline`, `title-{l,m,s}`, `body-{l,m,s}`, `label-{l,m,s}`, `mono` (JetBrains Mono) |
| Elevation | `level0..level5`: tonal tint + shadow pair (ambient + key) |
| Motion | springs (below), plus `duration-instant` for reduced motion |
| Effects | `blur-radius`, `translucency` per surface class; off by default on low-end GPUs |

### Corner hierarchy
Radius depends on the component's level, and nested shapes follow
`inner = outer − padding`, so they never look pinched:
windows `lg`, panels and dock `xl`, cards and menus `md`, buttons and fields
`full` or `sm` by size, chips `sm`, tooltips `xs`. Tiled windows use `md`;
the Roundness slider scales everything from 0 (sharp) to 1.5×.

## 3. Dynamic colour

Pipeline (`skew-themed`, D-011):
1. Quantise the wallpaper (Celebi/Wu) → score candidates → seed colour.
2. Build tonal palettes in HCT; generate light and dark schemes
   (variants: tonal-spot default, vibrant, expressive, monochrome, fidelity).
3. **Colour intensity** slider interpolates chroma from monochrome to expressive.
4. Contrast check: every `on-*`/container pair must meet WCAG 4.5:1 for text
   (3:1 for large text and UI glyphs); tones are adjusted until it does, whatever
   the wallpaper.
5. Publish over D-Bus (`org.skewlinux.Theme1.SchemeChanged`) and write exported theme
   files. Compositor and shell cross-fade old → new scheme over one spring
   (~400 ms, instant under reduced motion).

Personalisation is a core architectural feature (D-015), with three modes that all
feed the same pipeline and produce the same semantic token set:
1. **Custom wallpaper** — seed and palette generated from the user's image (steps 1–5).
2. **Custom colours** — user-picked seed/accent colours, independent of the wallpaper.
3. **Official Skew wallpapers** — each ships a handcrafted palette (`.forma.toml`)
   used as-is; contrast is still checked.
Also: amber default, saved palettes, imported themes (`.forma.toml`), light/dark
variants, game artwork in Gaming mode. Preferences persist in TOML (D-007); previews
render a scheme without applying it; "Restore defaults" returns to amber/dark.
Everything Skew draws consumes the tokens: compositor (borders, shadows,
transparency), shell (panels, dock, launcher, notifications, menus, OSDs, lock
screen), Skew Control and native apps, icons; exported to the terminal (foot),
GTK/Qt/libadwaita and other supported third-party apps. Changes propagate live
over D-Bus without restarting the desktop.

## 4. Motion

- **Springs, not curves.** Parameters are damping ratio and stiffness (or
  response time). Presets:
  `snappy` (ζ 0.9, ~250 ms, default for window ops), `expressive` (ζ 0.75, slight
  overshoot, dock and tiles), `gentle` (ζ 1.0, ~400 ms, colour/scheme changes).
- **Interruptible.** A new target keeps the current position *and velocity*.
- **Compositor-driven.** Window open/close, minimise toward the dock icon, tiling
  rearrangement (windows spring to new rects), workspace slides, and overview all
  live in the compositor, ticked by output presentation feedback. No work when idle.
- **Motion slider:** 0 = off (instant), low = reduced (short fades, no
  overshoot or travel), 1 = default, max = playful (more overshoot). Respects the
  system reduced-motion setting.
- **Immediate feedback:** pressed/hover states respond in the first frame; motion
  is never what tells the user the input was received.

## 5. Components (shared QML library, M5)

Buttons (filled, tonal, outlined, text, icon; expressive shape morph on press),
switches, checkboxes, radio, segmented control, sliders, text fields, menus
(floating, contextual), quick-settings tiles (resizable, customisable),
notification cards (expandable), widgets (resizable), progress (linear, circular,
wavy-expressive), dialogs, tooltips. Every component defines hover, focus (visible
focus ring), pressed, disabled and selected states.

A **component gallery** app (`shell/gallery`) renders each component in all states,
both themes, both densities and min/default/max roundness. It doubles as the
screenshot source for visual regression tests.

## 6. Mode personalities

| | Classic | Modern | Tiling | Gaming |
|---|---|---|---|---|
| Chrome | Floating taskbar, app menu, tray | Centered floating dock, widgets | Minimal floating status bar | Steam gamepad UI (D-008) |
| Decorations | Full titlebar + controls | Slim titlebar | None/minimal, 2px accent border | — |
| Density | Comfortable | Comfortable | Compact | Large |
| Colour | Restrained | Rich dynamic | Accent on borders/bar | From game artwork where possible |
| Motion | Restrained | Expressive, gesture-driven | Fast, snappy rearrangement | Immersive transitions |

## 7. Personalisation (Skew Control → Appearance)

Three primary sliders with live preview: **Colour intensity**, **Roundness**,
**Motion**. Advanced: spring speed/bounce, transparency and blur, panel
position/size, gaps and borders, icon style, fonts, density, widget layouts,
accent colour, per-mode settings. Presets import/export as `.forma.toml`.

## 8. Rules for implementers

- No hardcoded colours, radii, spacing, fonts or durations in components — use tokens.
- Visual config stays separate from logic; everything reacts to theme changes at runtime.
- Avoid: generic web-dashboard look, oversized mobile spacing, heavy glassmorphism,
  gradients, neon, blur on everything.
- Every new component goes into the gallery with all states.
- Performance budget: an idle desktop renders nothing; animations hold refresh
  rate on an integrated GPU; blur and shadows have cheap fallbacks.
