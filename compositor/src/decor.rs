//! Forma title bars for floating windows (docs/DESIGN.md §6 "Decorations": a
//! full title bar in Classic, a slim one in Modern and for floating windows in
//! Tiling).
//!
//! Clients that support xdg-decoration are told to leave decorations to the
//! compositor (`handlers.rs`); for their floating windows the compositor draws
//! a bar above the window content, inside one rounded frame with the theme's
//! border and shadow. Tiled windows keep the bar-less frame of `border.rs`.
//! Clients without xdg-decoration (GTK/libadwaita) still draw their own; the
//! GTK export (`skew-themed`) themes those.
//!
//! The bar lives outside the window geometry, so layouts and client sizes are
//! unchanged: the bar sits on top of the window's rectangle and the frame wraps
//! both. The bar holds the application's icon (`icons.rs`), the title and the
//! buttons (no minimize button in Tiling). Colours, shape and elevation come
//! from Forma at draw time:
//! - bar: `surface-container-high` (focused) / `surface-container`;
//! - title: `on-surface` / `on-surface-variant`, Inter Medium when installed;
//! - buttons: state layers of `on-surface`; close turns `error` on hover;
//! - frame: the tiled border colours, `md` corners × Roundness, elevation 3
//!   when focused and 2 otherwise (floating windows sit above tiles).

use forma::{shape::nested_radius, Color, Corner, Elevation, Scheme};
use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            element::{
                memory::{MemoryRenderBuffer, MemoryRenderBufferRenderElement},
                Kind,
            },
            gles::{element::PixelShaderElement, GlesPixelProgram, GlesRenderer, Uniform},
        },
    },
    desktop::Window,
    utils::{Logical, Point, Rectangle, Transform},
};

use crate::{
    icons::Lookup,
    layout::{Edges, Rect},
};

/// Bar height in Classic mode (full title bar), logical px.
pub const BAR_FULL: i32 = 34;
/// Bar height in Modern mode and for floating windows in Tiling (slim).
pub const BAR_SLIM: i32 = 28;
/// Icon size in the full and the slim bar, logical px.
const ICON_FULL: i32 = 18;
const ICON_SLIM: i32 = 16;
/// Space before the icon or title, and between icon and title.
const LEADING: i32 = 12;
const GAP: i32 = 8;
/// Cached icons; past this the cache starts over (app_ids come from clients).
const ICON_CACHE: usize = 256;
/// Resize band outside the frame, logical px.
const EDGE: i32 = 6;
/// Along an edge, how far from a corner a drag still resizes both sides.
const CORNER: i32 = 16;
/// Two clicks on a title within this time toggle maximize.
const DOUBLE_CLICK: std::time::Duration = std::time::Duration::from_millis(400);
/// Corner token of floating windows (same as tiles, DESIGN.md corner hierarchy).
const FRAME_CORNER: Corner = Corner::Md;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Close,
    Maximize,
    Minimize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Title,
    Button(Button),
    Edge(Edges),
}

/// What a bar holds besides the title and the maximize and close buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Parts {
    pub minimize: bool,
    pub icon: bool,
}

/// Where everything goes for a window whose content is at `content`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Geometry {
    /// Bar + content: the frame is drawn around this.
    pub outer: Rect,
    pub bar: Rect,
    /// Left of the title; absent without an icon (or room for one).
    pub icon: Option<Rect>,
    pub title: Rect,
    pub close: Rect,
    pub maximize: Rect,
    pub minimize: Option<Rect>,
}

pub fn icon_size(bar_h: i32) -> i32 {
    if bar_h >= BAR_FULL {
        ICON_FULL
    } else {
        ICON_SLIM
    }
}

