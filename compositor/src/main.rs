mod anim;
mod border;
mod config;
mod cursor;
mod decor;
mod displays;
mod drm;
mod focus;
mod grabs;
mod handlers;
mod headless;
mod icons;
mod input;
mod interactive;
mod ipc;
mod keymap;
mod layer_shell;
mod layout;
mod render;
mod scale;
mod screencopy;
mod security;
mod shaders;
mod skew_shell;
mod state;
mod theme;
mod window;
mod winit;
mod workspace;
mod xwayland;

use smithay::reexports::{calloop::EventLoop, wayland_server::Display};

use std::time::Duration;

use smithay::reexports::calloop::timer::{TimeoutAction, Timer};

use crate::{
    config::{Backend, CliArgs, Config},
    state::Skew,
};

const USAGE: &str = "\
usage: skew-compositor [--config FILE] [--keymap skew|omarchy|hyprland|windows|macos]
                        [--mode classic|modern|tiling] [--modifier super|alt|ctrl]
                        [--terminal CMD] [-c CMD]...
                        [--backend winit|headless|drm] [--output WxH]...  (--output: headless only)
       skew-compositor msg <command>

msg commands: state | mode classic|modern|tiling | layout floating|tiling|toggle |
              workspace N|next|prev|back | move-to-workspace N |
              focus/swap next|prev|left|right|up|down | master-ratio DELTA |
              toggle-floating | toggle-maximize | close | spawn CMD | spawn-terminal | spawn-browser |
              spawn-launcher | system-menu | toggle-search | reload-config | quit
msg reads the socket path from $SKEW_SOCKET.";

fn main() {
    let mut args = std::env::args().skip(1).peekable();
    if matches!(args.peek().map(String::as_str), Some("-h" | "--help")) {
        println!("{USAGE}");
        return;
    }
    if args.peek().map(String::as_str) == Some("msg") {
        let cmd = args.skip(1).collect::<Vec<_>>().join(" ");
        std::process::exit(msg(&cmd));
    }
    let cli = match CliArgs::parse(args) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("error: {e}\n\n{USAGE}");
            std::process::exit(2);
        }
    };
    if let Err(err) = run(cli) {
        eprintln!("skew-compositor: {err}");
        std::process::exit(1);
    }
}

fn msg(cmd: &str) -> i32 {
    // VEYRA_SOCKET: pre-rename variable, still honoured for old scripts.
    let Some(path) = std::env::var_os("SKEW_SOCKET").or_else(|| std::env::var_os("VEYRA_SOCKET"))
    else {
        eprintln!("SKEW_SOCKET is not set");
        return 2;
    };
    match ipc::send(&path.into(), cmd) {
        Ok(reply) => {
            print!("{reply}");
            if reply.contains("\"ok\":true") {
                0
            } else {
                1
            }
        }
        Err(e) => {
            eprintln!("ipc error: {e}");
            1
        }
    }
}

fn run(cli: CliArgs) -> Result<(), Box<dyn std::error::Error>> {
    let filter =
        tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into());
    tracing_subscriber::fmt().with_env_filter(filter).init();

    let mut event_loop: EventLoop<Skew> = EventLoop::try_new()?;
    let display: Display<Skew> = Display::new()?;
    // A broken config file must not lock the user out: fall back to
    // defaults + flags, and report the error over IPC/logs.
    let (config, config_error) = match config::load(&cli) {
        Ok(c) => (c, None),
        Err(e) => {
            tracing::error!(error = %e, "invalid config; using defaults");
            let fallback = config::resolve(None, None, &cli).unwrap_or_else(|_| Config::default());
            (fallback, Some(e))
        }
    };
    let keymap = config.build_keymap()?;
    tracing::info!(path = ?config.path, preset = ?config.keymap, bindings = keymap.len(), "config loaded");
    let mut state = Skew::new(&mut event_loop, display, cli, config, keymap, config_error);

    // Live reload: poll the file's mtime once a second. Polling (not inotify)
    // also catches editors that replace the file and a config created later.
    event_loop.handle().insert_source(
        Timer::from_duration(Duration::from_secs(1)),
        |_, _, state| {
            state.poll_config();
            state.poll_theme();
            TimeoutAction::ToDuration(Duration::from_secs(1))
        },
    )?;

    let backend = if state.cli.backend_given {
        state.cli.backend
    } else if std::env::var_os("WAYLAND_DISPLAY").is_some() || std::env::var_os("DISPLAY").is_some()
    {
        Backend::Winit
    } else {
        Backend::Drm
    };
    tracing::info!(?backend, "backend");
    match backend {
        Backend::Winit => winit::init(&mut event_loop, &mut state)?,
        Backend::Drm => drm::init(&mut event_loop, &mut state)?,
        Backend::Headless => {
            let outputs = state.cli.outputs.clone();
            headless::init(&mut event_loop, &mut state, &outputs)?
        }
    }

    if state.config.xwayland {
        state.start_xwayland();
    }

    let socket = state.socket_name.to_string_lossy().into_owned();
    let ipc_path = ipc::socket_path(&socket);
    ipc::init(&mut event_loop, &ipc_path)?;
    // Children inherit these, so clients connect here and tools find the socket.
    std::env::set_var("WAYLAND_DISPLAY", &socket);
    std::env::set_var("SKEW_SOCKET", &ipc_path);
    tracing::info!(wayland = %socket, ipc = %ipc_path.display(), "skew-compositor ready");

    for cmd in state.config.startup.clone() {
        if let Err(e) = state.spawn(&cmd) {
            tracing::warn!(%e, "startup command failed");
        }
    }

    event_loop.run(None, &mut state, |_| {})?;
    let _ = std::fs::remove_file(&ipc_path);
    Ok(())
}
