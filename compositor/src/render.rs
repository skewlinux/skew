//! Render elements shared by the winit and DRM backends, front to back:
//! cursor, overlay/top layer surfaces, windows (top of the stack first, popups
//! above their window, title bars of floating windows behind them), the frames
//! of tiled windows, bottom/background layers.
//!
//! This mirrors `smithay::desktop::space::space_render_elements`, written out
//! so tiled windows can be clipped to rounded corners while their popups stay
//! unclipped. Frames go under every window: they sit in the gaps between
//! tiles, and floating windows (always above tiled ones) cover them.

use smithay::{
    backend::renderer::{
        element::{
            memory::MemoryRenderBufferRenderElement,
            surface::{render_elements_from_surface_tree, WaylandSurfaceRenderElement},
            AsRenderElements, Kind,
        },
        gles::{element::PixelShaderElement, GlesRenderer},
    },
    desktop::{layer_map_for_output, PopupManager, Window, WindowSurface},
    output::Output,
    render_elements,
    utils::{Logical, Physical, Point, Rectangle, Scale},
    wayland::shell::wlr_layer::Layer,
};

use crate::{
    anim::Snapshot,
    border::{to_physical, Style},
    cursor::CursorRenderElement,
    decor::{content_clip, DecorElement, DecorShot, Look},
    layout::Rect,
    shaders::{ClippedSurface, FadingSurface, Shaders, SurfaceShot},
    state::Skew,
    window::WindowExt,
};

render_elements! {
    pub OutputElement<=GlesRenderer>;
    Cursor=CursorRenderElement<GlesRenderer>,
    Surface=WaylandSurfaceRenderElement<GlesRenderer>,
    Clipped=ClippedSurface,
    Fading=FadingSurface,
    Frame=PixelShaderElement,
    Text=MemoryRenderBufferRenderElement<GlesRenderer>,
}

impl From<DecorElement> for OutputElement {
    fn from(e: DecorElement) -> Self {
        match e {
            DecorElement::Text(t) => OutputElement::Text(*t),
            DecorElement::Shape(s) => OutputElement::Frame(s),
        }
    }
}

/// Everything drawn on `output` this frame, front to back.
pub fn output_elements(
    state: &mut Skew,
    renderer: &mut GlesRenderer,
    output: &Output,
) -> Vec<OutputElement> {
    state.tick_animations();
    let mut elements = Vec::new();
    let Some(geo) = state.space.output_geometry(output) else {
        return elements;
    };
    let scale = output.current_scale().fractional_scale();
    let pointer = state
        .seat
        .get_pointer()
        .expect("seat has pointer")
        .current_location();
    if geo.to_f64().contains(pointer) {
        let elapsed = state.start_time.elapsed();
        elements.extend(
            state
                .cursor
                .elements(renderer, pointer - geo.loc.to_f64(), scale, elapsed)
                .into_iter()
                .map(OutputElement::Cursor),
        );
    }

    let shaders = Shaders::get(renderer);
    let layer_map = layer_map_for_output(output);
    let (lower, upper): (Vec<_>, Vec<_>) = layer_map
        .layers()
        .rev()
        .partition(|s| matches!(s.layer(), Layer::Background | Layer::Bottom));
    let layer_elements = |renderer: &mut GlesRenderer, layers: Vec<_>| {
        layers
            .into_iter()
            .filter_map(|s| layer_map.layer_geometry(s).map(|g| (g.loc, s)))
            .flat_map(|(loc, s)| {
                AsRenderElements::<GlesRenderer>::render_elements::<OutputElement>(
                    s,
                    renderer,
                    loc.to_physical_precise_round(scale),
                    Scale::from(scale),
                    1.0,
                )
            })
            .collect::<Vec<_>>()
    };
    elements.extend(layer_elements(renderer, upper));

    // Workspace switch: the incoming workspace is drawn shifted (input already
    // uses the final positions) and the old one's snapshot slides out.
    let output_name = output.name();
    let slide_in = match state.anim.slide_on(&output_name) {
        Some((incoming, leaving, snapshots)) => {
            let shift = Point::<i32, Physical>::from(((leaving as f64 * scale).round() as i32, 0));
            for snapshot in snapshots {
                elements.extend(snapshot.elements.iter().map(|e| {
                    OutputElement::Fading(
                        FadingSurface::new(e.clone(), 1.0, snapshot.clip.clone()).shifted(shift),
                    )
                }));
                if let (Some(shot), Some(s)) = (&snapshot.decor, &shaders) {
                    let look = look(state, geo, scale, leaving, 1.0, None);
                    elements.extend(
                        state
                            .decor
                            .elements(renderer, (&s.frame, &s.button), None, shot, &look)
                            .into_iter()
                            .map(OutputElement::from),
                    );
                }
            }
            incoming
        }
        None => 0,
    };
    let slide_in_phys = (slide_in as f64 * scale).round() as i32;

    // Closed windows fading out stay above the rest while they go.
    for (snapshot, opacity) in state.anim.closing_on(&output_name) {
        elements.extend(snapshot.elements.iter().map(|e| {
            OutputElement::Fading(FadingSurface::new(
                e.clone(),
                opacity,
                snapshot.clip.clone(),
            ))
        }));
        if let (Some(shot), Some(s)) = (&snapshot.decor, &shaders) {
            let look = look(state, geo, scale, 0, opacity, None);
            elements.extend(
                state
                    .decor
                    .elements(renderer, (&s.frame, &s.button), None, shot, &look)
                    .into_iter()
                    .map(OutputElement::from),
            );
        }
    }

    let roundness = state.theme.theme.roundness;
    let focused = state.ws().focused().cloned();
    let windows: Vec<Window> = state.space.elements().rev().cloned().collect();
    for window in &windows {
        let Some(bbox) = state.space.element_bbox(window) else {
            continue;
        };
        if !geo.overlaps(bbox) {
            continue;
        }
        let Some(loc) = state.space.element_location(window) else {
            continue;
        };
        let mut render_loc: Point<i32, Physical> =
            (loc - window.geometry().loc - geo.loc).to_physical_precise_round(scale);
        render_loc.x += slide_in_phys;
        // Floating windows with a title bar: the bar and frame sit behind the
        // window, and only its lower corners are rounded.
        let decor: Option<DecorShot> = state.bar_height(window).and_then(|bar| {
            shaders.as_ref()?;
            let g = state.space.element_geometry(window)?;
            let content = Rect::new(g.loc.x, g.loc.y, g.size.w, g.size.h);
            let (app_id, title) = window.info();
            let minimize = state.can_minimize();
            Some(state.decor.shot(
                window,
                content,
                bar,
                focused.as_ref() == Some(window),
                (&app_id, &title),
                minimize,
                &state.theme.scheme,
                scale,
            ))
        });
        let clip = shaders.as_ref().and_then(|s| {
            let (rect, radius) = match &decor {
                Some(d) => {
                    let (r, radius) =
                        content_clip(d.content, d.bar_h, state.config.border_width, roundness);
                    (radius > 0.0).then_some((r, radius))?
                }
                None => state.borders.clip(window, roundness)?,
            };
            let r = Rectangle::new(
                Point::from((rect.x, rect.y)) - geo.loc,
                (rect.w, rect.h).into(),
            );
            let mut r = to_physical(r, scale);
            r.loc.x += slide_in_phys;
            Some((s, r, radius * scale))
        });
        let alpha = state.anim.opacity(window);
        let (popups, surface) = window_elements(renderer, window, render_loc, scale, alpha);
        state.anim.remember(
            window,
            Snapshot::new(
                output.name(),
                surface
                    .iter()
                    .filter_map(|e| SurfaceShot::take(e, Scale::from(scale)))
                    .collect(),
                clip.as_ref()
                    .map(|(s, rect, radius)| (s.clip.clone(), *rect, *radius)),
            )
            .with_decor(decor.clone()),
        );
        elements.extend(popups.into_iter().map(OutputElement::Surface));
        match clip {
            Some((s, rect, radius)) => elements.extend(surface.into_iter().map(|e| {
                if ClippedSurface::needed(&e, rect, radius, Scale::from(scale)) {
                    OutputElement::Clipped(ClippedSurface::new(e, &s.clip, rect, radius))
                } else {
                    OutputElement::Surface(e)
                }
            })),
            None => elements.extend(surface.into_iter().map(OutputElement::Surface)),
        }
        if let (Some(shot), Some(s)) = (&decor, &shaders) {
            let look = look(state, geo, scale, slide_in, alpha, Some(window));
            elements.extend(
                state
                    .decor
                    .elements(renderer, (&s.frame, &s.button), Some(window), shot, &look)
                    .into_iter()
                    .map(OutputElement::from),
            );
        }
    }

    if let Some(s) = &shaders {
        let scheme = &state.theme.scheme;
        let style = Style {
            active: scheme.primary,
            inactive: scheme.outline_variant,
            shadow: scheme.shadow,
            roundness,
            x_offset: slide_in,
        };
        elements.extend(
            state
                .borders
                .elements(&s.frame, geo, scale, focused.as_ref(), &style, |w| {
                    state.anim.opacity(w)
                })
                .into_iter()
                .map(OutputElement::Frame),
        );
    }

    elements.extend(layer_elements(renderer, lower));
    elements
}