pub fn geometry(content: Rect, bar_h: i32, parts: Parts) -> Geometry {
    let bar = Rect::new(content.x, content.y - bar_h, content.w, bar_h);
    let d = (bar_h as f64 * 0.64).round() as i32;
    let pad = (bar_h - d) / 2;
    let close = Rect::new(bar.x + bar.w - pad - 4 - d, bar.y + pad, d, d);
    let maximize = Rect::new(close.x - 6 - d, close.y, d, d);
    let minimize = parts
        .minimize
        .then(|| Rect::new(maximize.x - 6 - d, close.y, d, d));
    let end = minimize.unwrap_or(maximize).x - GAP;
    let start = bar.x + LEADING;
    let side = icon_size(bar_h);
    let icon = (parts.icon && end - start >= side)
        .then(|| Rect::new(start, bar.y + (bar_h - side) / 2, side, side));
    let title_x = icon.map_or(start, |i| i.x + i.w + GAP);
    let title = Rect::new(title_x, bar.y, (end - title_x).max(0), bar_h);
    Geometry {
        outer: Rect::new(content.x, bar.y, content.w, content.h + bar_h),
        bar,
        icon,
        title,
        close,
        maximize,
        minimize,
    }
}

fn contains(r: Rect, x: f64, y: f64) -> bool {
    x >= r.x as f64 && y >= r.y as f64 && x < (r.x + r.w) as f64 && y < (r.y + r.h) as f64
}

/// What of the decoration is under `(x, y)`, if any. The window content is not
/// part of it: the caller checks decorations before content, top window first.
pub fn hit(g: &Geometry, border: i32, x: f64, y: f64) -> Option<Part> {
    if contains(g.close, x, y) {
        return Some(Part::Button(Button::Close));
    }
    if contains(g.maximize, x, y) {
        return Some(Part::Button(Button::Maximize));
    }
    if g.minimize.is_some_and(|r| contains(r, x, y)) {
        return Some(Part::Button(Button::Minimize));
    }
    if contains(g.bar, x, y) {
        return Some(Part::Title);
    }
    let b = border.max(0);
    let o = Rect::new(
        g.outer.x - b,
        g.outer.y - b,
        g.outer.w + 2 * b,
        g.outer.h + 2 * b,
    );
    let band = Rect::new(o.x - EDGE, o.y - EDGE, o.w + 2 * EDGE, o.h + 2 * EDGE);
    if !contains(band, x, y) || contains(o, x, y) {
        return None;
    }
    let (left, right) = (x < o.x as f64, x >= (o.x + o.w) as f64);
    let (top, bottom) = (y < o.y as f64, y >= (o.y + o.h) as f64);
    let near =
        |v: f64, lo: i32, len: i32| (v < (lo + CORNER) as f64, v >= (lo + len - CORNER) as f64);
    let (near_top, near_bottom) = near(y, o.y, o.h);
    let (near_left, near_right) = near(x, o.x, o.w);
    Some(Part::Edge(Edges {
        left: left || ((top || bottom) && near_left),
        right: right || ((top || bottom) && near_right),
        top: top || ((left || right) && near_top),
        bottom: bottom || ((left || right) && near_bottom),
    }))
}

/// Everything needed to draw a window's decoration, also kept in close and
/// workspace-slide snapshots so the bar fades and slides with its window.
#[derive(Clone)]
pub struct DecorShot {
    /// Window content in global logical coordinates.
    pub content: Rect,
    pub bar_h: i32,
    pub focused: bool,
    pub title: Option<Texture>,
    pub icon: Option<Texture>,
    pub minimize: bool,
}

/// A rendered title or icon.
#[derive(Clone)]
pub struct Texture {
    buffer: MemoryRenderBuffer,
    /// Logical size the buffer is shown at.
    size: (i32, i32),
}

/// Per-draw settings, from the theme and the animation state.
pub struct Look {
    pub scheme: Scheme,
    pub roundness: f64,
    pub border: i32,
    pub output: Rectangle<i32, Logical>,
    pub scale: f64,
    /// Workspace slide, logical px.
    pub x_offset: i32,
    /// Open/close fade.
    pub alpha: f32,
    pub hover: Option<Button>,
    pub pressed: Option<Button>,
}

pub enum DecorElement {
    Text(Box<MemoryRenderBufferRenderElement<GlesRenderer>>),
    Shape(PixelShaderElement),
}

/// Shader inputs of one shape; elements are only re-uniformed on change so the
/// damage tracker redraws a bar only when it moves or restyles.
#[derive(Debug, Clone, PartialEq)]
struct Params {
    area: Rectangle<i32, Logical>,
    uniforms: Vec<(&'static str, Vec<f32>)>,
}

impl Params {
    fn uniforms(&self) -> Vec<Uniform<'static>> {
        self.uniforms
            .iter()
            .map(|(name, v)| match v.len() {
                1 => Uniform::new(*name, v[0]),
                2 => Uniform::new(*name, [v[0], v[1]]),
                _ => Uniform::new(*name, [v[0], v[1], v[2], v[3]]),
            })
            .collect()
    }
}

