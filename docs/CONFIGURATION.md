# Configuration

The compositor reads `$XDG_CONFIG_HOME/skew/compositor.toml`
(default `~/.config/skew/compositor.toml`), else `/etc/skew/compositor.toml`,
or the file given with `--config`. Files under the pre-rename `veyra/` directories
are still read (after the `skew/` ones) and a warning asks you to move them. The annotated example with all keys and
defaults is [data/compositor.toml](../data/compositor.toml).

- **Precedence:** defaults < file < command-line flags (`--keymap`, `--modifier`, `--terminal`, `-c`).
- **Validation:** unknown keys, wrong types, out-of-range values, unknown key
  names and unknown commands are errors with the file and key in the message.
- **Live reload:** the file is checked once a second (mtime), or immediately with
  `skew-compositor msg reload-config`. Bindings, gaps, master ratio, keyboard layout
  and repeat apply at once. `layout.default` applies only to empty workspaces, so
  arranged workspaces aren't rearranged under you. `startup` runs only at launch.
- **Scale:** `general.scale` (0.5..=4.0, default 1.0; fractional values such as 1.5
  are allowed) sets the output scale and applies live. Clients get the exact value via
  wp-fractional-scale-v1 and map buffers with wp-viewporter; the integer `wl_output.scale`
  is rounded up. Layouts use logical pixels, so 1280x800 physical at 1.5 is about 853x533 logical.
- **Errors:** if the file is invalid at startup, the compositor runs with defaults;
  on reload, the previous config stays. Either way `msg state` shows `config_error`.

Polling was chosen over inotify: it costs one `stat` per second, needs no extra
dependency, and also handles editors that replace the file and a file created later.

## Theme

Colours, roundness and motion come from one Skew Forma theme file shared by every
Skew component: `$SKEW_THEME`, else `$XDG_CONFIG_HOME/skew/theme.forma.toml`. If it
is missing, the built-in amber theme ([forma/palettes/skew-amber.forma.toml](../forma/palettes/skew-amber.forma.toml))
applies. The file is polled with the config: changes apply live, an invalid file
keeps the previous theme (reported as `theme.error` in `msg state`), and deleting
it restores the default.

The compositor uses the theme for the background and for the frame around tiled
windows (`primary` on the focused window, `outline-variant` on the rest). The border
width is `layout.border_width` in compositor.toml (default 2, 0 turns it off); it is
taken from inside the tile, so gaps look the same with or without a border.

```toml
name = "My theme"
mode = "colors"          # colors (seed) | palette (handcrafted roles) | wallpaper
appearance = "dark"      # dark | light
variant = "tonal-spot"   # tonal-spot | vibrant | expressive | monochrome | fidelity
seed = "#FFB547"
roundness = 1.0          # 0.0 ..= 1.5
motion = "default"       # off | reduced | default | playful
# [palette.dark] / [palette.light]: palette mode only, any subset of roles
```

Text colours that fail WCAG 4.5:1 against their background are adjusted
automatically. Wallpaper mode needs `skew-themed` (planned) to extract the seed.
Tiled windows have rounded corners (the `md` corner token scaled by `roundness`;
0 gives square corners) and a level-1 shadow in the scheme's `shadow` colour; the
window content is clipped to match. Floating windows keep their own client
decorations. When the layout changes, tiled windows glide to their new place on a spring
(`motion`: `off` snaps, `reduced` is quicker and never overshoots, `playful` is
bouncier); new windows fade in and closed windows fade out. Only the position
animates; clients get their final size at once. Switching workspaces slides the
new one in from the side of its number.

Keyboard shortcuts: [KEYBINDINGS.md](KEYBINDINGS.md).
