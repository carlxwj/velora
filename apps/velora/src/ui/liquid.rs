//! The Liquid Glass UI theme: the server list, the channel list and the chat
//! are separate sheets of dark glass over what is behind the window (which
//! Windows blurs, see `backdrop.rs`) or over a picture, and every menu, popout
//! and dialog is glass over what lies under it.
//!
//! The material (`liquid.glsl`) comes from rust-glass, the library Rustify is
//! drawn with. A sheet sees the wallpaper's own texture, blurred by its
//! mipmaps, so nothing is captured or blurred again from frame to frame; only
//! floating glass copies the bit of window under it, when it is drawn.

use std::cell::RefCell;
use std::sync::Arc;

use eframe::egui::{self, pos2, vec2, Color32, Rect, Shape, TextureId};
use eframe::egui_glow::{self, CallbackFn};
use eframe::glow::{self, HasContext as _};

use crate::style::Theme;

/// Between two sheets, and around them.
pub const GAP: f32 = 8.0;
/// The sheets' corners.
pub const CORNER: f32 = 22.0;

/// `prefs.liquid_picture` for Windows' own wallpaper; empty is no picture (the
/// window is see-through), anything else a file.
pub const DESKTOP: &str = "desktop";
/// What the wallpaper's address starts with, before `prefs.liquid_picture`.
pub const SCHEME: &str = "liquid:";

pub fn on() -> bool {
    super::ui_theme::current() == super::ui_theme::UiTheme::LiquidGlass
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// The server and channel lists, the account card.
    List,
    /// The chat: less see-through, for reading.
    Chat,
    /// The message box, raised from the chat.
    Field,
    /// Menus and dialogs, over whatever is under them.
    Float,
    /// A sheet's edge again over what is on it: pictures end at its corners.
    Edge,
    /// The grabber of a slider or a switch: a clear lens.
    Thumb,
    /// Nothing: what was drawn there is gone, and the window see-through.
    Hole,
}

/// Everything a piece of glass looks like besides where it is. Equal looks
/// share one callback, so that a frame with nothing new compares equal to the
/// last one and isn't drawn again.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Look {
    kind: Kind,
    corner: f32,
    opacity: u8,
    light: bool,
    clear: f32,
    tint: Color32,
    /// The wallpaper and its size (None: what is on the window already).
    picture: Option<(TextureId, [usize; 2])>,
    /// Over the see-through window.
    clear_window: bool,
}