type Slot = Option<(PixelShaderElement, Params)>;

fn shape(slot: &mut Slot, program: &GlesPixelProgram, params: Params) -> PixelShaderElement {
    match slot {
        Some((element, last)) => {
            if last.area != params.area {
                element.resize(params.area, None);
            }
            if last.uniforms != params.uniforms {
                element.update_uniforms(params.uniforms());
            }
            *last = params;
            element.clone()
        }
        None => {
            let element = PixelShaderElement::new(
                program.clone(),
                params.area,
                None,
                1.0,
                params.uniforms(),
                Kind::Unspecified,
            );
            slot.insert((element, params)).0.clone()
        }
    }
}

#[derive(Default)]
struct Slots {
    frame: Slot,
    bar: Slot,
    close: Slot,
    maximize: Slot,
    minimize: Slot,
}

struct Entry {
    window: Window,
    slots: Slots,
    /// Rendered title and what it was rendered for.
    title: Option<(TitleKey, Texture)>,
}

#[derive(PartialEq)]
struct TitleKey {
    text: String,
    scale: f64,
    color: Color,
    max_w: i32,
    px: i32,
}

#[derive(Default)]
pub struct Decor {
    font: Option<Option<fontdue::Font>>,
    entries: Vec<Entry>,
    pub hover: Option<(Window, Button)>,
    pub pressed: Option<(Window, Button)>,
    last_title_click: Option<(Window, std::time::Instant)>,
    lookup: Option<Lookup>,
    /// Icons by (app_id, pixel size), including "has none".
    icons: std::collections::HashMap<(String, i32), Option<Texture>>,
    /// Identity of the atomically replaced generated icon-theme index.
    icon_stamp: Option<Option<(u64, u64, i64, i64)>>,
}

impl Decor {
    fn invalidate_icon_theme(&mut self, index: &std::path::Path) -> bool {
        use std::os::unix::fs::MetadataExt;
        let stamp = std::fs::metadata(index)
            .ok()
            .map(|m| (m.dev(), m.ino(), m.mtime(), m.mtime_nsec()));
        if self.icon_stamp.as_ref() == Some(&stamp) {
            return false;
        }
        self.icon_stamp = Some(stamp);
        self.icons.clear();
        true
    }

    /// The generated index is replaced after all SVGs have been written.
    pub fn poll_icons(&mut self) {
        let lookup = Lookup::from_env();
        if let Some(data_home) = lookup.data_dirs.first() {
            if self.invalidate_icon_theme(&data_home.join("icons/Skew/index.theme")) {
                self.lookup = None;
            }
        }
    }

    pub fn forget(&mut self, window: &Window) {
        self.entries.retain(|e| &e.window != window);
        self.clear_pointer_state(window);
    }

    /// The window left the screen: no button of it is hovered or held.
    pub fn clear_pointer_state(&mut self, window: &Window) {
        if self.hover.as_ref().is_some_and(|(w, _)| w == window) {
            self.hover = None;
        }
        if self.pressed.as_ref().is_some_and(|(w, _)| w == window) {
            self.pressed = None;
        }
    }

    /// A click on a title: true when it completes a double click.
    pub fn title_click(&mut self, window: &Window) -> bool {
        let now = std::time::Instant::now();
        let double = self
            .last_title_click
            .as_ref()
            .is_some_and(|(w, t)| w == window && now.duration_since(*t) < DOUBLE_CLICK);
        self.last_title_click = (!double).then(|| (window.clone(), now));
        double
    }

    fn entry(&mut self, window: &Window) -> &mut Entry {
        let i = match self.entries.iter().position(|e| &e.window == window) {
            Some(i) => i,
            None => {
                self.entries.push(Entry {
                    window: window.clone(),
                    slots: Slots::default(),
                    title: None,
                });
                self.entries.len() - 1
            }
        };
        &mut self.entries[i]
    }

