//! Private Wayland protocol `skew-shell-v1` between `skew-compositor` and
//! the out-of-process `skew-shell`.
//!
//! Keeps shell chrome completely separate from the compositor (D-004): the
//! compositor broadcasts desktop mode, workspace occupancy, window metadata,
//! and live Forma theme tokens, and receives mode/workspace/window/spawn
//! requests. Overlays (search, system menu) are toggled via `toggle_overlay`.

use smithay::{
    reexports::wayland_server::{
        self, backend::GlobalId, Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New,
        Resource,
    },
    utils::IsAlive,
};

use crate::{
    layout::{DesktopMode, LayoutKind},
    state::Skew,
};

pub mod protocol {
    use super::wayland_server;

    pub mod __interfaces {
        use super::wayland_server::backend as wayland_backend;
        wayland_scanner::generate_interfaces!("../protocols/skew-shell-v1.xml");
    }

    use self::__interfaces::*;
    wayland_scanner::generate_server_code!("../protocols/skew-shell-v1.xml");
}

pub use protocol::zskew_shell_manager_v1::{
    DesktopMode as ProtoDesktopMode, LayoutKind as ProtoLayoutKind, OverlayKind,
    Request as ShellRequest, WindowState as ProtoWindowState, ZskewShellManagerV1,
};

