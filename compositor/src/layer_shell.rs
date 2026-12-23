//! wlr-layer-shell: panels, docks, launchers, notifications, wallpapers.
//!
//! This is how the Qt/QML shell (M5) and third-party bars attach to the
//! desktop. Exclusive zones shrink the work area used by layouts.

use smithay::{
    delegate_layer_shell,
    desktop::{layer_map_for_output, LayerSurface, WindowSurfaceType},
    output::Output,
    reexports::wayland_server::protocol::{wl_output::WlOutput, wl_surface::WlSurface},
    utils::{Logical, Point},
    wayland::{
        compositor::with_states,
        shell::wlr_layer::{
            KeyboardInteractivity, Layer, LayerSurface as WlrLayerSurface, LayerSurfaceData,
            WlrLayerShellHandler, WlrLayerShellState,
        },
    },
};

use crate::{layout::Rect, state::Skew};

impl WlrLayerShellHandler for Skew {
    fn shell_state(&mut self) -> &mut WlrLayerShellState {
        &mut self.layer_shell_state
    }

    fn new_layer_surface(
        &mut self,
        surface: WlrLayerSurface,
        output: Option<WlOutput>,
        _layer: Layer,
        namespace: String,
    ) {
        let output = output
            .as_ref()
            .and_then(Output::from_resource)
            .or_else(|| self.space.outputs().next().cloned());
        let Some(output) = output else {
            surface.send_close();
            return;
        };
        let mut map = layer_map_for_output(&output);
        let result = map.map_layer(&LayerSurface::new(surface, namespace));
        drop(map);
        if let Err(err) = result {
            tracing::warn!(?err, "failed to map layer surface");
        }
    }

    fn layer_destroyed(&mut self, surface: WlrLayerSurface) {
        for output in self.space.outputs() {
            let mut map = layer_map_for_output(output);
            let layer = map
                .layers()
                .find(|l| l.layer_surface() == &surface)
                .cloned();
            if let Some(layer) = layer {
                map.unmap_layer(&layer);
            }
        }
        if self.layer_focus.as_ref() == Some(surface.wl_surface()) {
            self.layer_focus = None;
        }
        // The exclusive zone may have shrunk: give windows the space back.
        self.apply_layout();
    }
}
delegate_layer_shell!(Skew);

impl Skew {
    /// Handle a commit on a layer surface. Returns false if `surface` is not one.
    pub fn layer_commit(&mut self, surface: &WlSurface) -> bool {
        let Some(output) = self
            .space
            .outputs()
            .find(|o| {
                layer_map_for_output(o)
                    .layer_for_surface(surface, WindowSurfaceType::TOPLEVEL)
                    .is_some()
            })
            .cloned()
        else {
            return false;
        };
        let (initial_sent, exclusive_focus) = with_states(surface, |states| {
            let data = states
                .data_map
                .get::<LayerSurfaceData>()
                .map(|d| d.lock().unwrap());
            let initial = data.as_ref().is_some_and(|d| d.initial_configure_sent);
            let cached = *states
                .cached_state
                .get::<smithay::wayland::shell::wlr_layer::LayerSurfaceCachedState>()
                .current();
            let wants_focus = cached.keyboard_interactivity == KeyboardInteractivity::Exclusive
                && matches!(cached.layer, Layer::Top | Layer::Overlay);
            (initial, wants_focus)
        });
        let zone_before = self.work_area();
        {
            let mut map = layer_map_for_output(&output);
            // Arrange before the initial configure so the client's requested size is respected.
            map.arrange();
            if !initial_sent {
                if let Some(layer) = map.layer_for_surface(surface, WindowSurfaceType::TOPLEVEL) {
                    layer.layer_surface().send_configure();
                }
            }
        }
        if exclusive_focus && self.layer_focus.as_ref() != Some(surface) {
            self.layer_focus = Some(surface.clone());
            self.update_focus();
        } else if !exclusive_focus && self.layer_focus.as_ref() == Some(surface) {
            self.layer_focus = None;
            self.update_focus();
        }
        if self.work_area() != zone_before {
            self.apply_layout();
        }
        true
    }

    /// Output area not covered by exclusive zones (panels).
    pub fn layer_work_area(&self, output: &Output) -> Option<Rect> {
        let g = self.space.output_geometry(output)?;
        let zone = layer_map_for_output(output).non_exclusive_zone();
        Some(Rect::new(
            g.loc.x + zone.loc.x,
            g.loc.y + zone.loc.y,
            zone.size.w,
            zone.size.h,
        ))
    }

    /// Layer surface under `pos` on the given layers, topmost first.
    pub fn layer_surface_under(
        &self,
        pos: Point<f64, Logical>,
        layers: &[Layer],
    ) -> Option<(WlSurface, Point<f64, Logical>)> {
        let output = self.space.output_under(pos).next()?;
        let output_loc = self.space.output_geometry(output)?.loc;
        let map = layer_map_for_output(output);
        layers.iter().find_map(|&layer| {
            let surface = map.layer_under(layer, pos - output_loc.to_f64())?;
            let geo = map.layer_geometry(surface)?;
            let origin = geo.loc + output_loc;
            surface
                .surface_under(pos - origin.to_f64(), WindowSurfaceType::ALL)
                .map(|(s, p)| (s, (p + origin).to_f64()))
        })
    }

    /// If `pos` hits an `Overlay` or `Top` layer surface, return that layer's
    /// root surface and its current keyboard interactivity.
    pub fn top_layer_hit(
        &self,
        pos: Point<f64, Logical>,
    ) -> Option<(WlSurface, KeyboardInteractivity)> {
        let output = self.space.output_under(pos).next()?;
        let output_loc = self.space.output_geometry(output)?.loc;
        let map = layer_map_for_output(output);
        [Layer::Overlay, Layer::Top].iter().find_map(|&layer| {
            let surface = map.layer_under(layer, pos - output_loc.to_f64())?;
            let geo = map.layer_geometry(surface)?;
            let origin = geo.loc + output_loc;
            surface.surface_under(pos - origin.to_f64(), WindowSurfaceType::ALL)?;
            let root = surface.wl_surface().clone();
            let interactivity = with_states(&root, |states| {
                states
                    .cached_state
                    .get::<smithay::wayland::shell::wlr_layer::LayerSurfaceCachedState>()
                    .current()
                    .keyboard_interactivity
            });
            Some((root, interactivity))
        })
    }

    /// Returns true if `surface` currently holds `KeyboardInteractivity::Exclusive`.
    pub fn layer_is_exclusive(&self, surface: &WlSurface) -> bool {
        with_states(surface, |states| {
            states
                .cached_state
                .get::<smithay::wayland::shell::wlr_layer::LayerSurfaceCachedState>()
                .current()
                .keyboard_interactivity
                == KeyboardInteractivity::Exclusive
        })
    }
}