    fn icon(&mut self, app_id: &str, bar_h: i32, scale: f64) -> Option<Texture> {
        let side = icon_size(bar_h);
        let px = (f64::from(side) * scale).round() as i32;
        let key = (app_id.to_owned(), px);
        if !self.icons.contains_key(&key) {
            if self.icons.len() >= ICON_CACHE {
                self.icons.clear();
            }
            let lookup = self.lookup.get_or_insert_with(Lookup::from_env);
            let texture = lookup
                .resolve(app_id, px)
                .and_then(|path| crate::icons::rasterise(&path, px))
                .map(|data| Texture {
                    buffer: MemoryRenderBuffer::from_slice(
                        &data,
                        Fourcc::Argb8888,
                        (px, px),
                        1,
                        Transform::Normal,
                        None,
                    ),
                    size: (side, side),
                });
            self.icons.insert(key.clone(), texture);
        }
        self.icons.get(&key).cloned().flatten()
    }

    /// The decoration of a live window at `content`, with its title rendered
    /// (cached until the title, colour, size or scale changes).
    #[allow(clippy::too_many_arguments)] // one call site; a struct would only rename them
    pub fn shot(
        &mut self,
        window: &Window,
        content: Rect,
        bar_h: i32,
        focused: bool,
        (app_id, title): (&str, &str),
        minimize: bool,
        scheme: &Scheme,
        scale: f64,
    ) -> DecorShot {
        let icon = self.icon(app_id, bar_h, scale);
        let parts = Parts {
            minimize,
            icon: icon.is_some(),
        };
        let g = geometry(content, bar_h, parts);
        // No room for it in a very narrow bar.
        let icon = icon.filter(|_| g.icon.is_some());
        let color = if focused {
            scheme.on_surface
        } else {
            scheme.on_surface_variant
        };
        let key = TitleKey {
            text: title.to_owned(),
            scale,
            color,
            max_w: g.title.w,
            px: title_px(bar_h),
        };
        let font = self.font.get_or_insert_with(load_font).clone();
        let entry = self.entry(window);
        let fresh = entry.title.as_ref().is_some_and(|(k, _)| *k == key);
        if !fresh {
            entry.title = font
                .as_ref()
                .and_then(|f| render_title(f, &key))
                .map(|t| (key, t));
        }
        DecorShot {
            content,
            bar_h,
            focused,
            title: entry.title.as_ref().map(|(_, t)| t.clone()),
            icon,
            minimize,
        }
    }

    /// Elements for one decoration, front to back. `window` keys the cached
    /// shader elements (stable ids); snapshots pass `None` and get fresh ones.
    pub fn elements(
        &mut self,
        renderer: &mut GlesRenderer,
        programs: (&GlesPixelProgram, &GlesPixelProgram),
        window: Option<&Window>,
        shot: &DecorShot,
        look: &Look,
    ) -> Vec<DecorElement> {
        let mut scratch = Slots::default();
        let slots = match window {
            Some(w) => &mut self.entry(w).slots,
            None => &mut scratch,
        };
        draw(renderer, programs, slots, shot, look)
    }
}

