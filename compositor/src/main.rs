mod config;
mod grabs;
mod handlers;
mod input;
mod ipc;
mod keymap;
mod layout;
mod state;
mod winit;
mod workspace;

use smithay::reexports::{calloop::EventLoop, wayland_server::Display};

use crate::{config::Config, keymap::Keymap, state::Veyra};

const USAGE: &str = "\
usage: veyra-compositor [--keymap veyra|omarchy|hyprland|windows|macos]
                        [--modifier super|alt|ctrl] [--terminal CMD] [-c CMD]...
       veyra-compositor msg <command>

msg commands: state | layout floating|tiling|toggle | workspace N|next|prev|back |
              move-to-workspace N | focus/swap next|prev|left|right|up|down |
              master-ratio DELTA | toggle-floating | close | spawn CMD |
              spawn-terminal | quit
msg reads the socket path from $VEYRA_SOCKET.";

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
    let config = match Config::from_args(args) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("error: {e}\n\n{USAGE}");
            std::process::exit(2);
        }
    };
    if let Err(err) = run(config) {
        eprintln!("veyra-compositor: {err}");
        std::process::exit(1);
    }
}

fn msg(cmd: &str) -> i32 {
    let Some(path) = std::env::var_os("VEYRA_SOCKET") else {
        eprintln!("VEYRA_SOCKET is not set");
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

fn run(config: Config) -> Result<(), Box<dyn std::error::Error>> {
    let filter =
        tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into());
    tracing_subscriber::fmt().with_env_filter(filter).init();

    let mut event_loop: EventLoop<Veyra> = EventLoop::try_new()?;
    let display: Display<Veyra> = Display::new()?;
    let mut keymap = Keymap::preset(config.keymap)?;
    keymap.remap_super(config.modifier);
    tracing::info!(preset = ?config.keymap, bindings = keymap.len(), "keymap loaded");
    let mut state = Veyra::new(&mut event_loop, display, config, keymap);

    winit::init(&mut event_loop, &mut state)?;

    let socket = state.socket_name.to_string_lossy().into_owned();
    let ipc_path = ipc::socket_path(&socket);
    ipc::init(&mut event_loop, &ipc_path)?;
    // Children inherit these, so clients connect here and tools find the socket.
    std::env::set_var("WAYLAND_DISPLAY", &socket);
    std::env::set_var("VEYRA_SOCKET", &ipc_path);
    tracing::info!(wayland = %socket, ipc = %ipc_path.display(), "veyra-compositor ready");

    for cmd in state.config.startup.clone() {
        if let Err(e) = state.spawn(&cmd) {
            tracing::warn!(%e, "startup command failed");
        }
    }

    event_loop.run(None, &mut state, |_| {})?;
    let _ = std::fs::remove_file(&ipc_path);
    Ok(())
}