thread_local! {
    static LOOKS: RefCell<Vec<(Look, Arc<CallbackFn>)>> = const { RefCell::new(Vec::new()) };
    static GL: RefCell<Option<Gl>> = const { RefCell::new(None) };
    /// The sheets laid this frame.
    static SHEETS: RefCell<Vec<Rect>> = const { RefCell::new(Vec::new()) };
    /// The sheets of a page laid over the whole app this frame, on its layer.
    static PAGES: RefCell<Vec<(egui::LayerId, Rect)>> = const { RefCell::new(Vec::new()) };
    static PICTURE: std::cell::Cell<Option<(TextureId, [usize; 2])>> = const { std::cell::Cell::new(None) };
    static CLEAR_WINDOW: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// What is behind the glass, set before the window is drawn: a picture, or
/// whatever a see-through window shows.
pub fn set_behind(picture: Option<&egui::TextureHandle>, see_through: bool) {
    CLEAR_WINDOW.set(picture.is_none() && see_through);
    PICTURE.set(picture.map(|p| (p.id(), p.size())));
}

fn callback(look: Look) -> Arc<CallbackFn> {
    LOOKS.with_borrow_mut(|looks| {
        if let Some((_, c)) = looks.iter().find(|(l, _)| *l == look) {
            return c.clone();
        }
        // (A fade or a dragged slider makes a look per step.)
        if looks.len() > 256 {
            looks.clear();
        }
        let c = Arc::new(CallbackFn::new(move |info, painter| paint(&look, &info, painter)));
        looks.push((look, c.clone()));
        c
    })
}

/// A corner of a box whose short side is `short`, under this theme: menus,
/// cards and pictures as round as the sheets they lie on (nested in them, so a
/// little less). Discord's own elsewhere, and for a corner that is square.
pub fn corner(r: f32, short: f32) -> f32 {
    if !on() || r < 2.0 || short < 28.0 {
        r
    } else if short < 60.0 {
        r.max(10.0)
    } else {
        r.max(if r < 6.0 { 12.0 } else { 16.0 })
    }
}

/// [`corner`] for each corner of `rect`.
pub fn corners(c: egui::Rounding, rect: Rect) -> egui::Rounding {
    let short = rect.width().min(rect.height());
    egui::Rounding { nw: corner(c.nw, short), ne: corner(c.ne, short), sw: corner(c.sw, short), se: corner(c.se, short) }
}

/// Glass at `rect`. A plain tint until the picture is there, and where the
/// window can't be see-through.
pub fn shape(rect: Rect, corner: f32, kind: Kind, opacity: f32, t: &Theme) -> Shape {
    let tint = if kind == Kind::Float { t.bg_floating } else { t.bg_primary };
    let picture = if matches!(kind, Kind::Float | Kind::Thumb) { None } else { PICTURE.get() };
    let clear_window = CLEAR_WINDOW.get();
    if !matches!(kind, Kind::Float | Kind::Thumb) && picture.is_none() && !clear_window {
        return Shape::rect_filled(rect, corner, tint);
    }
    let opacity = (opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
    Shape::Callback(egui::PaintCallback { rect, callback: callback(Look { kind, corner, opacity, light: t.light, clear: t.glass_clear, tint, picture, clear_window }) })
}

/// One of the window's sheets, under everything drawn after it.
pub fn sheet(ctx: &egui::Context, rect: Rect, kind: Kind, t: &Theme) {
    if rect.width() > 1.0 && rect.height() > 1.0 {
        ctx.layer_painter(egui::LayerId::background()).add(shape(rect, CORNER, kind, 1.0, t));
        SHEETS.with_borrow_mut(|s| {
            // (A frame laid out twice lays its sheets twice.)
            if !s.contains(&rect) {
                s.push(rect);
            }
        });
    }
}

/// A page over the whole app (Server Settings): what is behind the window
/// again, which hides the app, and two sheets on it. False where there is
/// nothing behind it.
pub fn page(ui: &egui::Ui, side: Rect, content: Rect, t: &Theme) -> bool {
    let all = side.union(content);
    if let Some((id, [w, h])) = PICTURE.get() {
        let screen = ui.ctx().screen_rect();
        // (As `paint_wallpaper` lays it.)
        let scale = (screen.width() / w as f32).max(screen.height() / h as f32);
        let size = vec2(w as f32, h as f32) * scale;
        let at = |p: egui::Pos2| pos2(0.5, 0.5) + (p - screen.center()) / size;
        ui.painter().image(id, all, Rect::from_min_max(at(all.min), at(all.max)), Color32::WHITE);
    } else if CLEAR_WINDOW.get() {
        ui.painter().add(shape(all, 0.0, Kind::Hole, 1.0, t));
    } else {
        return false;
    }
    let side = Rect::from_min_max(side.min + vec2(GAP, 0.0), side.max - vec2(GAP / 2.0, GAP));
    let content = Rect::from_min_max(content.min + vec2(GAP / 2.0, 0.0), content.max - vec2(GAP, GAP));
    for (rect, kind) in [(side, Kind::List), (content, Kind::Chat)] {
        ui.painter().add(shape(rect, CORNER, kind, 1.0, t));
        PAGES.with_borrow_mut(|p| p.push((ui.layer_id(), rect)));
    }
    true
}

/// `fill` as a share of `solid`: how far a popout that eases in or out is
/// there. None for another colour.
fn share(fill: Color32, solid: Color32) -> Option<f32> {
    if fill.a() == 0 || solid.a() != 255 {
        return None;
    }
    let k = fill.a() as f32 / 255.0;
    let near = |a: u8, b: u8| (a as f32 - b as f32 * k).abs() <= 2.0;
    (near(fill.r(), solid.r()) && near(fill.g(), solid.g()) && near(fill.b(), solid.b())).then_some(k)
}

/// `fill` as a share of one of the theme's solid surfaces.
fn surface(fill: Color32, t: &Theme) -> Option<f32> {
    [t.bg_floating, t.surface_high, t.bg_primary, t.bg_secondary, t.bg_secondary_alt, t.bg_tertiary, t.input_bg].into_iter().find_map(|s| share(fill, s))
}

/// What a card on glass is filled with.
fn lighter(t: &Theme) -> Color32 {
    let v = if t.light { 0 } else { 255 };
    crate::style::rgba(v, v, v, 20)
}

/// Every menu, popout, tooltip and dialog drawn this frame turns to glass: one
/// pass over the frame's shapes, as `ui_theme::round_into_pills` does, rather
/// than the theme in each of the places that open one. A box inside one that
/// already is glass, or on one of the window's sheets, only lightens it, unless
/// it has a shadow: that one floats over what it covers.
pub fn frost(ctx: &egui::Context, t: &Theme) {
    let mut layers: Vec<egui::LayerId> = ctx.memory(|m| m.layer_ids().collect());
    if !layers.contains(&egui::LayerId::background()) {
        layers.push(egui::LayerId::background());
    }
    let pages = PAGES.take();
    let sheets = SHEETS.take();
    ctx.graphics_mut(|g| {
        for layer in layers {
            let Some(list) = g.get_mut(layer) else { continue };
            let mut done = if layer.order == egui::Order::Background { vec![Rect::EVERYTHING] } else { pages.iter().filter(|(l, _)| *l == layer).map(|(_, r)| *r).collect() };
            let (mut shadow, mut track) = (None, None);
            for i in 0..list.next_idx().0 {
                list.mutate_shape(egui::layers::ShapeIdx(i), |s| {
                    if layer.order == egui::Order::Background && sheets.iter().any(|r| divides(&s.shape, *r)) {
                        s.shape = Shape::Noop;
                    }
                    frost_shape(&mut s.shape, s.clip_rect, &mut done, &mut shadow, &mut track, t);
                });
            }
        }
    });
    if PICTURE.get().is_some() || CLEAR_WINDOW.get() {
        let edges = sheets.into_iter().map(|r| shape(r, CORNER, Kind::Edge, 1.0, t));
        ctx.layer_painter(egui::LayerId::background()).extend(edges);
    }
}

/// A hairline from one edge of a sheet, under its header or along the member
/// list: a sheet of glass is one piece.
fn divides(shape: &Shape, sheet: Rect) -> bool {
    let Shape::LineSegment { points: [a, b], stroke } = shape else { return false };
    let near = |x: f32, y: f32| (x - y).abs() <= 2.0;
    stroke.width <= 1.5
        && a.distance(*b) > 150.0
        && sheet.expand(2.0).contains_rect(Rect::from_two_pos(*a, *b))
        && if a.y == b.y { near(a.x, sheet.left()) || near(b.x, sheet.right()) } else { a.x == b.x && near(b.y, sheet.bottom()) }
}

/// True when `shape` itself became glass. `shadow` is the size of the last
/// shadow drawn, which the box it belongs to follows.
fn frost_shape(shape: &mut Shape, clip: Rect, done: &mut Vec<Rect>, shadow: &mut Option<egui::Vec2>, track: &mut Option<Rect>, t: &Theme) -> bool {
    if let Shape::Rect(r) = shape {
        let c = r.rounding;
        // (What a grabber may belong to: a slider's bar or a switch.)
        let (w, h) = (r.rect.width(), r.rect.height());
        if r.blur_width == 0.0 && w.max(h) >= 12.0 && (w.min(h) <= 10.0 || (w <= 64.0 && (16.0..=32.0).contains(&h) && c.nw >= h / 2.0 - 1.0)) {
            *track = Some(r.rect);
        }
        r.rounding = corners(c, r.rect);
        // (An embed's coloured edge: its ends would stick out of the corners.)
        if r.rect.width() <= 6.0 && r.rect.height() > 24.0 && c.nw >= 3.0 && c.ne == 0.0 {
            r.rect = r.rect.shrink2(vec2(0.0, (r.rect.height() / 4.0).min(12.0)));
            r.rounding = egui::Rounding::same(r.rect.width() / 2.0);
        }
    }
    match shape {
        Shape::Vec(shapes) => {
            let mut any = false;
            for s in shapes.iter_mut() {
                any |= frost_shape(s, clip, done, shadow, track, t);
            }
            // (The glass brings its own shadow, and would show this one inside.)
            if any {
                shapes.retain(|s| !matches!(s, Shape::Rect(r) if r.blur_width > 0.0));
            }
            false
        }
        Shape::Rect(r) if r.blur_width > 0.0 => {
            *shadow = Some(r.rect.size());
            false
        }
        Shape::Rect(r) if r.fill_texture_id == TextureId::default() && r.rect.width().min(r.rect.height()) >= 20.0 => {
            let Some(k) = surface(r.fill, t) else { return false };
            let c = r.rounding;
            // (A page's own background: the sheet is one already.)
            if done.first() == Some(&Rect::EVERYTHING) && c == egui::Rounding::ZERO && r.rect.width().min(r.rect.height()) > 250.0 {
                r.fill = Color32::TRANSPARENT;
                return false;
            }
            let round = c.nw > 0.0 && c.ne > 0.0 && c.sw > 0.0 && c.se > 0.0;
            let floats = round && shadow.take().is_some_and(|s| (s - r.rect.size()).abs().max_elem() <= 8.0);
            if !floats && done.iter().any(|d| d.expand(1.0).contains_rect(r.rect.intersect(clip))) {
                r.fill = lighter(t).gamma_multiply(k);
                return false;
            }
            // (Only a box round on every side stands alone.)
            if !round {
                return false;
            }
            done.push(r.rect);
            *shape = self::shape(r.rect, c.nw, Kind::Float, k, t);
            true
        }
        // (A grabber.)
        Shape::Circle(c) if c.fill == Color32::WHITE && (5.5..=10.5).contains(&c.radius) => {
            if let Some(r) = track.and_then(|track| thumb(c.center, c.radius, track)) {
                *shape = self::shape(r, r.width().min(r.height()) / 2.0, Kind::Thumb, 1.0, t);
            }
            false
        }
        // (Round buttons; the ring that cuts a status dot out of a picture stays.)
        Shape::Circle(c) if c.radius >= 12.0 => {
            if let Some(k) = surface(c.fill, t) {
                c.fill = lighter(t).gamma_multiply(k);
            }
            false
        }
        _ => false,
    }
}

/// Where a grabber drawn as a circle on `track` goes as a capsule: along a
/// slider's bar, inside a switch. None where the circle isn't on the track.
fn thumb(center: egui::Pos2, radius: f32, track: Rect) -> Option<Rect> {
    if !track.expand(radius + 2.0).contains(center) {
        return None;
    }
    if track.width().min(track.height()) > 10.0 {
        let inside = track.shrink(2.0);
        let half = vec2((radius * 1.4).min(inside.width() / 2.0), inside.height() / 2.0);
        let x = center.x.clamp(inside.left() + half.x, inside.right() - half.x);
        return Some(Rect::from_center_size(pos2(x, track.center().y), half * 2.0));
    }
    let (long, short) = (radius * 3.4, radius * 2.2);
    Some(Rect::from_center_size(center, if track.height() > track.width() { vec2(short, long) } else { vec2(long, short) }))
}

/// What the driver holds for the glass.
struct Gl {
    /// The context it belongs to.
    context: *const glow::Context,
    program: glow::Program,
    vao: glow::VertexArray,
    /// The window under a piece of floating glass.
    under: glow::Texture,
    /// The painter's textures are sRGB ones, which are read as linear light
    /// (as `egui_glow::Painter::new` decides it).
    srgb: bool,
}

impl Gl {
    fn new(gl: &Arc<glow::Context>) -> Result<Self, String> {
        let version = egui_glow::ShaderVersion::get(gl).version_declaration();
        // SAFETY: plain OpenGL calls with the window's context current, as it
        // is whenever a paint callback runs.
        #[allow(unsafe_code)]
        unsafe {
            let program = gl.create_program()?;
            let vertex = "void main() { vec2 p = vec2(gl_VertexID & 1, gl_VertexID >> 1); gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0); }";
            for (kind, source) in [(glow::VERTEX_SHADER, vertex), (glow::FRAGMENT_SHADER, include_str!("liquid.glsl"))] {
                let shader = gl.create_shader(kind)?;
                gl.shader_source(shader, &format!("{version}{source}"));
                gl.compile_shader(shader);
                if !gl.get_shader_compile_status(shader) {
                    return Err(gl.get_shader_info_log(shader));
                }
                gl.attach_shader(program, shader);
                gl.delete_shader(shader);
            }
            gl.link_program(program);
            if !gl.get_program_link_status(program) {
                return Err(gl.get_program_info_log(program));
            }
            let under = gl.create_texture()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(under));
            for (name, value) in [
                (glow::TEXTURE_MIN_FILTER, glow::LINEAR_MIPMAP_LINEAR),
                (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
            ] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, name, value as i32);
            }
            // (As the painter's mipmapped textures: the shader makes up for it.)
            gl.tex_parameter_f32(glow::TEXTURE_2D, glow::TEXTURE_LOD_BIAS, -0.5);
            Ok(Self { context: Arc::as_ptr(gl), program, vao: gl.create_vertex_array()?, under, srgb: gl.supported_extensions().iter().any(|e| e.contains("sRGB")) })
        }
    }
}