fn draw(
    renderer: &mut GlesRenderer,
    (frame_program, button_program): (&GlesPixelProgram, &GlesPixelProgram),
    slots: &mut Slots,
    shot: &DecorShot,
    look: &Look,
) -> Vec<DecorElement> {
    let s = &look.scheme;
    let mut content = shot.content;
    content.x += look.x_offset;
    let parts = Parts {
        minimize: shot.minimize,
        icon: shot.icon.is_some(),
    };
    let g = geometry(content, shot.bar_h, parts);
    let bw = look.border.max(0);
    let elevation = if shot.focused {
        Elevation::Level3
    } else {
        Elevation::Level2
    };
    let shadow = elevation.shadow();
    let extent = shadow.map_or(0, |sh| sh.extent().ceil() as i32);
    let outer_r = outer_radius(g.outer, bw, look.roundness);
    let fade = |c: Color| c.to_f32_premultiplied().map(|v| v * look.alpha).to_vec();
    let local = |r: Rect| Rect::new(r.x - look.output.loc.x, r.y - look.output.loc.y, r.w, r.h);
    let area = |r: Rect| Rectangle::<i32, Logical>::new((r.x, r.y).into(), (r.w, r.h).into());
    let px = vec![(1.0 / look.scale) as f32];
    let mut out = Vec::new();

    // Icon and title text.
    let title = shot.title.as_ref().map(|t| {
        let r = local(g.title);
        (t, (r.x, r.y + (r.h - t.size.1) / 2))
    });
    let icon = shot
        .icon
        .as_ref()
        .zip(g.icon.map(local))
        .map(|(t, r)| (t, (r.x, r.y)));
    for (t, (x, y)) in icon.into_iter().chain(title) {
        let loc = Point::<f64, Logical>::from((x as f64, y as f64))
            .to_physical(look.scale)
            .to_i32_round::<i32>()
            .to_f64();
        match MemoryRenderBufferRenderElement::from_buffer(
            renderer,
            loc,
            &t.buffer,
            Some(look.alpha),
            None,
            Some(t.size.into()),
            Kind::Unspecified,
        ) {
            Ok(e) => out.push(DecorElement::Text(Box::new(e))),
            Err(err) => tracing::debug!(?err, "title bar upload failed"),
        }
    }

    // Buttons: transparent until hovered (state layer), close turns `error`.
    let glyph = if shot.focused {
        s.on_surface
    } else {
        s.on_surface_variant
    };
    let minimize = g
        .minimize
        .map(|r| (Button::Minimize, r, &mut slots.minimize, 2.0));
    for (button, rect, slot, kind) in [
        (Button::Close, g.close, &mut slots.close, 0.0),
        (Button::Maximize, g.maximize, &mut slots.maximize, 1.0),
    ]
    .into_iter()
    .chain(minimize)
    {
        let state_layer = if look.pressed == Some(button) {
            0.16
        } else if look.hover == Some(button) {
            0.10
        } else {
            0.0
        };
        let (bg, fg) = match button {
            Button::Close if state_layer > 0.0 => (s.error, s.on_error),
            _ => (s.on_surface.with_alpha((255.0 * state_layer) as u8), glyph),
        };
        let r = local(rect);
        out.push(DecorElement::Shape(shape(
            slot,
            button_program,
            Params {
                area: area(r),
                uniforms: vec![
                    ("bg", fade(bg)),
                    ("fg", fade(fg)),
                    ("kind", vec![kind]),
                    ("px", px.clone()),
                ],
            },
        )));
    }

    // Bar fill: a filled rounded rect (border wider than the shape) that
    // reaches under the content so its lower corners are hidden.
    let inner_r = nested_radius(outer_r, bw as f64);
    let bar_color = if shot.focused {
        s.surface_container_high
    } else {
        s.surface_container
    };
    let bar_r = local(Rect::new(
        g.bar.x,
        g.bar.y,
        g.bar.w,
        g.bar.h + inner_r.ceil() as i32,
    ));
    out.push(DecorElement::Shape(shape(
        &mut slots.bar,
        frame_program,
        Params {
            area: area(bar_r),
            uniforms: vec![
                ("rect", vec![0.0, 0.0, bar_r.w as f32, bar_r.h as f32]),
                ("radius", vec![inner_r as f32]),
                ("border", vec![(bar_r.w.max(bar_r.h)) as f32]),
                ("border_color", fade(bar_color)),
                ("shadow_color", vec![0.0; 4]),
                ("shadow", vec![0.0, 0.0]),
                ("px", px.clone()),
            ],
        },
    )));

    // Frame: border ring and shadow around bar + content.
    let ring = if shot.focused {
        s.primary
    } else {
        s.outline_variant
    };
    let o = local(g.outer);
    let (ow, oh) = (o.w + 2 * bw, o.h + 2 * bw);
    let frame_area = Rect::new(
        o.x - bw - extent,
        o.y - bw - extent,
        ow + 2 * extent,
        oh + 2 * extent,
    );
    let shadow_color = match shadow {
        Some(sh) => s
            .shadow
            .with_alpha((s.shadow.a as f64 * sh.opacity.clamp(0.0, 1.0)).round() as u8),
        None => Color::rgb(0, 0, 0).with_alpha(0),
    };
    out.push(DecorElement::Shape(shape(
        &mut slots.frame,
        frame_program,
        Params {
            area: area(frame_area),
            uniforms: vec![
                (
                    "rect",
                    vec![extent as f32, extent as f32, ow as f32, oh as f32],
                ),
                ("radius", vec![outer_r as f32]),
                ("border", vec![bw as f32]),
                ("border_color", fade(ring)),
                ("shadow_color", fade(shadow_color)),
                (
                    "shadow",
                    shadow.map_or(vec![0.0, 0.0], |sh| {
                        vec![sh.offset_y as f32, sh.blur as f32]
                    }),
                ),
                ("px", px),
            ],
        },
    )));
    out
}

