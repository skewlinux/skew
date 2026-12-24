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

    /// Apply each output's scale (its displays.toml scale, else `scale`, the
    /// `general.scale` default) and place the outputs: at their saved
    /// positions when every output has one and none overlap, otherwise side
    /// by side, ordered by saved x and then connection order. Then
    /// re-advertise scales to clients. Callers re-arrange windows
    /// (`apply_layout`) themselves.
    pub fn set_output_scale(&mut self, scale: f64) {
        let outputs: Vec<_> = self.space.outputs().cloned().collect();
        let mut placed = Vec::with_capacity(outputs.len());
        for output in outputs {
            let saved = self.displays.get(&output.name());
            let s = saved.and_then(|o| o.scale).unwrap_or(scale);
            if output.current_scale().fractional_scale() != s {
                output.change_current_state(None, None, Some(Scale::Fractional(s)), None);
            }
            let (w, h) = output.current_mode().map_or((0, 0), |m| {
                (
                    (f64::from(m.size.w) / s).round() as i32,
                    (f64::from(m.size.h) / s).round() as i32,
                )
            });
            placed.push((output, saved.and_then(|o| o.position), w, h));
        }
        let exact = placed.iter().all(|p| p.1.is_some())
            && placed.iter().enumerate().all(|(i, a)| {
                placed.iter().skip(i + 1).all(|b| {
                    let ((ax, ay), (bx, by)) = (a.1.unwrap(), b.1.unwrap());
                    ax + a.2 <= bx || bx + b.2 <= ax || ay + a.3 <= by || by + b.3 <= ay
                })
            });
        if !exact {
            placed.sort_by_key(|p| p.1.map_or(i32::MAX, |(x, _)| x));
            let mut x = 0;
            for p in placed.iter_mut() {
                p.1 = Some((x, 0));
                x += p.2;
            }
        }
        for (output, pos, _, _) in placed {
            let pos = pos.expect("placed");
            if self
                .space
                .output_geometry(&output)
                .map(|g| (g.loc.x, g.loc.y))
                != Some(pos)
            {
                output.change_current_state(None, None, None, Some(pos.into()));
                self.space.map_output(&output, pos);
            }
        }
        self.sync_surface_scales();
    }

    /// Send the output's preferred scale to every window and layer surface.
    /// Smithay skips surfaces whose values did not change, so this is cheap
    /// enough to call every frame.
    pub fn sync_surface_scales(&self) {
        let Some(first) = self.space.outputs().next().cloned() else {
            return;
        };
        // Each surface gets the scale of the output it is on (windows spanning
        // two outputs: the first one Smithay reports).
        let send_for = |output: &smithay::output::Output| {
            let scale = output.current_scale().fractional_scale();
            let integer = output.current_scale().integer_scale();
            let transform = output.current_transform();
            move |surface: &WlSurface, data: &SurfaceData| {
                send_surface_state(surface, data, integer, transform);
                with_fractional_scale(data, |f| f.set_preferred_scale(scale));
            }
        };
        for window in self.space.elements() {
            let output = self
                .space
                .outputs_for_element(window)
                .into_iter()
                .next()
                .unwrap_or_else(|| first.clone());
            window.with_surfaces(send_for(&output));
        }
        for output in self.space.outputs() {
            let mut send = send_for(output);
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