fn paint(look: &Look, info: &egui::PaintCallbackInfo, painter: &egui_glow::Painter) {
    let gl = painter.gl();
    GL.with_borrow_mut(|held| {
        if held.as_ref().is_none_or(|h| h.context != Arc::as_ptr(gl)) {
            match Gl::new(gl) {
                Ok(new) => *held = Some(new),
                Err(e) => {
                    static ONCE: std::sync::Once = std::sync::Once::new();
                    ONCE.call_once(|| log::error!("liquid glass: {e}"));
                    return;
                }
            }
        }
        if let Some(held) = held {
            draw(held, look, info, painter);
        }
    });
}

fn draw(held: &Gl, look: &Look, info: &egui::PaintCallbackInfo, painter: &egui_glow::Painter) {
    let gl = painter.gl();
    let ppp = info.pixels_per_point;
    let [w, h] = info.screen_size_px.map(|v| v as f32);
    let r = info.viewport * ppp;
    let clear = look.clear;
    let mix = |a: f32, b: f32| a + (b - a) * clear;
    // (No shadow under a sheet: `Edge` puts its corners back from the picture
    // alone, and would cut its neighbours' shadows square.)
    let (blur, bend, bright, tint, shadow) = match look.kind {
        Kind::Edge | Kind::List => (14.0, (26.0, 18.0), mix(0.22, 0.62), mix(0.55, 0.05), (0.0, 1.0)),
        Kind::Chat => (22.0, (30.0, 20.0), mix(0.18, 0.50), mix(0.65, 0.10), (0.0, 1.0)),
        Kind::Field => (10.0, (16.0, 12.0), mix(0.28, 0.70), mix(0.45, 0.0), (0.10, 8.0)),
        Kind::Float => (16.0, (28.0, 20.0), mix(0.32, 0.76), mix(0.55, 0.10), (0.34, 26.0)),
        Kind::Thumb => (0.8, (9.0, 8.0), 1.0, 0.30, (0.30, 5.0)),
        Kind::Hole => (0.0, (0.0, 1.0), 1.0, 0.0, (0.0, 1.0)),
    };
    // (Over the see-through window the tint is all there is to a sheet.)
    let tint = match look.kind {
        _ if !look.clear_window => tint,
        Kind::List | Kind::Edge => mix(0.82, 0.18),
        Kind::Chat => mix(0.88, 0.28),
        Kind::Field => 0.07,
        Kind::Float => mix(0.95, 0.60),
        Kind::Thumb => tint,
        Kind::Hole => 0.0,
    };
    // (Light glass: from this up to white.)
    let range = if look.kind == Kind::Thumb { (0.0, 1.0) } else if look.light { (1.0 - bright * 0.6, 1.0) } else { (if look.kind == Kind::Field { 0.10 } else { 0.05 }, bright) };
    let (texture, map) = match look.picture {
        Some((id, [tw, th])) => {
            let Some(texture) = painter.texture(id) else { return };
            // The wallpaper covers the window (`paint_wallpaper`).
            let scale = (w / tw as f32).max(h / th as f32);
            let shown = vec2(w / (tw as f32 * scale), h / (th as f32 * scale));
            (texture, [shown.x / w, shown.y / h, 0.5 - shown.x / 2.0, 0.5 - shown.y / 2.0])
        }
        // (A sheet over the see-through window looks at nothing.)
        None if !matches!(look.kind, Kind::Float | Kind::Thumb) => (held.under, [0.0; 4]),
        None => {
            let seen = r.expand((bend.0 + blur * 2.0) * ppp).intersect(Rect::from_min_size(pos2(0.0, 0.0), vec2(w, h)));
            let (x, y) = (seen.left().floor(), (h - seen.bottom()).floor());
            let (cw, ch) = (seen.width().ceil().min(w - x), seen.height().ceil().min(h - y));
            if cw < 1.0 || ch < 1.0 {
                return;
            }
            // SAFETY: as in `Gl::new`; the part copied lies inside the window.
            #[allow(unsafe_code)]
            unsafe {
                gl.active_texture(glow::TEXTURE0);
                gl.bind_texture(glow::TEXTURE_2D, Some(held.under));
                gl.copy_tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8, x as i32, y as i32, cw as i32, ch as i32, 0);
                gl.generate_mipmap(glow::TEXTURE_2D);
            }
            // (The copy's rows run upwards.)
            (held.under, [1.0 / cw, -1.0 / ch, -x / cw, (h - y) / ch])
        }
    };
    let own = if look.kind == Kind::Thumb { Color32::WHITE } else if look.clear_window && look.kind == Kind::Field { if look.light { Color32::BLACK } else { Color32::WHITE } } else if look.clear_window && !look.light { look.tint.lerp_to_gamma(Color32::from_rgb(214, 220, 236), 0.24) } else { look.tint };
    let tint_rgb = [own.r(), own.g(), own.b()].map(|c| c as f32 / 255.0);
    // SAFETY: as in `Gl::new`. The painter sets its own state again after a
    // callback (`prepare_painting`).
    #[allow(unsafe_code)]
    unsafe {
        gl.viewport(0, 0, w as i32, h as i32);
        gl.use_program(Some(held.program));
        gl.bind_vertex_array(Some(held.vao));
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        gl.blend_func_separate(glow::ONE, glow::ONE_MINUS_SRC_ALPHA, glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
        // Only the glass and its shadow, within the clip rect.
        let clip = info.clip_rect_in_pixels();
        let reach = shadow.1 * 3.0 * ppp;
        let (x0, x1) = ((r.left() - reach).floor() as i32, (r.right() + reach).ceil() as i32);
        let (y0, y1) = ((h - r.bottom() - reach).floor() as i32, (h - r.top() + reach).ceil() as i32);
        let (x0, x1) = (x0.max(clip.left_px), x1.min(clip.left_px + clip.width_px));
        let (y0, y1) = (y0.max(clip.from_bottom_px), y1.min(clip.from_bottom_px + clip.height_px));
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        gl.scissor(x0, y0, x1 - x0, y1 - y0);
        let at = |name| gl.get_uniform_location(held.program, name);
        gl.uniform_1_i32(at("u_backdrop").as_ref(), 0);
        gl.uniform_2_f32(at("u_screen").as_ref(), w, h);
        gl.uniform_4_f32(at("u_map").as_ref(), map[0], map[1], map[2], map[3]);
        gl.uniform_4_f32(at("u_rect").as_ref(), r.left(), r.top(), r.right(), r.bottom());
        gl.uniform_1_f32(at("u_ppp").as_ref(), ppp);
        gl.uniform_1_f32(at("u_radius").as_ref(), look.corner * ppp);
        gl.uniform_1_f32(at("u_opacity").as_ref(), look.opacity as f32 / 255.0);
        gl.uniform_1_f32(at("u_dark").as_ref(), if look.light { 0.0 } else { 1.0 });
        gl.uniform_1_f32(at("u_blur").as_ref(), blur * ppp);
        gl.uniform_2_f32(at("u_bend").as_ref(), bend.0 * ppp, bend.1 * ppp);
        gl.uniform_2_f32(at("u_range").as_ref(), range.0, range.1);
        gl.uniform_4_f32(at("u_tint").as_ref(), tint_rgb[0], tint_rgb[1], tint_rgb[2], tint);
        gl.uniform_2_f32(at("u_shadow").as_ref(), shadow.0, shadow.1 * ppp);
        let linear = held.srgb && look.picture.is_some();
        gl.uniform_1_f32(at("u_linear").as_ref(), if linear { 1.0 } else { 0.0 });
        // (A sheet's outline is `Edge`'s, over what lies on it.)
        let rim = match look.kind {
            Kind::List | Kind::Chat | Kind::Hole => 0.0,
            Kind::Edge => 0.28,
            Kind::Field => 0.22,
            Kind::Float => 0.40,
            Kind::Thumb => 1.0,
        };
        gl.uniform_1_f32(at("u_rim").as_ref(), rim);
        gl.uniform_1_f32(at("u_clear").as_ref(), if look.clear_window { 1.0 } else { 0.0 });
        let pass = |pass: f32| {
            gl.uniform_1_f32(at("u_pass").as_ref(), pass);
            gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
        };
        if look.clear_window && matches!(look.kind, Kind::Float | Kind::Thumb | Kind::Hole) {
            // What was there goes first: the glass is see-through itself.
            gl.blend_func(glow::ZERO, glow::ONE_MINUS_SRC_ALPHA);
            pass(2.0);
            gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
        }
        match look.kind {
            Kind::Hole => {}
            Kind::Edge => {
                if look.clear_window {
                    // (The corners turn see-through again.)
                    gl.blend_func_separate(glow::ONE, glow::ONE_MINUS_SRC_ALPHA, glow::ZERO, glow::ONE_MINUS_SRC_ALPHA);
                }
                pass(1.0);
            }
            _ => pass(0.0),
        }
    }
}