/// Outer corner radius of the frame around `outer` (bar + content).
pub fn outer_radius(outer: Rect, bw: i32, roundness: f64) -> f64 {
    let bw = bw.max(0);
    FRAME_CORNER.radius(
        roundness,
        (outer.w + 2 * bw) as f64,
        (outer.h + 2 * bw) as f64,
    )
}

/// Content clip for a decorated window: the frame's inside, so only the lower
/// corners of the content are rounded (the upper ones meet the bar).
pub fn content_clip(content: Rect, bar_h: i32, bw: i32, roundness: f64) -> (Rect, f64) {
    let g = geometry(content, bar_h, Parts::default());
    let r = nested_radius(outer_radius(g.outer, bw, roundness), bw.max(0) as f64);
    (g.outer, r)
}

fn title_px(bar_h: i32) -> i32 {
    if bar_h >= BAR_FULL {
        13
    } else {
        12
    }
}

/// The UI font: Inter Medium (Debian `fonts-inter`), DejaVu Sans as fallback,
/// or `$SKEW_UI_FONT`. Without any, bars have no titles (logged once).
fn load_font() -> Option<fontdue::Font> {
    let mut candidates: Vec<std::path::PathBuf> = Vec::new();
    if let Some(p) = std::env::var_os("SKEW_UI_FONT") {
        candidates.push(p.into());
    }
    candidates.extend(
        [
            "/usr/share/fonts/opentype/inter/Inter-Medium.otf",
            "/usr/share/fonts/truetype/inter/Inter-Medium.ttf",
            "/usr/share/fonts/opentype/inter/Inter-Regular.otf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        ]
        .map(Into::into),
    );
    for path in candidates {
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        match fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default()) {
            Ok(font) => return Some(font),
            Err(err) => tracing::warn!(path = %path.display(), err, "unusable UI font"),
        }
    }
    tracing::warn!("no UI font found (install fonts-inter); title bars show no titles");
    None
}