/// A window's popups and its own surface tree, separately (only the latter is
/// clipped).
fn window_elements(
    renderer: &mut GlesRenderer,
    window: &Window,
    location: Point<i32, Physical>,
    scale: f64,
    alpha: f32,
) -> (
    Vec<WaylandSurfaceRenderElement<GlesRenderer>>,
    Vec<WaylandSurfaceRenderElement<GlesRenderer>>,
) {
    let scale = Scale::from(scale);
    let surface = match window.underlying_surface() {
        WindowSurface::Wayland(t) => t.wl_surface().clone(),
        WindowSurface::X11(x) => match x.wl_surface() {
            Some(s) => s,
            None => return (Vec::new(), Vec::new()),
        },
    };
    let mut popups = Vec::new();
    if let WindowSurface::Wayland(_) = window.underlying_surface() {
        for (popup, offset) in PopupManager::popups_for_surface(&surface) {
            let offset: Point<i32, Logical> = window.geometry().loc + offset - popup.geometry().loc;
            popups.extend(render_elements_from_surface_tree(
                renderer,
                popup.wl_surface(),
                location + offset.to_physical_precise_round(scale),
                scale,
                alpha,
                Kind::Unspecified,
            ));
        }
    }
    let tree = render_elements_from_surface_tree(
        renderer,
        &surface,
        location,
        scale,
        alpha,
        Kind::Unspecified,
    );
    (popups, tree)
}

/// Theme and interaction state for drawing title bars.
fn look(
    state: &Skew,
    output: Rectangle<i32, Logical>,
    scale: f64,
    x_offset: i32,
    alpha: f32,
    window: Option<&Window>,
) -> Look {
    let on = |slot: &Option<(Window, crate::decor::Button)>| {
        slot.as_ref()
            .filter(|(w, _)| Some(w) == window)
            .map(|(_, b)| *b)
    };
    Look {
        scheme: state.theme.scheme,
        roundness: state.theme.theme.roundness,
        border: state.config.border_width,
        output,
        scale,
        x_offset,
        alpha,
        hover: on(&state.decor.hover),
        pressed: on(&state.decor.pressed),
    }
}