/// The picture file named by `prefs.liquid_picture` (None: no picture).
pub fn picture_file(which: &str) -> Option<std::path::PathBuf> {
    match which {
        "" => None,
        // (Windows keeps the wallpaper in use here, whatever it was made from.)
        DESKTOP => Some(std::path::PathBuf::from(std::env::var_os("APPDATA")?).join(r"Microsoft\Windows\Themes\TranscodedWallpaper")),
        file => Some(file.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grabbers_stay_on_their_track() {
        let switch = Rect::from_min_size(pos2(100.0, 100.0), vec2(40.0, 24.0));
        for x in [112.0, 128.0] {
            assert!(switch.contains_rect(thumb(pos2(x, 112.0), 9.0, switch).unwrap()));
        }
        let bar = Rect::from_min_size(pos2(0.0, 50.0), vec2(200.0, 4.0));
        let at = thumb(pos2(80.0, 52.0), 8.0, bar).unwrap();
        assert!(at.width() > at.height() && at.center() == pos2(80.0, 52.0));
        assert!(thumb(pos2(80.0, 90.0), 8.0, bar).is_none());
    }

    #[test]
    fn only_a_line_from_a_sheets_edge_divides_it() {
        let sheet = Rect::from_min_max(pos2(100.0, 40.0), pos2(900.0, 700.0));
        let line = |a, b| Shape::line_segment([a, b], egui::Stroke::new(1.0_f32, Color32::WHITE));
        assert!(divides(&line(pos2(100.0, 88.0), pos2(900.0, 88.0)), sheet));
        assert!(divides(&line(pos2(700.0, 88.0), pos2(700.0, 700.0)), sheet));
        assert!(!divides(&line(pos2(116.0, 300.0), pos2(884.0, 300.0)), sheet));
        assert!(!divides(&line(pos2(100.0, 88.0), pos2(160.0, 88.0)), sheet));
    }

    #[test]
    fn popouts_turn_to_glass_and_their_cards_only_lighten() {
        let t = Theme::preset("dark");
        let menu = Rect::from_min_size(pos2(10.0, 10.0), vec2(200.0, 300.0));
        let shadow = egui::epaint::Shadow { offset: vec2(0.0, 6.0), blur: 20.0, spread: 0.0, color: Color32::from_black_alpha(100) };
        let frame = egui::Frame::none().fill(t.bg_floating).rounding(8.0).shadow(shadow);
        let mut done = Vec::new();
        let mut popout = frame.paint(menu);
        let mut shade = None;
        frost_shape(&mut popout, Rect::EVERYTHING, &mut done, &mut shade, &mut None, &t);
        let Shape::Vec(left) = &popout else { panic!("a frame with a shadow") };
        assert!(matches!(left.as_slice(), [Shape::Callback(c)] if c.rect == menu), "glass, without the frame's shadow");
        let mut card = Shape::rect_filled(menu.shrink(20.0), 8.0, t.surface_high);
        assert!(!frost_shape(&mut card, Rect::EVERYTHING, &mut done, &mut shade, &mut None, &t));
        assert!(matches!(&card, Shape::Rect(r) if r.fill.a() < 30));
        // A bar with a shadow over the popout's own content is glass again.
        let mut bar = frame.paint(menu.shrink(30.0));
        frost_shape(&mut bar, Rect::EVERYTHING, &mut done, &mut shade, &mut None, &t);
        assert!(matches!(&bar, Shape::Vec(v) if matches!(v.as_slice(), [Shape::Callback(_)])));
        // Another colour, and a box that joins something, stay as they are.
        for mut other in [Shape::rect_filled(Rect::from_min_size(pos2(400.0, 0.0), vec2(90.0, 90.0)), 8.0, t.accent), Shape::rect_filled(Rect::from_min_size(pos2(400.0, 0.0), vec2(90.0, 90.0)), 0.0, t.bg_floating)] {
            let was = other.clone();
            frost_shape(&mut other, Rect::EVERYTHING, &mut done, &mut shade, &mut None, &t);
            assert_eq!(was, other);
        }
    }

    #[test]
    fn equal_glass_is_the_same_shape() {
        // (Else every frame would count as new and be drawn again.)
        let t = Theme::preset("dark");
        let r = Rect::from_min_size(pos2(0.0, 0.0), vec2(50.0, 50.0));
        assert_eq!(shape(r, 14.0, Kind::Float, 1.0, &t), shape(r, 14.0, Kind::Float, 1.0, &t));
        assert_ne!(shape(r, 14.0, Kind::Float, 1.0, &t), shape(r, 14.0, Kind::Float, 0.5, &t));
    }

    #[test]
    fn a_fading_popout_is_recognised() {
        let solid = Color32::from_rgb(40, 44, 52);
        assert_eq!(share(solid, solid), Some(1.0));
        assert!(share(solid.gamma_multiply(0.5), solid).is_some_and(|k| (k - 0.5).abs() < 0.01));
        assert_eq!(share(Color32::from_rgb(90, 44, 52), solid), None);
    }
}
