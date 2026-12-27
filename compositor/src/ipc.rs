//! Line-based control socket (development / scripting interface).
//!
//! One request per connection: the client writes a single command line and
//! reads one JSON line back. This is what the nested smoke test drives.
//! The long-term desktop IPC is D-Bus (docs/ARCHITECTURE.md); this socket
//! stays as a low-level debug channel, similar to swaymsg/niri msg.

use std::{
    io::{BufRead, BufReader, Write},
    os::unix::net::{UnixListener, UnixStream},
    path::PathBuf,
    time::Duration,
};

use serde::Serialize;
use serde_json::json;
use smithay::reexports::calloop::{generic::Generic, EventLoop, Interest, Mode, PostAction};

use crate::{
    layout::{Direction, LayoutKind, Rect},
    state::{rect_of, Action, Skew},
    window::WindowExt,
};

pub fn socket_path(wayland_socket: &str) -> PathBuf {
    let dir = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    dir.join(format!("skew-{wayland_socket}.sock"))
}

pub fn init(event_loop: &mut EventLoop<Skew>, path: &PathBuf) -> std::io::Result<()> {
    let _ = std::fs::remove_file(path);
    let listener = UnixListener::bind(path)?;
    listener.set_nonblocking(true)?;
    event_loop
        .handle()
        .insert_source(
            Generic::new(listener, Interest::READ, Mode::Level),
            |_, listener, state| {
                while let Ok((stream, _)) = listener.accept() {
                    if let Err(err) = handle_client(state, stream) {
                        tracing::warn!(%err, "ipc client error");
                    }
                }
                Ok(PostAction::Continue)
            },
        )
        .map_err(|e| std::io::Error::other(e.to_string()))?;
    Ok(())
}

fn handle_client(state: &mut Skew, stream: UnixStream) -> std::io::Result<()> {
    // Bounded blocking read: a stuck client cannot stall the compositor for long.
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(Duration::from_millis(500)))?;
    let mut line = String::new();
    BufReader::new(&stream).read_line(&mut line)?;
    let reply = match parse_command(line.trim()) {
        Ok(Command::State) => serde_json::to_value(snapshot(state)).expect("serializable"),
        Ok(Command::Outputs) => crate::drm::outputs_json(state),
        Ok(Command::Displays(op)) => {
            let r = match op {
                DisplaysOp::Try(json) => state.displays_try(&json),
                DisplaysOp::Keep => state.displays_keep(),
                DisplaysOp::Revert => state.displays_revert(),
            };
            match r {
                Ok(()) => json!({ "ok": true }),
                Err(e) => json!({ "ok": false, "error": e }),
            }
        }
        Ok(Command::Action(a)) => match state.run(a) {
            Ok(()) => json!({ "ok": true }),
            Err(e) => json!({ "ok": false, "error": e }),
        },
        Err(e) => json!({ "ok": false, "error": e }),
    };
    let mut w = &stream;
    writeln!(w, "{reply}")
}

#[derive(Debug, PartialEq)]
pub enum Command {
    State,
    /// Connected monitors and their modes (Displays page).
    Outputs,
    Displays(DisplaysOp),
    Action(Action),
}

#[derive(Debug, PartialEq)]
pub enum DisplaysOp {
    /// Apply a JSON change on trial (see `displays::parse_request`).
    Try(String),
    Keep,
    Revert,
}

