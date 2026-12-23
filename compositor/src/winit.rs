//! Nested backend: runs the compositor as a window inside an existing
//! Wayland or X11 session. A DRM/KMS backend for real hardware is M3.

use std::time::Duration;

use smithay::{
    backend::{
        renderer::{damage::OutputDamageTracker, gles::GlesRenderer},
        winit::{self, WinitEvent},
    },
    output::{Mode, Output, PhysicalProperties, Scale, Subpixel},
    reexports::{
        calloop::EventLoop,
        winit::{dpi::LogicalSize, window::WindowAttributes},
    },
    utils::Transform,
};

use crate::{render::output_elements, state::Skew};

/// Host window title; scripts/nested-smoke-test.sh looks the window up by it.
pub const NESTED_WINDOW_TITLE: &str = "Skew (nested)";

pub fn init(
    event_loop: &mut EventLoop<Skew>,
    state: &mut Skew,
) -> Result<(), Box<dyn std::error::Error>> {
    let attributes = WindowAttributes::default()
        .with_inner_size(LogicalSize::new(1280.0, 800.0))
        .with_title(NESTED_WINDOW_TITLE)
        .with_visible(true);
    let (mut backend, winit) = winit::init_from_attributes::<GlesRenderer>(attributes)?;
    // The compositor draws the pointer itself, so only one cursor is visible.
    backend.window().set_cursor_visible(false);
    let mode = Mode {
        size: backend.window_size(),
        refresh: 60_000,
    };
    let output = Output::new(
        "winit".to_string(),
        PhysicalProperties {
            size: (0, 0).into(),
            subpixel: Subpixel::Unknown,
            make: "Skew".into(),
            model: "Nested".into(),
        },
    );
    let _global = output.create_global::<Skew>(&state.display_handle);
    // Flipped180 compensates for the GL framebuffer orientation of the winit backend.
    output.change_current_state(
        Some(mode),
        Some(Transform::Flipped180),
        Some(Scale::Fractional(state.config.scale)),
        Some((0, 0).into()),
    );
    output.set_preferred(mode);
    state.space.map_output(&output, (0, 0));
    state.screencopy.enabled = true;

    let mut damage_tracker = OutputDamageTracker::from_output(&output);
    // Smithay's damage tracker does not compare scales; start over when it changes.
    let mut rendered_scale = output.current_scale().fractional_scale();

    event_loop
        .handle()
        .insert_source(winit, move |event, _, state| match event {
            WinitEvent::Resized { size, .. } => {
                // Only the mode changes; the output keeps its configured scale.
                output.change_current_state(
                    Some(Mode {
                        size,
                        refresh: 60_000,
                    }),
                    None,
                    None,
                    None,
                );
                state.apply_layout();
            }
            WinitEvent::Input(event) => state.process_input_event(event),
            WinitEvent::Redraw => {
                let scale = output.current_scale().fractional_scale();
                if scale != rendered_scale {
                    damage_tracker = OutputDamageTracker::from_output(&output);
                    rendered_scale = scale;
                }
                let elapsed = state.start_time.elapsed();
                let result =
                    backend
                        .bind()
                        .map_err(|e| e.to_string())
                        .and_then(|(renderer, mut fb)| {
                            let elements = output_elements(state, renderer, &output);
                            let result = damage_tracker
                                .render_output(
                                    renderer,
                                    &mut fb,
                                    0,
                                    &elements,
                                    state.theme.background(),
                                )
                                .map(|r| r.damage.cloned())
                                .map_err(|e| format!("{e:?}"));
                            // Screencopy copies are served from the same elements.
                            crate::screencopy::render_pending(state, renderer, &output, &elements);
                            result
                        });
                match result {
                    Ok(damage) => {
                        if let Err(err) = backend.submit(damage.as_deref()) {
                            tracing::warn!(?err, "submit failed");
                        }
                    }
                    Err(err) => tracing::warn!(%err, "render failed"),
                }
                state.cursor.send_frames(&output, elapsed);
                state.space.elements().for_each(|w| {
                    w.send_frame(&output, elapsed, Some(Duration::ZERO), |_, _| {
                        Some(output.clone())
                    })
                });
                // Layer surfaces (the shell) need frame callbacks too, or clients
                // that throttle on them (Qt) stop drawing mid-animation.
                for layer in smithay::desktop::layer_map_for_output(&output).layers() {
                    layer.send_frame(&output, elapsed, Some(Duration::ZERO), |_, _| {
                        Some(output.clone())
                    });
                }
                state.space.refresh();
                state.sync_surface_scales();
                state.popups.cleanup();
                let _ = state.display_handle.flush_clients();
                backend.window().request_redraw();
            }
            WinitEvent::CloseRequested => state.loop_signal.stop(),
            _ => (),
        })?;
    Ok(())
}
