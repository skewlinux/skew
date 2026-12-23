//! Nested backend: runs the compositor as a window inside an existing
//! Wayland or X11 session. A DRM/KMS backend for real hardware is M3.

use std::time::Duration;

use smithay::{
    backend::{
        renderer::{
            damage::OutputDamageTracker, element::surface::WaylandSurfaceRenderElement,
            gles::GlesRenderer,
        },
        winit::{self, WinitEvent},
    },
    desktop::space::render_output,
    output::{Mode, Output, PhysicalProperties, Subpixel},
    reexports::{
        calloop::EventLoop,
        winit::{dpi::LogicalSize, window::WindowAttributes},
    },
    utils::Transform,
};

use crate::state::Veyra;

/// Host window title; scripts/nested-smoke-test.sh looks the window up by it.
pub const NESTED_WINDOW_TITLE: &str = "Veyra (nested)";
const BACKGROUND: [f32; 4] = [0.075, 0.08, 0.095, 1.0];

pub fn init(
    event_loop: &mut EventLoop<Veyra>,
    state: &mut Veyra,
) -> Result<(), Box<dyn std::error::Error>> {
    let attributes = WindowAttributes::default()
        .with_inner_size(LogicalSize::new(1280.0, 800.0))
        .with_title(NESTED_WINDOW_TITLE)
        .with_visible(true);
    let (mut backend, winit) = winit::init_from_attributes::<GlesRenderer>(attributes)?;
    let mode = Mode {
        size: backend.window_size(),
        refresh: 60_000,
    };
    let output = Output::new(
        "winit".to_string(),
        PhysicalProperties {
            size: (0, 0).into(),
            subpixel: Subpixel::Unknown,
            make: "Veyra".into(),
            model: "Nested".into(),
        },
    );
    let _global = output.create_global::<Veyra>(&state.display_handle);
    // Flipped180 compensates for the GL framebuffer orientation of the winit backend.
    output.change_current_state(
        Some(mode),
        Some(Transform::Flipped180),
        None,
        Some((0, 0).into()),
    );
    output.set_preferred(mode);
    state.space.map_output(&output, (0, 0));

    let mut damage_tracker = OutputDamageTracker::from_output(&output);

    event_loop
        .handle()
        .insert_source(winit, move |event, _, state| match event {
            WinitEvent::Resized { size, .. } => {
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
                let result =
                    backend
                        .bind()
                        .map_err(|e| e.to_string())
                        .and_then(|(renderer, mut fb)| {
                            render_output::<_, WaylandSurfaceRenderElement<GlesRenderer>, _, _>(
                                &output,
                                renderer,
                                &mut fb,
                                1.0,
                                0,
                                [&state.space],
                                &[],
                                &mut damage_tracker,
                                BACKGROUND,
                            )
                            .map(|r| r.damage.cloned())
                            .map_err(|e| format!("{e:?}"))
                        });
                match result {
                    Ok(damage) => {
                        if let Err(err) = backend.submit(damage.as_deref()) {
                            tracing::warn!(?err, "submit failed");
                        }
                    }
                    Err(err) => tracing::warn!(%err, "render failed"),
                }
                let elapsed = state.start_time.elapsed();
                state.space.elements().for_each(|w| {
                    w.send_frame(&output, elapsed, Some(Duration::ZERO), |_, _| {
                        Some(output.clone())
                    })
                });
                state.space.refresh();
                state.popups.cleanup();
                let _ = state.display_handle.flush_clients();
                backend.window().request_redraw();
            }
            WinitEvent::CloseRequested => state.loop_signal.stop(),
            _ => (),
        })?;
    Ok(())
}
