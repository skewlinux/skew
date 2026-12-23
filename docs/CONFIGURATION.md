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
- **Errors:** if the file is invalid at startup, the compositor runs with defaults;
  on reload, the previous config stays. Either way `msg state` shows `config_error`.

Polling was chosen over inotify: it costs one `stat` per second, needs no extra
dependency, and also handles editors that replace the file and a file created later.

Keyboard shortcuts: [KEYBINDINGS.md](KEYBINDINGS.md).