pub fn parse_command(line: &str) -> Result<Command, String> {
    let (cmd, arg) = line
        .split_once(' ')
        .map(|(c, a)| (c, a.trim()))
        .unwrap_or((line, ""));
    let num = || {
        arg.parse::<usize>()
            .map_err(|_| format!("'{cmd}' needs a number"))
    };
    Ok(Command::Action(match cmd {
        "state" => return Ok(Command::State),
        "outputs" => return Ok(Command::Outputs),
        "displays-try" => return Ok(Command::Displays(DisplaysOp::Try(arg.to_string()))),
        "displays-keep" => return Ok(Command::Displays(DisplaysOp::Keep)),
        "displays-revert" => return Ok(Command::Displays(DisplaysOp::Revert)),
        "layout" => match arg {
            "toggle" => Action::SetLayout(None),
            other => Action::SetLayout(Some(
                LayoutKind::parse(other).ok_or("layout must be floating|tiling|toggle")?,
            )),
        },
        "mode" => Action::SetMode(
            crate::layout::DesktopMode::parse(arg).ok_or("mode must be classic|modern|tiling")?,
        ),
        "workspace" => match arg {
            "next" => Action::WorkspaceRelative(1),
            "prev" => Action::WorkspaceRelative(-1),
            "back" => Action::WorkspaceBack,
            _ => Action::Workspace(num()?),
        },
        "move-to-workspace" => Action::MoveToWorkspace(num()?),
        "focus" => match arg {
            "next" => Action::FocusStep(1),
            "prev" => Action::FocusStep(-1),
            d => Action::FocusDir(
                Direction::parse(d).ok_or("focus must be next|prev|left|right|up|down")?,
            ),
        },
        "swap" => match arg {
            "next" => Action::SwapStep(1),
            "prev" => Action::SwapStep(-1),
            d => Action::SwapDir(
                Direction::parse(d).ok_or("swap must be next|prev|left|right|up|down")?,
            ),
        },
        // master-ratio: the name from the master/stack layout, kept for
        // old configs and scripts.
        "split-ratio" | "master-ratio" => Action::SplitRatio(
            arg.parse::<f32>()
                .ok()
                .filter(|v| v.is_finite() && v.abs() <= 0.5)
                .ok_or("split-ratio needs a delta between -0.5 and 0.5")?,
        ),
        "spawn-terminal" => Action::SpawnTerminal,
        "spawn-browser" => Action::SpawnBrowser,
        "spawn-launcher" => Action::SpawnLauncher,
        "toggle-search" => Action::ToggleSearch,
        "system-menu" | "toggle-system-menu" => Action::ToggleSystemMenu,
        "reload-config" => Action::ReloadConfig,
        "toggle-floating" => Action::ToggleFloating,
        "toggle-maximize" => Action::ToggleMaximize,
        "close" => Action::Close,
        "spawn" if !arg.is_empty() => Action::Spawn(arg.to_string()),
        "quit" => Action::Quit,
        _ => return Err(format!("unknown command '{line}'")),
    }))
}

#[derive(Serialize)]
struct WindowInfo {
    app_id: String,
    title: String,
    /// True for Xwayland (X11) windows.
    x11: bool,
    focused: bool,
    floating: bool,
    minimized: bool,
    /// Rect the layout asked for (active workspace only).
    target: Option<Rect>,
    /// Geometry the client actually committed, as mapped (active workspace only).
    actual: Option<Rect>,
    /// Stacking position, 0 = bottom (active workspace only).
    stack: Option<usize>,
}

#[derive(Serialize)]
struct WorkspaceInfo {
    /// Output showing this workspace (none if hidden).
    output: Option<String>,
    index: usize,
    layout: LayoutKind,
    windows: Vec<WindowInfo>,
}

#[derive(Serialize)]
struct Snapshot {
    ok: bool,
    mode: crate::layout::DesktopMode,
    shell_connected: bool,
    active_workspace: usize,
    config_path: Option<String>,
    config_error: Option<String>,
    keymap: String,
    bindings: usize,
    output: Option<Rect>,
    /// Output scale factor (general.scale); `output` is in logical pixels.
    output_scale: f64,
    /// Every output (logical geometry), left to right; windows use the first.
    outputs: Vec<OutputInfo>,
    /// Layer-shell surfaces (panels, launchers) per output name.
    layers: Vec<LayerInfo>,
    workspaces: Vec<WorkspaceInfo>,
    theme: ThemeInfo,
}

#[derive(Serialize)]
struct ThemeInfo {
    name: Option<String>,
    error: Option<String>,
    roundness: f64,
    motion: String,
    wallpaper: Option<String>,
    /// Every colour role as token name → #RRGGBB.
    colors: std::collections::BTreeMap<&'static str, String>,
}

#[derive(Serialize)]
struct OutputInfo {
    name: String,
    geometry: Option<Rect>,
    scale: f64,
}

#[derive(Serialize)]
struct LayerInfo {
    output: String,
    namespace: String,
}

