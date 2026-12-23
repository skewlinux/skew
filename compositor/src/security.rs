//! Sandboxed clients (`wp_security_context_manager_v1`).
//!
//! Flatpak and other sandboxes connect their apps through a security
//! context: the sandbox hands the compositor a listening socket, and every
//! client accepted on it is marked as sandboxed. Sandboxed clients get the
//! ordinary desktop globals (compositor, xdg_shell, shm, seat, outputs, data
//! device, ...) but not the privileged ones:
//!
//! - `zskew_shell_manager_v1` (can spawn programs and end the session),
//! - `zwlr_screencopy_manager_v1` (reads the screen),
//! - `zwlr_layer_shell_v1` (panels and overlays belong to the shell),
//! - `wp_security_context_manager_v1` (a sandbox must not open another).
//!
//! Screen capture by a sandboxed app therefore goes through
//! xdg-desktop-portal, which asks the user before it hands out a stream.
//! The XWayland shell global is not restricted: Smithay offers no client
//! filter for it, and it is only used by Xwayland itself.

use std::sync::Arc;

use smithay::{
    reexports::wayland_server::Client,
    wayland::security_context::{
        SecurityContext, SecurityContextHandler, SecurityContextListenerSource,
    },
};

use crate::state::{ClientState, Skew};

/// True unless the client came through a security context. A client without
/// `ClientState` (for example Xwayland's own connection) was never sandboxed.
pub fn is_unrestricted(client: &Client) -> bool {
    client
        .get_data::<ClientState>()
        .is_none_or(|state| state.security_context.is_none())
}

impl SecurityContextHandler for Skew {
    fn context_created(&mut self, source: SecurityContextListenerSource, context: SecurityContext) {
        tracing::info!(
            sandbox_engine = ?context.sandbox_engine,
            app_id = ?context.app_id,
            instance_id = ?context.instance_id,
            "security context created"
        );
        let result = self
            .loop_handle
            .insert_source(source, move |stream, _, state| {
                let client_state = ClientState {
                    security_context: Some(context.clone()),
                    ..Default::default()
                };
                if let Err(err) = state
                    .display_handle
                    .insert_client(stream, Arc::new(client_state))
                {
                    tracing::warn!(?err, "failed to insert sandboxed client");
                }
            });
        if let Err(err) = result {
            tracing::warn!(?err, "failed to listen for sandboxed clients");
        }
    }
}

smithay::delegate_security_context!(Skew);