#[derive(Debug, Clone, PartialEq, Eq)]
struct WindowSnap {
    id: u32,
    app_id: String,
    title: String,
    workspace: u32,
    state: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ThemeSnap {
    name: String,
    dark: u32,
    roundness_milli: u32,
    motion: String,
    colors: Vec<(&'static str, String)>,
    wallpaper: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct WorkspaceSnap {
    active: u32,
    occupied_mask: u32,
    layout: u32,
}

#[derive(Default)]
pub struct ShellState {
    clients: Vec<ZskewShellManagerV1>,
    next_window_id: u32,
    window_ids: Vec<(smithay::desktop::Window, u32)>,
    last_mode: Option<u32>,
    last_ws: Option<WorkspaceSnap>,
    last_windows: Vec<WindowSnap>,
    last_theme: Option<ThemeSnap>,
    #[allow(dead_code)]
    global: Option<GlobalId>,
}

impl ShellState {
    pub fn init(dh: &DisplayHandle) -> Self {
        let global = dh.create_global::<Skew, ZskewShellManagerV1, ()>(2, ());
        Self {
            next_window_id: 1,
            global: Some(global),
            ..Self::default()
        }
    }

    pub fn has_clients(&mut self) -> bool {
        self.clients.retain(|c| c.is_alive());
        !self.clients.is_empty()
    }

    pub fn send_toggle_overlay(&mut self, kind: OverlayKind) {
        self.clients.retain(|c| c.is_alive());
        for client in &self.clients {
            client.toggle_overlay(kind as u32);
        }
    }

    fn window_id(&mut self, window: &smithay::desktop::Window) -> u32 {
        if let Some((_, id)) = self.window_ids.iter().find(|(w, _)| w == window) {
            return *id;
        }
        let id = self.next_window_id.max(1);
        self.next_window_id = id.wrapping_add(1).max(1);
        self.window_ids.push((window.clone(), id));
        id
    }

    fn find_window(&self, id: u32) -> Option<smithay::desktop::Window> {
        self.window_ids
            .iter()
            .find(|(w, wid)| *wid == id && w.alive())
            .map(|(w, _)| w.clone())
    }
}

fn proto_mode(mode: DesktopMode) -> u32 {
    match mode {
        DesktopMode::Classic => ProtoDesktopMode::Classic as u32,
        DesktopMode::Modern => ProtoDesktopMode::Modern as u32,
        DesktopMode::Tiling => ProtoDesktopMode::Tiling as u32,
    }
}

fn proto_layout(layout: LayoutKind) -> u32 {
    match layout {
        LayoutKind::Floating => ProtoLayoutKind::Floating as u32,
        LayoutKind::Tiling => ProtoLayoutKind::Tiling as u32,
    }
}

fn current_ws_snap(state: &Skew) -> WorkspaceSnap {
    let mut occupied_mask = 0u32;
    for (i, ws) in state.workspaces.iter().enumerate() {
        if !ws.is_empty() && i < 32 {
            occupied_mask |= 1u32 << i;
        }
    }
    WorkspaceSnap {
        active: (state.active + 1) as u32,
        occupied_mask,
        layout: proto_layout(state.ws().layout),
    }
}

fn current_theme_snap(state: &Skew) -> ThemeSnap {
    let theme = &state.theme.theme;
    let colors = state
        .theme
        .scheme
        .roles()
        .into_iter()
        .map(|(name, color)| (name, color.to_string()))
        .collect();
    let dark = u32::from(state.theme.scheme.surface.luminance() < 0.5);
    ThemeSnap {
        name: theme.name.clone().unwrap_or_else(|| "Skew".into()),
        dark,
        roundness_milli: (theme.roundness.clamp(0.0, 1.5) * 1000.0).round() as u32,
        motion: format!("{:?}", theme.motion).to_lowercase(),
        colors,
        wallpaper: theme.wallpaper.clone().unwrap_or_default(),
    }
}

fn current_windows_snap(state: &mut Skew) -> Vec<WindowSnap> {
    let mut snaps = Vec::new();
    let ws_count = state.workspaces.len();
    for idx in 0..ws_count {
        let windows: Vec<_> = state.workspaces[idx].windows().cloned().collect();
        for w in windows {
            let id = state.shell.window_id(&w);
            let (app_id, title) = w.info();
            let ws = &state.workspaces[idx];
            let mut flags = 0u32;
            if idx == state.active && ws.focused() == Some(&w) {
                flags |= ProtoWindowState::Focused as u32;
            }
            if ws.is_floating(&w) {
                flags |= ProtoWindowState::Floating as u32;
            }
            if ws.is_minimized(&w) {
                flags |= ProtoWindowState::Minimized as u32;
            }
            snaps.push(WindowSnap {
                id,
                app_id,
                title,
                workspace: (idx + 1) as u32,
                state: flags,
            });
        }
    }
    snaps
}

fn send_theme(client: &ZskewShellManagerV1, theme: &ThemeSnap) {
    client.theme_info(
        theme.name.clone(),
        theme.dark,
        theme.roundness_milli,
        theme.motion.clone(),
    );
    for (role, hex) in &theme.colors {
        client.theme_color((*role).to_string(), hex.clone());
    }
    client.theme_wallpaper(theme.wallpaper.clone());
    client.theme_done();
}

fn send_window(client: &ZskewShellManagerV1, w: &WindowSnap) {
    client.window_info(
        w.id,
        w.app_id.clone(),
        w.title.clone(),
        w.workspace,
        state_for(client.version(), w.state),
    );
}

/// `window_state` bits a client of protocol `version` knows about.
fn state_for(version: u32, state: u32) -> u32 {
    if version >= 2 {
        state
    } else {
        state & !(ProtoWindowState::Minimized as u32)
    }
}

fn send_windows_full(client: &ZskewShellManagerV1, windows: &[WindowSnap]) {
    for w in windows {
        send_window(client, w);
    }
    client.windows_done();
}

impl Skew {
    /// Broadcast any changed mode, workspace, window, or theme state to
    /// connected `skew-shell` clients.
    pub fn sync_shell(&mut self) {
        self.shell.window_ids.retain(|(w, _)| w.alive());
        self.shell.clients.retain(|c| c.is_alive());
        if self.shell.clients.is_empty() {
            return;
        }

        let mode = proto_mode(self.mode);
        let ws = current_ws_snap(self);
        let windows = current_windows_snap(self);
        let theme = current_theme_snap(self);

        if self.shell.last_mode != Some(mode) {
            self.shell.last_mode = Some(mode);
            for client in &self.shell.clients {
                client.mode(mode);
            }
        }
        if self.shell.last_ws.as_ref() != Some(&ws) {
            for client in &self.shell.clients {
                client.workspace_state(ws.active, ws.occupied_mask, ws.layout);
            }
            self.shell.last_ws = Some(ws);
        }
        if self.shell.last_windows != windows {
            let removed: Vec<u32> = self
                .shell
                .last_windows
                .iter()
                .filter(|old| !windows.iter().any(|cur| cur.id == old.id))
                .map(|old| old.id)
                .collect();
            let changed: Vec<&WindowSnap> = windows
                .iter()
                .filter(|cur| !self.shell.last_windows.contains(cur))
                .collect();
            for client in &self.shell.clients {
                for &id in &removed {
                    client.window_closed(id);
                }
                for w in &changed {
                    send_window(client, w);
                }
                client.windows_done();
            }
            self.shell.last_windows = windows;
        }
        if self.shell.last_theme.as_ref() != Some(&theme) {
            for client in &self.shell.clients {
                send_theme(client, &theme);
            }
            self.shell.last_theme = Some(theme);
        }
    }

    fn send_shell_snapshot(&mut self, client: &ZskewShellManagerV1) {
        self.shell.window_ids.retain(|(w, _)| w.alive());
        let mode = proto_mode(self.mode);
        let ws = current_ws_snap(self);
        let windows = current_windows_snap(self);
        let theme = current_theme_snap(self);

        client.mode(mode);
        client.workspace_state(ws.active, ws.occupied_mask, ws.layout);
        send_theme(client, &theme);
        send_windows_full(client, &windows);

        self.shell.last_mode = Some(mode);
        self.shell.last_ws = Some(ws);
        self.shell.last_windows = windows;
        self.shell.last_theme = Some(theme);
    }

    fn activate_window_by_id(&mut self, id: u32) {
        let Some(window) = self.shell.find_window(id) else {
            return;
        };
        let Some(ws_idx) = self.workspaces.iter().position(|ws| ws.contains(&window)) else {
            return;
        };
        if ws_idx != self.active {
            self.switch_workspace(ws_idx);
        }
        self.restore_window(&window);
        self.workspaces[ws_idx].focus(&window);
        if self.workspaces[ws_idx].is_floating(&window) {
            self.space.raise_element(&window, true);
        }
        self.apply_layout();
    }

    fn close_window_by_id(&mut self, id: u32) {
        if let Some(window) = self.shell.find_window(id) {
            window.close();
        }
    }
}

use crate::window::WindowExt;

impl GlobalDispatch<ZskewShellManagerV1, ()> for Skew {
    // Sandboxed clients must not see the shell manager (see `security`).
    fn can_view(client: Client, _global_data: &()) -> bool {
        crate::security::is_unrestricted(&client)
    }

    fn bind(
        state: &mut Self,
        _handle: &DisplayHandle,
        _client: &Client,
        resource: New<ZskewShellManagerV1>,
        _global_data: &(),
        data_init: &mut DataInit<'_, Self>,
    ) {
        let manager = data_init.init(resource, ());
        state.shell.clients.push(manager.clone());
        state.send_shell_snapshot(&manager);
    }
}

impl Dispatch<ZskewShellManagerV1, ()> for Skew {
    fn request(
        state: &mut Self,
        _client: &Client,
        resource: &ZskewShellManagerV1,
        request: ShellRequest,
        _data: &(),
        _dhandle: &DisplayHandle,
        _data_init: &mut DataInit<'_, Self>,
    ) {
        match request {
            ShellRequest::Destroy => {
                state.shell.clients.retain(|c| c != resource);
            }
            ShellRequest::SetMode { mode } => {
                let parsed = match mode {
                    0 => Some(DesktopMode::Classic),
                    1 => Some(DesktopMode::Modern),
                    2 => Some(DesktopMode::Tiling),
                    _ => None,
                };
                if let Some(mode) = parsed {
                    state.set_mode(mode);
                } else {
                    tracing::warn!(mode, "skew-shell-v1: ignoring unknown desktop_mode");
                }
            }
            ShellRequest::ActivateWorkspace { index } => {
                if (1..=crate::state::WORKSPACE_COUNT as u32).contains(&index) {
                    state.switch_workspace((index - 1) as usize);
                }
            }
            ShellRequest::SetLayout { layout } => {
                let action_layout = match layout {
                    0 => Some(Some(LayoutKind::Floating)),
                    1 => Some(Some(LayoutKind::Tiling)),
                    2 => Some(None),
                    _ => None,
                };
                if let Some(kind) = action_layout {
                    let _ = state.run(crate::state::Action::SetLayout(kind));
                }
            }
            ShellRequest::ActivateWindow { id } => {
                state.activate_window_by_id(id);
            }
            ShellRequest::CloseWindow { id } => {
                state.close_window_by_id(id);
            }
            ShellRequest::Spawn { command } => {
                let trimmed = command.trim();
                if !trimmed.is_empty() {
                    if let Err(err) = state.spawn(trimmed) {
                        tracing::warn!(%err, cmd = %trimmed, "skew-shell-v1: spawn failed");
                    }
                }
            }
            ShellRequest::QuitSession => {
                state.loop_signal.stop();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_one_clients_never_see_the_minimized_bit() {
        let all = ProtoWindowState::Focused as u32
            | ProtoWindowState::Floating as u32
            | ProtoWindowState::Minimized as u32;
        assert_eq!(state_for(2, all), all);
        assert_eq!(state_for(1, all), all & !4);
    }
}