/// Rasterises a one-line title at physical resolution, ellipsised to `max_w`.
fn render_title(font: &fontdue::Font, key: &TitleKey) -> Option<Texture> {
    let px = key.px as f32 * key.scale as f32;
    let max_w = (key.max_w as f64 * key.scale).floor() as i32;
    if key.text.is_empty() || max_w <= 0 {
        return None;
    }
    let lm = font.horizontal_line_metrics(px)?;
    let advance = |text: &[char]| -> f32 {
        let mut w = 0.0;
        for (i, c) in text.iter().enumerate() {
            if i > 0 {
                w += font.horizontal_kern(text[i - 1], *c, px).unwrap_or(0.0);
            }
            w += font.metrics(*c, px).advance_width;
        }
        w
    };
    let mut chars: Vec<char> = key.text.chars().filter(|c| !c.is_control()).collect();
    if advance(&chars) > max_w as f32 {
        let ellipsis = if font.lookup_glyph_index('…') != 0 {
            '…'
        } else {
            '.'
        };
        while !chars.is_empty() {
            chars.pop();
            let mut t = chars.clone();
            t.push(ellipsis);
            if advance(&t) <= max_w as f32 {
                chars = t;
                break;
            }
        }
    }
    if chars.is_empty() {
        return None;
    }
    let w = (advance(&chars).ceil() as i32 + 2).min(max_w).max(1);
    let h = ((lm.ascent - lm.descent).ceil() as i32).max(1);
    let baseline = lm.ascent.round() as i32;
    let mut data = vec![0u8; (w * h * 4) as usize];
    let c = key.color;
    let mut pen = 0.0f32;
    for (i, ch) in chars.iter().enumerate() {
        if i > 0 {
            pen += font.horizontal_kern(chars[i - 1], *ch, px).unwrap_or(0.0);
        }
        let (m, bitmap) = font.rasterize(*ch, px);
        let gx = pen.round() as i32 + m.xmin;
        let gy = baseline - m.height as i32 - m.ymin;
        for row in 0..m.height as i32 {
            for col in 0..m.width as i32 {
                let (x, y) = (gx + col, gy + row);
                if x < 0 || y < 0 || x >= w || y >= h {
                    continue;
                }
                let cov = bitmap[(row * m.width as i32 + col) as usize] as f32 / 255.0;
                let a = cov * c.a as f32 / 255.0;
                let o = ((y * w + x) * 4) as usize;
                // ARGB8888 little-endian = B, G, R, A; premultiplied.
                let px_val = [c.b as f32 * a, c.g as f32 * a, c.r as f32 * a, 255.0 * a];
                for k in 0..4 {
                    data[o + k] = data[o + k].max(px_val[k].round() as u8);
                }
            }
        }
        pen += m.advance_width;
    }
    let buffer =
        MemoryRenderBuffer::from_slice(&data, Fourcc::Argb8888, (w, h), 1, Transform::Normal, None);
    let size = (
        (w as f64 / key.scale).round() as i32,
        (h as f64 / key.scale).round() as i32,
    );
    Some(Texture { buffer, size })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regenerated_icon_theme_invalidates_titlebar_textures() {
        let dir = std::env::temp_dir().join(format!("skew-decor-icons-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("icons/Skew/scalable")).unwrap();
        let theme = dir.join("icons/Skew");
        let index = theme.join("index.theme");
        let index_text = "[Icon Theme]\nDirectories=scalable\n[scalable]\nSize=48\nType=Scalable\nMinSize=8\nMaxSize=512\n";
        std::fs::write(&index, index_text).unwrap();
        let icon = theme.join("scalable/demo.svg");
        let svg = |color: &str| {
            format!("<svg xmlns='http://www.w3.org/2000/svg' width='48' height='48'><rect width='48' height='48' fill='{color}'/></svg>")
        };
        std::fs::write(&icon, svg("red")).unwrap();
        let mut decor = Decor {
            lookup: Some(Lookup {
                data_dirs: vec![dir.clone()],
                home_icons: None,
                theme: Some("Skew".into()),
            }),
            ..Default::default()
        };
        decor.invalidate_icon_theme(&index);
        let pixel = |decor: &mut Decor| {
            let mut texture = decor.icon("demo", 32, 1.0).unwrap();
            let mut color = [0; 4];
            texture
                .buffer
                .render()
                .draw::<_, ()>(|bytes| {
                    color.copy_from_slice(&bytes[..4]);
                    Ok(vec![])
                })
                .unwrap();
            color
        };
        assert_eq!(pixel(&mut decor), [0, 0, 255, 255]);
        std::fs::write(&icon, svg("blue")).unwrap();
        let replacement = theme.join("index.new");
        std::fs::write(&replacement, index_text).unwrap();
        std::fs::rename(replacement, &index).unwrap();
        decor.invalidate_icon_theme(&index);
        assert_eq!(pixel(&mut decor), [255, 0, 0, 255]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn bar_sits_above_content_and_buttons_inside_it() {
        let g = geometry(Rect::new(100, 200, 800, 500), BAR_FULL, Parts::default());
        assert_eq!(g.bar, Rect::new(100, 166, 800, 34));
        assert_eq!(g.outer, Rect::new(100, 166, 800, 534));
        for b in [g.close, g.maximize] {
            assert!(b.x >= g.bar.x && b.x + b.w <= g.bar.x + g.bar.w);
            assert!(b.y >= g.bar.y && b.y + b.h <= g.bar.y + g.bar.h);
        }
        assert!(
            g.maximize.x + g.maximize.w < g.close.x,
            "maximize left of close"
        );
        assert!(g.title.x + g.title.w <= g.maximize.x);
    }

    #[test]
    fn minimize_button_sits_left_of_maximize() {
        let content = Rect::new(100, 200, 800, 500);
        for bar_h in [BAR_FULL, BAR_SLIM] {
            let without = geometry(content, bar_h, Parts::default());
            assert_eq!(without.minimize, None);
            let with = geometry(
                content,
                bar_h,
                Parts {
                    minimize: true,
                    icon: false,
                },
            );
            let min = with.minimize.unwrap();
            assert!(min.x + min.w < with.maximize.x);
            assert_eq!((min.y, min.w), (with.maximize.y, with.maximize.w));
            assert!(with.title.x + with.title.w <= min.x);
            assert!(with.title.w < without.title.w);
            assert_eq!(
                (with.close, with.maximize),
                (without.close, without.maximize)
            );

            let at = |r: Rect| (f64::from(r.x + r.w / 2), f64::from(r.y + r.h / 2));
            let (x, y) = at(min);
            assert_eq!(hit(&with, 2, x, y), Some(Part::Button(Button::Minimize)));
            assert_eq!(hit(&without, 2, x, y), Some(Part::Title), "tiling");
        }
    }

    #[test]
    fn icon_sits_before_the_title_and_leaves_no_gap_when_absent() {
        let content = Rect::new(100, 200, 800, 500);
        let parts = Parts {
            minimize: true,
            icon: true,
        };
        for (bar_h, side) in [(BAR_FULL, 18), (BAR_SLIM, 16)] {
            let g = geometry(content, bar_h, parts);
            let icon = g.icon.unwrap();
            assert_eq!((icon.x, icon.w, icon.h), (112, side, side));
            assert_eq!(icon.y - g.bar.y, (bar_h - side) / 2);
            assert_eq!(g.title.x, icon.x + icon.w + 8);
            // Dragging by the icon moves the window like the title does.
            assert_eq!(
                hit(&g, 2, f64::from(icon.x + 2), f64::from(icon.y + 2)),
                Some(Part::Title)
            );
            let plain = geometry(
                content,
                bar_h,
                Parts {
                    icon: false,
                    ..parts
                },
            );
            assert_eq!((plain.icon, plain.title.x), (None, 112));
        }
        // Too narrow: the icon goes before it would cover the buttons.
        let narrow = geometry(Rect::new(0, 100, 100, 100), BAR_FULL, parts);
        assert_eq!(narrow.icon, None);
    }

    #[test]
    fn hits_buttons_title_and_edges() {
        let g = geometry(Rect::new(100, 200, 800, 500), BAR_FULL, Parts::default());
        let c = (g.close.x + g.close.w / 2, g.close.y + g.close.h / 2);
        assert_eq!(
            hit(&g, 2, c.0 as f64, c.1 as f64),
            Some(Part::Button(Button::Close))
        );
        assert_eq!(hit(&g, 2, 300.0, 180.0), Some(Part::Title));
        // Inside the content: not a decoration.
        assert_eq!(hit(&g, 2, 300.0, 400.0), None);
        // Just outside the right border, mid-height: right edge only.
        let right = hit(&g, 2, 903.0, 400.0);
        assert_eq!(
            right,
            Some(Part::Edge(Edges {
                right: true,
                ..Edges::default()
            }))
        );
        // Below the bottom-left corner: both edges.
        let corner = hit(&g, 2, 99.0, 704.0);
        assert_eq!(
            corner,
            Some(Part::Edge(Edges {
                left: true,
                bottom: true,
                ..Edges::default()
            }))
        );
        // Far away: nothing.
        assert_eq!(hit(&g, 2, 10.0, 10.0), None);
    }

    #[test]
    fn titles_render_and_ellipsise() {
        let Some(font) = load_font() else {
            eprintln!("no UI font installed; skipping");
            return;
        };
        let key = |text: &str, max_w| TitleKey {
            text: text.into(),
            scale: 1.0,
            color: Color::rgb(255, 255, 255),
            max_w,
            px: 13,
        };
        let short = render_title(&font, &key("foot", 400)).unwrap();
        assert!(short.size.0 > 10 && short.size.0 < 60, "{:?}", short.size);
        let long = render_title(&font, &key(&"very long title ".repeat(20), 200)).unwrap();
        assert!(long.size.0 <= 200, "{:?}", long.size);
        assert!(render_title(&font, &key("", 200)).is_none());
    }
}
