//! Render elements shared by the winit and DRM backends: cursor on top, then
//! windows and layer surfaces, then compositor-drawn borders underneath (they
//! sit in the gaps between tiles, so floating windows cover them).

use smithay::{
    backend::renderer::{
        element::{solid::SolidColorRenderElement, surface::WaylandSurfaceRenderElement},
        gles::GlesRenderer,
    },
    desktop::space::{space_render_elements, SpaceRenderElements},
    output::Output,
    render_elements,
};

use crate::{cursor::CursorRenderElement, state::Skew};

render_elements! {
    pub OutputElement<=GlesRenderer>;
    Cursor=CursorRenderElement<GlesRenderer>,
    Space=SpaceRenderElements<GlesRenderer, WaylandSurfaceRenderElement<GlesRenderer>>,
    Border=SolidColorRenderElement,
}

/// Everything drawn on `output` this frame, front to back.
pub fn output_elements(
    state: &mut Skew,
    renderer: &mut GlesRenderer,
    output: &Output,
) -> Vec<OutputElement> {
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
    match space_render_elements(renderer, [&state.space], output, 1.0) {
        Ok(space) => elements.extend(space.into_iter().map(OutputElement::Space)),
        Err(err) => tracing::warn!(?err, "no space elements"),
    }
    let focused = state.ws().focused().cloned();
    let scheme = &state.theme.scheme;
    let (active, inactive) = (
        scheme.primary.to_f32_premultiplied(),
        scheme.outline_variant.to_f32_premultiplied(),
    );
    elements.extend(
        state
            .borders
            .elements(geo, scale, focused.as_ref(), active, inactive)
            .into_iter()
            .map(OutputElement::Border),
    );
    elements
}
