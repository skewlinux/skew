//! GLES shaders for window decorations (M4): rounded borders with a drop
//! shadow, and clipping window content to rounded corners.
//!
//! Both shaders work with signed distance functions of a rounded rectangle, so
//! edges are antialiased analytically at any scale. Programs are compiled once
//! per renderer and kept in its EGL context's user data. If compiling fails
//! (a driver without GLES2 support for them), windows are drawn square and
//! undecorated, and the error is logged once.

use std::rc::Rc;

use smithay::{
    backend::renderer::{
        element::surface::WaylandSurfaceTexture,
        element::{
            surface::WaylandSurfaceRenderElement, Element, Id, Kind, RenderElement,
            UnderlyingStorage,
        },
        gles::{
            GlesError, GlesFrame, GlesPixelProgram, GlesRenderer, GlesTexProgram, GlesTexture,
            Uniform, UniformName, UniformType,
        },
        utils::{CommitCounter, DamageSet, OpaqueRegions},
        Texture,
    },
    utils::{Buffer, Physical, Point, Rectangle, Scale, Transform},
};

/// Rounded border ring plus a drop shadow outside it. Area-local logical px.
const FRAME_SHADER: &str = r#"
precision highp float;
uniform float alpha;
#if defined(DEBUG_FLAGS)
uniform float tint;
#endif
uniform vec2 size;
varying vec2 v_coords;

uniform vec4 rect;          // outer edge of the border: x, y, w, h
uniform float radius;       // outer corner radius
uniform float border;       // border width
uniform vec4 border_color;  // premultiplied
uniform vec4 shadow_color;  // premultiplied, opacity applied
uniform vec2 shadow;        // offset_y, blur (blur 0 = no shadow)
uniform float px;           // one physical pixel in logical px

float rbox(vec2 p, vec2 half_size, float r) {
    vec2 q = abs(p) - half_size + r;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
}

void main() {
    vec2 pos = v_coords * size;
    vec2 half_size = rect.zw * 0.5;
    vec2 center = rect.xy + half_size;
    float d = rbox(pos - center, half_size, radius);
    // 1 outside the outer edge, 0 inside, one physical pixel of antialiasing.
    float outside = clamp(d / px + 0.5, 0.0, 1.0);
    float ring = 0.0;
    if (border > 0.0) {
        ring = (1.0 - outside) * clamp((d + border) / px + 0.5, 0.0, 1.0);
    }
    vec4 color = border_color * ring;
    if (shadow.y > 0.0) {
        float ds = rbox(pos - center - vec2(0.0, shadow.x), half_size, radius);
        float s = 1.0 - smoothstep(-0.5 * shadow.y, shadow.y, ds);
        // Only outside the shape: translucent windows must not show it.
        color += shadow_color * s * outside;
    }
    color *= alpha;
#if defined(DEBUG_FLAGS)
    if (tint == 1.0)
        color = vec4(0.0, 0.2, 0.0, 0.2) + color * 0.8;
#endif
    gl_FragColor = color;
}
"#;

/// Title-bar button (decor.rs): a circular state layer `bg` and a 1.2px icon
/// in `fg`, a cross (kind 0), a square (kind 1) or a dash (kind 2). Colours
/// premultiplied.
const BUTTON_SHADER: &str = r#"
precision highp float;
uniform float alpha;
#if defined(DEBUG_FLAGS)
uniform float tint;
#endif
uniform vec2 size;
varying vec2 v_coords;

uniform vec4 bg;
uniform vec4 fg;
uniform float kind;
uniform float px;

float segment(vec2 p, vec2 a, vec2 b) {
    vec2 pa = p - a, ba = b - a;
    float h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
    return length(pa - ba * h);
}

