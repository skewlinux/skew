//! Output scale and the protocols that let clients use it.
//!
//! The output runs at `general.scale` (fractional allowed). Layout and
//! rendering work in logical coordinates derived from the output scale, so
//! this module only covers what clients see:
//! - wp-fractional-scale-v1 advertises the exact preferred scale,
//! - `wl_surface.preferred_buffer_scale` carries the rounded-up integer scale
//!   (Smithay also sends it as `wl_output.scale`),
//! - wp-viewporter lets clients map buffers of any size onto a surface.

use smithay::{
    delegate_fractional_scale, delegate_viewporter,
    desktop::layer_map_for_output,
    output::Scale,
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    wayland::{
        compositor::{send_surface_state, with_states, SurfaceData},
        fractional_scale::{with_fractional_scale, FractionalScaleHandler},
    },
};

use crate::state::Skew;

impl Skew {
    /// Fractional scale of the output (1.0 before it exists).
    pub fn output_scale(&self) -> f64 {
        self.space
            .outputs()
            .next()
            .map_or(1.0, |o| o.current_scale().fractional_scale())
    }

    /// Set the output scale if it differs, then re-advertise it to clients.
    /// Callers re-arrange windows (`apply_layout`) themselves.
    /// All outputs share `general.scale` (per-output scale comes with M3).
    pub fn set_output_scale(&mut self, scale: f64) {
        let outputs: Vec<_> = self.space.outputs().cloned().collect();
        let mut x = 0;
        for output in outputs {
            if output.current_scale().fractional_scale() != scale {
                output.change_current_state(None, None, Some(Scale::Fractional(scale)), None);
            }
            // Re-pack side by side: logical widths change with the scale.
            if self.space.output_geometry(&output).map(|g| g.loc.x) != Some(x) {
                output.change_current_state(None, None, None, Some((x, 0).into()));
                self.space.map_output(&output, (x, 0));
            }
            x += self.space.output_geometry(&output).map_or(0, |g| g.size.w);
        }
        self.sync_surface_scales();
    }

    /// Send the output's preferred scale to every window and layer surface.
    /// Smithay skips surfaces whose values did not change, so this is cheap
    /// enough to call every frame.
    pub fn sync_surface_scales(&self) {
        let Some(output) = self.space.outputs().next() else {
            return;
        };
        let scale = output.current_scale().fractional_scale();
        let integer = output.current_scale().integer_scale();
        let transform = output.current_transform();
        let mut send = |surface: &WlSurface, data: &SurfaceData| {
            send_surface_state(surface, data, integer, transform);
            with_fractional_scale(data, |f| f.set_preferred_scale(scale));
        };
        for window in self.space.elements() {
            window.with_surfaces(&mut send);
        }
        for output in self.space.outputs() {
            for layer in layer_map_for_output(output).layers() {
                layer.with_surfaces(&mut send);
            }
        }
    }
}

impl FractionalScaleHandler for Skew {
    fn new_fractional_scale(&mut self, surface: WlSurface) {
        let scale = self.output_scale();
        with_states(&surface, |states| {
            with_fractional_scale(states, |f| f.set_preferred_scale(scale));
        });
    }
}

delegate_fractional_scale!(Skew);
delegate_viewporter!(Skew);