fn snapshot(state: &mut Skew) -> Snapshot {
    let workspaces = state
        .workspaces
        .iter()
        .enumerate()
        .filter(|(i, ws)| !ws.is_empty() || state.is_visible(*i))
        .map(|(i, ws)| WorkspaceInfo {
            index: i + 1,
            layout: ws.layout,
            output: state.output_of_workspace(i).map(|o| o.name()),
            windows: ws
                .windows()
                .map(|w| {
                    let (app_id, title) = w.info();
                    let x11 = w.x11_surface().is_some();
                    // Geometry is known for every workspace shown on an output.
                    let active = state.is_visible(i);
                    WindowInfo {
                        app_id,
                        title,
                        x11,
                        focused: ws.focused() == Some(w),
                        floating: ws.is_floating(w),
                        minimized: ws.is_minimized(w),
                        target: active
                            .then(|| state.targets.iter().find(|(t, _)| t == w).map(|t| t.1))
                            .flatten(),
                        actual: active
                            .then(|| state.space.element_geometry(w).map(rect_of))
                            .flatten(),
                        stack: active
                            .then(|| state.space.elements().position(|e| e == w))
                            .flatten(),
                    }
                })
                .collect(),
        })
        .collect();
    let shell_connected = state.shell.has_clients();
    Snapshot {
        ok: true,
        mode: state.mode,
        shell_connected,
        active_workspace: state.active + 1,
        config_path: state.config.path.as_ref().map(|p| p.display().to_string()),
        config_error: state.config_error.clone(),
        keymap: format!("{:?}", state.config.keymap).to_lowercase(),
        bindings: state.keymap.len(),
        output: state.work_area(),
        output_scale: state.output_scale(),
        theme: ThemeInfo {
            name: state.theme.theme.name.clone(),
            error: state.theme.error.clone(),
            roundness: state.theme.theme.roundness,
            motion: format!("{:?}", state.theme.theme.motion).to_lowercase(),
            wallpaper: state.theme.theme.wallpaper.clone(),
            colors: state
                .theme
                .scheme
                .roles()
                .into_iter()
                .map(|(n, c)| (n, c.to_string()))
                .collect(),
        },
        outputs: state
            .space
            .outputs()
            .map(|o| OutputInfo {
                name: o.name(),
                geometry: state.space.output_geometry(o).map(rect_of),
                scale: o.current_scale().fractional_scale(),
            })
            .collect(),
        layers: state
            .space
            .outputs()
            .flat_map(|o| {
                smithay::desktop::layer_map_for_output(o)
                    .layers()
                    .map(|l| LayerInfo {
                        output: o.name(),
                        namespace: l.namespace().to_owned(),
                    })
                    .collect::<Vec<_>>()
            })
            .collect(),
        workspaces,
    }
}

/// Client side: send one command and print the reply.
pub fn send(path: &PathBuf, command: &str) -> std::io::Result<String> {
    let stream = UnixStream::connect(path)?;
    let mut w = &stream;
    writeln!(w, "{command}")?;
    let mut reply = String::new();
    BufReader::new(&stream).read_line(&mut reply)?;
    Ok(reply)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_commands() {
        assert_eq!(parse_command("state"), Ok(Command::State));
        assert_eq!(
            parse_command("layout tiling"),
            Ok(Command::Action(Action::SetLayout(Some(LayoutKind::Tiling))))
        );
        assert_eq!(
            parse_command("layout toggle"),
            Ok(Command::Action(Action::SetLayout(None)))
        );
        assert_eq!(
            parse_command("workspace 2"),
            Ok(Command::Action(Action::Workspace(2)))
        );
        assert_eq!(
            parse_command("spawn foot -e sh"),
            Ok(Command::Action(Action::Spawn("foot -e sh".into())))
        );
        assert_eq!(
            parse_command("mode modern"),
            Ok(Command::Action(Action::SetMode(
                crate::layout::DesktopMode::Modern
            )))
        );
        assert_eq!(
            parse_command("system-menu"),
            Ok(Command::Action(Action::ToggleSystemMenu))
        );
        assert_eq!(
            parse_command("toggle-search"),
            Ok(Command::Action(Action::ToggleSearch))
        );
        assert_eq!(
            parse_command("toggle-maximize"),
            Ok(Command::Action(Action::ToggleMaximize))
        );
    }

    #[test]
    fn workspace_ten_parses() {
        assert_eq!(
            parse_command("workspace 10"),
            Ok(Command::Action(Action::Workspace(10)))
        );
        assert_eq!(
            parse_command("move-to-workspace 10"),
            Ok(Command::Action(Action::MoveToWorkspace(10)))
        );
    }

    #[test]
    fn rejects_invalid() {
        assert!(parse_command("layout spiral").is_err());
        assert!(parse_command("mode gaming").is_err());
        assert!(parse_command("workspace x").is_err());
        assert!(parse_command("spawn").is_err());
        assert!(parse_command("master-ratio NaN").is_err());
        assert!(parse_command("focus sideways").is_err());
        assert!(parse_command("").is_err());
    }
}