void main() {
    vec2 pos = v_coords * size;
    vec2 c = size * 0.5;
    float r = min(size.x, size.y) * 0.5;
    vec2 p = pos - c;
    float circle = clamp((r - length(p)) / px + 0.5, 0.0, 1.0);
    float k = r * 0.34;
    float d;
    if (kind < 0.5) {
        d = min(segment(p, vec2(-k), vec2(k)), segment(p, vec2(-k, k), vec2(k, -k)));
    } else if (kind < 1.5) {
        vec2 q = abs(p) - vec2(k * 0.95);
        d = abs(length(max(q, 0.0)) + min(max(q.x, q.y), 0.0));
    } else {
        d = segment(p, vec2(-k, 0.0), vec2(k, 0.0));
    }
    float icon = clamp((0.6 - d) / px + 0.5, 0.0, 1.0);
    vec4 color = bg * circle;
    color = fg * icon + color * (1.0 - fg.a * icon);
    color *= alpha;
#if defined(DEBUG_FLAGS)
    if (tint == 1.0)
        color = vec4(0.0, 0.2, 0.0, 0.2) + color * 0.8;
#endif
    gl_FragColor = color;
}
"#;

/// Smithay's texture shader with a rounded-rectangle mask. `clip_scale` and
/// `clip_offset` map texture coordinates to clip-local physical pixels.
const CLIP_SHADER: &str = r#"#version 100

//_DEFINES_

#if defined(EXTERNAL)
#extension GL_OES_EGL_image_external : require
#endif

precision highp float;
#if defined(EXTERNAL)
uniform samplerExternalOES tex;
#else
uniform sampler2D tex;
#endif

uniform float alpha;
varying vec2 v_coords;

#if defined(DEBUG_FLAGS)
uniform float tint;
#endif

uniform vec2 clip_scale;
uniform vec2 clip_offset;
uniform vec2 clip_size;
uniform float clip_radius;

float rbox(vec2 p, vec2 half_size, float r) {
    vec2 q = abs(p) - half_size + r;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
}

void main() {
    vec4 color = texture2D(tex, v_coords);

#if defined(NO_ALPHA)
    color = vec4(color.rgb, 1.0) * alpha;
#else
    color = color * alpha;
#endif

    vec2 p = v_coords * clip_scale + clip_offset;
    float d = rbox(p - clip_size * 0.5, clip_size * 0.5, clip_radius);
    color *= clamp(0.5 - d, 0.0, 1.0);

#if defined(DEBUG_FLAGS)
    if (tint == 1.0)
        color = vec4(0.0, 0.2, 0.0, 0.2) + color * 0.8;
#endif

    gl_FragColor = color;
}
"#;

pub struct Shaders {
    pub frame: GlesPixelProgram,
    pub button: GlesPixelProgram,
    pub clip: GlesTexProgram,
}

/// Stored in the EGL context: `None` records a failed compile so it isn't retried.
struct Slot(Option<Rc<Shaders>>);

impl Shaders {
    /// The renderer's decoration shaders, compiled on first use.
    pub fn get(renderer: &mut GlesRenderer) -> Option<Rc<Shaders>> {
        if let Some(slot) = renderer.egl_context().user_data().get::<Slot>() {
            return slot.0.clone();
        }
        let compiled = match Self::compile(renderer) {
            Ok(s) => Some(Rc::new(s)),
            Err(err) => {
                tracing::error!(
                    ?err,
                    "decoration shaders failed to compile; windows stay square"
                );
                None
            }
        };
        let slot = compiled.clone();
        renderer
            .egl_context()
            .user_data()
            .insert_if_missing(move || Slot(slot));
        compiled
    }

    fn compile(renderer: &mut GlesRenderer) -> Result<Self, GlesError> {
        let frame = renderer.compile_custom_pixel_shader(
            FRAME_SHADER,
            &[
                UniformName::new("rect", UniformType::_4f),
                UniformName::new("radius", UniformType::_1f),
                UniformName::new("border", UniformType::_1f),
                UniformName::new("border_color", UniformType::_4f),
                UniformName::new("shadow_color", UniformType::_4f),
                UniformName::new("shadow", UniformType::_2f),
                UniformName::new("px", UniformType::_1f),
            ],
        )?;
        let button = renderer.compile_custom_pixel_shader(
            BUTTON_SHADER,
            &[
                UniformName::new("bg", UniformType::_4f),
                UniformName::new("fg", UniformType::_4f),
                UniformName::new("kind", UniformType::_1f),
                UniformName::new("px", UniformType::_1f),
            ],
        )?;
        let clip = renderer.compile_custom_texture_shader(
            CLIP_SHADER,
            &[
                UniformName::new("clip_scale", UniformType::_2f),
                UniformName::new("clip_offset", UniformType::_2f),
                UniformName::new("clip_size", UniformType::_2f),
                UniformName::new("clip_radius", UniformType::_1f),
            ],
        )?;
        Ok(Self {
            frame,
            button,
            clip,
        })
    }
}

