//! Headless backend: no renderer, no input devices, any number of virtual
//! outputs placed side by side. It lets CI and tests run the compositor
//! without a GPU or an X/Wayland host, and lets clients see several outputs
//! (panels per output, xdg-output positions). Windows are still laid out on
//! the first output only: per-output workspaces arrive with DRM/KMS in M3.

use std::time::Duration;

use smithay::{
    desktop::layer_map_for_output,
    output::{Mode, Output, PhysicalProperties, Scale, Subpixel},
    reexports::calloop::{
        timer::{TimeoutAction, Timer},
        EventLoop,
    },
    utils::Transform,
};

use crate::state::Skew;

/// Frame-callback period, standing in for vsync (60 Hz).
const FRAME: Duration = Duration::from_micros(16_667);
const DEFAULT_OUTPUT: (i32, i32) = (1920, 1080);

pub fn init(
    event_loop: &mut EventLoop<Skew>,
    state: &mut Skew,
    sizes: &[(i32, i32)],
) -> Result<(), Box<dyn std::error::Error>> {
    let sizes = if sizes.is_empty() {
        &[DEFAULT_OUTPUT][..]
    } else {
        sizes
    };
    let scale = state.config.scale;
    let mut x = 0;
    for (i, &(w, h)) in sizes.iter().enumerate() {
        let output = Output::new(
            format!("HEADLESS-{}", i + 1),
            PhysicalProperties {
                size: (0, 0).into(),
                subpixel: Subpixel::Unknown,
                make: "Skew".into(),
                model: "Headless".into(),
            },
        );
        let mode = Mode {
            size: (w, h).into(),
            refresh: 60_000,
        };
        output.create_global::<Skew>(&state.display_handle);
        output.change_current_state(
            Some(mode),
            Some(Transform::Normal),
            Some(Scale::Fractional(scale)),
            Some((x, 0).into()),
        );
        output.set_preferred(mode);
        state.space.map_output(&output, (x, 0));
        // Outputs touch edge to edge in logical space.
        x += (f64::from(w) / scale).floor() as i32;
        tracing::info!(name = %output.name(), w, h, "headless output");
    }
    state.apply_layout();

    event_loop
        .handle()
        .insert_source(Timer::from_duration(FRAME), |_, _, state| {
            state.headless_frame();
            TimeoutAction::ToDuration(FRAME)
        })?;
    Ok(())
}

impl Skew {
    /// One "frame" without drawing: tell clients they may draw again, then
    /// do the per-frame bookkeeping the winit redraw also does.
    fn headless_frame(&mut self) {
        self.tick_animations();
        let elapsed = self.start_time.elapsed();
        let outputs: Vec<Output> = self.space.outputs().cloned().collect();
        for output in &outputs {
            for window in self.space.elements() {
                if self.space.outputs_for_element(window).contains(output) {
                    window.send_frame(output, elapsed, Some(Duration::ZERO), |_, _| {
                        Some(output.clone())
                    });
                }
            }
            for layer in layer_map_for_output(output).layers() {
                layer.send_frame(output, elapsed, Some(Duration::ZERO), |_, _| {
                    Some(output.clone())
                });
            }
        }
        if let Some(output) = outputs.first() {
            self.cursor.send_frames(output, elapsed);
        }
        self.space.refresh();
        self.sync_surface_scales();
        self.popups.cleanup();
        let _ = self.display_handle.flush_clients();
    }
}