/// A window surface drawn with its corners masked to a rounded rectangle.
///
/// The clip rectangle is the window's geometry in output-local physical
/// pixels. Corners become translucent, so the opaque region reported to the
/// damage tracker excludes them, and direct scanout is disabled (a plane would
/// show the unclipped buffer).
#[derive(Debug)]
pub struct ClippedSurface {
    inner: WaylandSurfaceRenderElement<GlesRenderer>,
    program: GlesTexProgram,
    clip: Rectangle<i32, Physical>,
    radius: f64,
}

impl ClippedSurface {
    /// Whether `inner` can be clipped and actually reaches into a rounded
    /// corner of `clip`; other elements are drawn as they are.
    pub fn needed(
        inner: &WaylandSurfaceRenderElement<GlesRenderer>,
        clip: Rectangle<i32, Physical>,
        radius: f64,
        scale: Scale<f64>,
    ) -> bool {
        // Buffer transforms other than Normal (rotated video buffers) would
        // need the full inverse texture matrix; they stay unclipped.
        radius > 0.0
            && inner.transform() == Transform::Normal
            && matches!(inner.texture(), WaylandSurfaceTexture::Texture(_))
            && reaches_corner(inner.geometry(scale), clip, radius)
    }

    pub fn new(
        inner: WaylandSurfaceRenderElement<GlesRenderer>,
        program: &GlesTexProgram,
        clip: Rectangle<i32, Physical>,
        radius: f64,
    ) -> Self {
        Self {
            inner,
            program: program.clone(),
            clip,
            radius,
        }
    }
}

/// Uniforms for the clip shader drawing `inner` from `src` into `dst`.
fn clip_uniforms(
    tex: &GlesTexture,
    clip: Rectangle<i32, Physical>,
    radius: f64,
    src: Rectangle<f64, Buffer>,
    dst: Rectangle<i32, Physical>,
) -> Option<Vec<Uniform<'static>>> {
    if src.size.w <= 0.0 || src.size.h <= 0.0 {
        return None;
    }
    let tex_size = tex.size();
    let (sx, sy) = (
        dst.size.w as f64 / src.size.w,
        dst.size.h as f64 / src.size.h,
    );
    // Smithay maps dst-local pixel p to texture coordinate
    // v = (src.loc + p * src.size / dst.size) / tex_size, with v.y negated
    // for y-inverted textures. Invert that and shift into clip space.
    let mut scale_y = tex_size.h as f64 * sy;
    if tex.is_y_inverted() {
        scale_y = -scale_y;
    }
    let clip_scale = [(tex_size.w as f64 * sx) as f32, scale_y as f32];
    let clip_offset = [
        (dst.loc.x - clip.loc.x) as f32 - (src.loc.x * sx) as f32,
        (dst.loc.y - clip.loc.y) as f32 - (src.loc.y * sy) as f32,
    ];
    Some(vec![
        Uniform::new("clip_scale", clip_scale),
        Uniform::new("clip_offset", clip_offset),
        Uniform::new("clip_size", [clip.size.w as f32, clip.size.h as f32]),
        Uniform::new("clip_radius", radius as f32),
    ])
}

/// Whether `geo` overlaps any of the four corner squares of `clip`.
fn reaches_corner(
    geo: Rectangle<i32, Physical>,
    clip: Rectangle<i32, Physical>,
    radius: f64,
) -> bool {
    let r = radius.ceil() as i32;
    corner_squares(clip, r).iter().any(|c| c.overlaps(geo))
}

fn corner_squares(clip: Rectangle<i32, Physical>, r: i32) -> [Rectangle<i32, Physical>; 4] {
    let (x0, y0) = (clip.loc.x, clip.loc.y);
    let (x1, y1) = (clip.loc.x + clip.size.w - r, clip.loc.y + clip.size.h - r);
    let sq = |x, y| Rectangle::new(Point::from((x, y)), (r, r).into());
    [sq(x0, y0), sq(x1, y0), sq(x0, y1), sq(x1, y1)]
}

/// `clip` without its corner squares, as three disjoint bands.
fn safe_bands(clip: Rectangle<i32, Physical>, r: i32) -> [Rectangle<i32, Physical>; 3] {
    let (x, y, w, h) = (clip.loc.x, clip.loc.y, clip.size.w, clip.size.h);
    let rect =
        |x, y, w: i32, h: i32| Rectangle::new(Point::from((x, y)), (w.max(0), h.max(0)).into());
    [
        rect(x + r, y, w - 2 * r, h),
        rect(x, y + r, r, h - 2 * r),
        rect(x + w - r, y + r, r, h - 2 * r),
    ]
}

impl Element for ClippedSurface {
    fn id(&self) -> &Id {
        self.inner.id()
    }

    fn current_commit(&self) -> CommitCounter {
        self.inner.current_commit()
    }

    fn src(&self) -> Rectangle<f64, Buffer> {
        self.inner.src()
    }

    fn geometry(&self, scale: Scale<f64>) -> Rectangle<i32, Physical> {
        self.inner.geometry(scale)
    }

    fn transform(&self) -> Transform {
        self.inner.transform()
    }

    fn damage_since(
        &self,
        scale: Scale<f64>,
        commit: Option<CommitCounter>,
    ) -> DamageSet<i32, Physical> {
        self.inner.damage_since(scale, commit)
    }

    fn opaque_regions(&self, scale: Scale<f64>) -> OpaqueRegions<i32, Physical> {
        let geo = self.inner.geometry(scale);
        let r = self.radius.ceil() as i32;
        // Bands in element-local coordinates.
        let bands = safe_bands(self.clip, r).map(|b| Rectangle::new(b.loc - geo.loc, b.size));
        self.inner
            .opaque_regions(scale)
            .into_iter()
            .flat_map(|o| bands.into_iter().filter_map(move |b| o.intersection(b)))
            .collect()
    }

    fn alpha(&self) -> f32 {
        self.inner.alpha()
    }

    fn kind(&self) -> Kind {
        self.inner.kind()
    }
}

impl RenderElement<GlesRenderer> for ClippedSurface {
    fn draw(
        &self,
        frame: &mut GlesFrame<'_, '_>,
        src: Rectangle<f64, Buffer>,
        dst: Rectangle<i32, Physical>,
        damage: &[Rectangle<i32, Physical>],
        opaque_regions: &[Rectangle<i32, Physical>],
    ) -> Result<(), GlesError> {
        let uniforms = match self.inner.texture() {
            WaylandSurfaceTexture::Texture(tex) => {
                clip_uniforms(tex, self.clip, self.radius, src, dst)
            }
            WaylandSurfaceTexture::SolidColor(_) => None,
        };
        let Some(uniforms) = uniforms else {
            return RenderElement::<GlesRenderer>::draw(
                &self.inner,
                frame,
                src,
                dst,
                damage,
                opaque_regions,
            );
        };
        frame.override_default_tex_program(self.program.clone(), uniforms);
        let result = RenderElement::<GlesRenderer>::draw(
            &self.inner,
            frame,
            src,
            dst,
            damage,
            opaque_regions,
        );
        frame.clear_tex_program_override();
        result
    }

    fn underlying_storage(&self, _renderer: &mut GlesRenderer) -> Option<UnderlyingStorage<'_>> {
        None
    }
}

/// One surface of a window as it was last drawn: enough to draw it again
/// after the client has gone (the texture handle keeps the buffer alive).
#[derive(Debug, Clone)]
pub struct SurfaceShot {
    id: Id,
    commit: CommitCounter,
    texture: GlesTexture,
    src: Rectangle<f64, Buffer>,
    geo: Rectangle<i32, Physical>,
    transform: Transform,
    alpha: f32,
}

impl SurfaceShot {
    pub fn take(e: &WaylandSurfaceRenderElement<GlesRenderer>, scale: Scale<f64>) -> Option<Self> {
        let WaylandSurfaceTexture::Texture(texture) = e.texture() else {
            return None;
        };
        Some(Self {
            id: e.id().clone(),
            commit: e.current_commit(),
            texture: texture.clone(),
            src: e.src(),
            geo: e.geometry(scale),
            transform: e.transform(),
            alpha: e.alpha(),
        })
    }
}

/// The last frame of a closed window, faded by `alpha` while it goes.
#[derive(Debug)]
pub struct FadingSurface {
    shot: SurfaceShot,
    alpha: f32,
    /// Shift from where it was drawn (a workspace sliding out).
    offset: Point<i32, Physical>,
    /// Rounded clip (program, rectangle, radius) for tiled windows.
    clip: Option<(GlesTexProgram, Rectangle<i32, Physical>, f64)>,
}

impl FadingSurface {
    pub fn new(
        shot: SurfaceShot,
        alpha: f32,
        clip: Option<(GlesTexProgram, Rectangle<i32, Physical>, f64)>,
    ) -> Self {
        Self {
            shot,
            alpha,
            offset: Point::default(),
            clip,
        }
    }

    pub fn shifted(mut self, offset: Point<i32, Physical>) -> Self {
        self.offset = offset;
        if let Some((_, rect, _)) = &mut self.clip {
            rect.loc += offset;
        }
        self
    }
}

impl Element for FadingSurface {
    fn id(&self) -> &Id {
        &self.shot.id
    }

    fn current_commit(&self) -> CommitCounter {
        self.shot.commit
    }

    fn src(&self) -> Rectangle<f64, Buffer> {
        self.shot.src
    }

    fn geometry(&self, _scale: Scale<f64>) -> Rectangle<i32, Physical> {
        Rectangle::new(self.shot.geo.loc + self.offset, self.shot.geo.size)
    }

    fn transform(&self) -> Transform {
        self.shot.transform
    }

    fn opaque_regions(&self, _scale: Scale<f64>) -> OpaqueRegions<i32, Physical> {
        OpaqueRegions::default()
    }

    fn alpha(&self) -> f32 {
        self.shot.alpha * self.alpha
    }

    fn kind(&self) -> Kind {
        Kind::Unspecified
    }
}

impl RenderElement<GlesRenderer> for FadingSurface {
    fn draw(
        &self,
        frame: &mut GlesFrame<'_, '_>,
        src: Rectangle<f64, Buffer>,
        dst: Rectangle<i32, Physical>,
        damage: &[Rectangle<i32, Physical>],
        _opaque_regions: &[Rectangle<i32, Physical>],
    ) -> Result<(), GlesError> {
        let clip = self.clip.as_ref().and_then(|(program, rect, radius)| {
            clip_uniforms(&self.shot.texture, *rect, *radius, src, dst).map(|u| (program, u))
        });
        let clipped = clip.is_some();
        if let Some((program, uniforms)) = clip {
            frame.override_default_tex_program(program.clone(), uniforms);
        }
        let result = frame.render_texture_from_to(
            &self.shot.texture,
            src,
            dst,
            damage,
            &[],
            self.shot.transform,
            self.alpha(),
            None,
            &[],
        );
        if clipped {
            frame.clear_tex_program_override();
        }
        result
    }

    fn underlying_storage(&self, _renderer: &mut GlesRenderer) -> Option<UnderlyingStorage<'_>> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(x: i32, y: i32, w: i32, h: i32) -> Rectangle<i32, Physical> {
        Rectangle::new((x, y).into(), (w, h).into())
    }

    #[test]
    fn bands_cover_clip_minus_corners() {
        let clip = r(10, 10, 100, 60);
        let bands = safe_bands(clip, 8);
        let area: i32 = bands.iter().map(|b| b.size.w * b.size.h).sum();
        assert_eq!(area, 100 * 60 - 4 * 8 * 8);
        for (i, a) in bands.iter().enumerate() {
            for b in &bands[i + 1..] {
                assert!(!a.overlaps(*b), "{a:?} overlaps {b:?}");
            }
        }
    }

    #[test]
    fn only_corner_reaching_elements_are_clipped() {
        let clip = r(0, 0, 200, 100);
        // A subsurface in the middle never needs the mask.
        assert!(!reaches_corner(r(50, 30, 100, 40), clip, 12.0));
        // The main surface covers all corners.
        assert!(reaches_corner(clip, clip, 12.0));
        assert!(reaches_corner(r(190, 90, 5, 5), clip, 12.0));
    }
}
