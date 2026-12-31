//! The LiquidGlass plugin: RustCord drawn as polished glass.
//!
//! No screen draws glass itself. Like `ui_theme::round_into_pills`, one pass
//! at the end of each frame ([`end_frame`]) goes over the shapes the UI has
//! painted and puts a [`gpu::Pane`] in place of every surface: panels, cards,
//! menus, buttons, fields, highlights. So new screens are glass too. What the
//! pass can't tell by looking is said by the code that paints it: [`panel`]
//! for the window's big surfaces, [`mark`] for call tiles and the like.
//!
//! - A solid surface stays solid: the pane shows what lies behind its *layer*,
//!   blurred, never what the surface covers. (A spoiler stays one.)
//! - Anything translucent (a hovered row) becomes a film of light over what
//!   is there.
//! - Text, pictures and icons are left as they are.
//!
//! Light moves without the UI running: the shaders read the time and the
//! pointer as they draw (see `gpu::Air`), and `video::keep_ticking` has the
//! last frame drawn again. With nothing moving, no frame is drawn at all.

pub(crate) mod badges;
mod colours;
pub(crate) mod effects;
pub(crate) mod bio;
mod control;
mod eyes;
pub mod gpu;
mod picker;
pub mod shelf;
mod stickers;
pub mod net;
mod pins;
pub mod studio;
pub mod updates;

pub use badges::{wear, WORN};
pub use control::{colours_button, countdown, ControlCentre};

use super::motion::{self, Spring};
use crate::app::RustCord;
use crate::style::Theme;
use eframe::egui::{self, emath::TSTransform, pos2, vec2, Color32, Id, LayerId, Order, Pos2, Rect, Rounding, Shape, Vec2};
use egui::epaint::{CircleShape, RectShape};
use gpu::{Air, Behind, Callbacks, Fall, Flight, Op, Pane, Pulse};
use rencord::plugins::liquid_glass::{self as model, Background, CardColors, Falling, Look, Own, Part, Piece, Place, ProfileLook, Scene, Speaks, Tiles, Worn};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::LazyLock;

/// The plugin is on and this computer can draw it.
static ACTIVE: AtomicBool = AtomicBool::new(false);

pub fn active() -> bool {
    ACTIVE.load(Relaxed)
}

pub(super) fn hash(of: &impl std::hash::Hash) -> u64 {
    use std::hash::{DefaultHasher, Hasher};
    let mut h = DefaultHasher::new();
    of.hash(&mut h);
    h.finish()
}

/// Something the pass is told about: the shape with this very rect.
#[derive(Clone, Copy)]
struct Mark {
    rect: Rect,
    part: Part,
    pulse: Pulse,
    /// How strongly the pulse shows.
    strength: f32,
}

/// The highlight under the pointer on its way from one row to the next.
#[derive(Clone, Copy)]
struct Flow {
    layer: LayerId,
    from: Rect,
    to: Rect,
    since: f64,
}

/// The button the pointer pulls at.
#[derive(Clone, Copy)]
struct Pull {
    id: Id,
    offset: Vec2,
    at: f64,
}

/// What each window has of its own.
#[derive(Default)]
struct Window {
    callbacks: Callbacks,
    flow: Option<Flow>,
    pull: Option<Pull>,
    /// The backgrounds it had in the last frame.
    scenes: u64,
}

#[derive(Default)]
struct State {
    look: Look,
    parts: HashMap<Part, Own>,
    windows: HashMap<u64, Window>,
    marks: Vec<Mark>,
    painted: Vec<LayerId>,
    /// This frame's panels, for what lies on them.
    panels: Vec<(Rect, Part)>,
    /// The page in the chat's place and in Settings, and when each came.
    pages: [(u64, f64); 2],
    /// Where the pointer was, and when it last moved.
    pointer: (Option<Pos2>, f64),
    ticker: Option<egui::TextureHandle>,
    /// What the background was kept as (see `gpu::Op::Keep`).
    scenes: Vec<(Rect, u64)>,
    /// Somebody talks, or the microphone is on.
    talking: bool,
    /// Something moves around who talks.
    voices: bool,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
    /// The pictures of your own that fall, side by side: their files, and
    /// how many of them could be read.
    static OWN: RefCell<(Vec<String>, Option<Strip>)> = const { RefCell::new((Vec::new(), None)) };
}

/// Pictures side by side: your own, the emoji that fall, and those around who
/// talks (each: how many).
struct Strip {
    texture: egui::TextureHandle,
    counts: [u32; 3],
}

impl Strip {
    /// Those in the groups `from..to`, as `Fall::own` has them.
    fn part(&self, from: usize, to: usize) -> Option<(egui::TextureId, u32, u32, u32)> {
        let sum = |c: &[u32]| c.iter().sum::<u32>();
        let (first, n) = (sum(&self.counts[..from]), sum(&self.counts[from..to]));
        (n > 0).then(|| (self.texture.id(), sum(&self.counts), first, n))
    }
}

/// A picture of your own is this wide and high.
pub const OWN_PX: u32 = 128;

/// The pictures the look uses as one texture.
fn load_own(ctx: &egui::Context, look: &Look) {
    let groups = [look.falling.own.clone(), look.falling.stickers.iter().cloned().collect(), look.speaks_stickers.iter().cloned().collect::<Vec<_>>()];
    let names = groups.join(&String::from("/"));
    OWN.with_borrow_mut(|own| {
        if own.0 == names {
            return;
        }
        let read = |name: &String| {
            let bytes = std::fs::read(super::person_look::dir()?.join(name)).ok()?;
            Some(image::imageops::thumbnail(&crate::net_images::decode_limited(&bytes).ok()?.to_rgba8(), OWN_PX, OWN_PX))
        };
        let groups = [groups[0].iter().filter_map(read).collect(), stickers::pictures(&groups[1], OWN_PX), stickers::pictures(&groups[2], OWN_PX)];
        let counts = groups.each_ref().map(|g: &Vec<image::RgbaImage>| g.len() as u32);
        let pictures = groups.concat();
        let n = pictures.len() as u32;
        let mut all = image::RgbaImage::new((n * OWN_PX).max(1), OWN_PX);
        for (i, picture) in pictures.iter().enumerate() {
            image::imageops::replace(&mut all, picture, i64::from(i as u32 * OWN_PX), 0);
        }
        let pixels = egui::ColorImage::from_rgba_unmultiplied([all.width() as usize, all.height() as usize], all.as_raw());
        *own = (names, (n > 0).then(|| Strip { texture: ctx.load_texture("glass-own", pixels, egui::TextureOptions::LINEAR), counts }));
    });
}

fn window(ctx: &egui::Context) -> u64 {
    ctx.viewport_id().0.value()
}

/// `op` as a shape of this window's.
fn callback(windows: &mut HashMap<u64, Window>, ctx: &egui::Context, op: Op) -> Shape {
    let id = window(ctx);
    windows.entry(id).or_default().callbacks.shape(id, op)
}

fn rgb([r, g, b]: model::Rgb) -> Color32 {
    Color32::from_rgb(r, g, b)
}

fn direction(degrees: f32) -> Vec2 {
    let a = degrees.to_radians();
    vec2(a.sin(), -a.cos())
}

/// Say that the shape painted with this `rect` belongs to `part`.
pub fn mark(rect: Rect, part: Part, pulse: Pulse, strength: f32) {
    if active() {
        STATE.with_borrow_mut(|s| s.marks.push(Mark { rect, part, pulse, strength }));
    }
}

/// The corners of a call's tile: `plain` without the plugin. (The pictures in
/// it have them too, so the pass leaves them as they are.)
pub fn tile_corner(plain: f32) -> f32 {
    if !active() {
        return plain;
    }
    STATE.with_borrow(|s| plain * s.parts.get(&Part::Calls).and_then(|p| p.radius).unwrap_or(100.0) / 100.0)
}

/// The colour of `person`'s tile in a call: `theirs` unless another was picked.
pub fn tile_color(person: u64, theirs: Color32) -> Color32 {
    if !active() {
        return theirs;
    }
    STATE.with_borrow(|s| match (s.look.people.get(&person), s.look.tiles) {
        (Some(c), _) => rgb(*c),
        (_, Tiles::Theirs) => theirs,
        (_, Tiles::One) => rgb(s.look.tile_colors[0]),
        (_, Tiles::Four) => rgb(s.look.tile_colors[hash(&person) as usize % 4]),
    })
}

/// The glass itself shows who talks.
pub fn shows_voice() -> bool {
    active() && STATE.with_borrow(|s| s.look.speaks != Speaks::Ring && s.parts.get(&Part::Calls).is_some_and(|p| !p.off))
}

/// The `i`th picture of your own: where it is on which texture.
fn own_picture(i: usize) -> Option<(egui::TextureId, Rect)> {
    OWN.with_borrow(|o| {
        let strip = o.1.as_ref().filter(|s| (i as u32) < s.counts[0])?;
        let (i, n) = (i as f32, strip.counts.iter().sum::<u32>() as f32);
        Some((strip.texture.id(), Rect::from_min_max(pos2(i / n, 0.0), pos2((i + 1.0) / n, 1.0))))
    })
}

/// Keeps the picture at `path` as one of your own: its file's name.
fn add_own(path: &std::path::Path) -> Result<String, String> {
    if std::fs::metadata(path).map_err(|e| e.to_string())?.len() > 16 << 20 {
        return Err(crate::i18n::trf("it is larger than {n} MB", &[("n", &16)]));
    }
    super::person_look::keep_picture("shape", &squared(&std::fs::read(path).map_err(|e| e.to_string())?)?)
}

/// A picture's file as a PNG of [`OWN_PX`]: the whole of it, in the middle.
fn squared(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let decode = || crate::net_images::decode_limited(bytes).map_err(|_| crate::i18n::tr("it isn't a picture RustCord can show").to_owned());
    let picture = crate::net_images::survive_panic("chosen picture", decode)?.resize(OWN_PX, OWN_PX, image::imageops::FilterType::Lanczos3).to_rgba8();
    let mut square = image::RgbaImage::new(OWN_PX, OWN_PX);
    image::imageops::replace(&mut square, &picture, i64::from((OWN_PX - picture.width()) / 2), i64::from((OWN_PX - picture.height()) / 2));
    let mut png = Vec::new();
    square.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).map_err(|e| e.to_string())?;
    Ok(png)
}

/// What moves around the picture `av` of somebody who talks.
pub fn around(p: &egui::Painter, av: Rect, strength: f32) {
    if active() {
        let speaks = STATE.with_borrow(|s| s.look.speaks);
        voice(p, av, strength, speaks);
    }
}

/// Which of `count` words comes up: another each time somebody starts to talk
/// after a pause, and they stay a moment after. `now` in seconds.
#[derive(Clone, Copy, Default)]
struct Saying {
    turn: usize,
    last: Option<f64>,
}

impl Saying {
    const PAUSE: f64 = 2.5;
    const STAYS: f64 = 1.2;

    /// Whether they are up now.
    fn hear(&mut self, talks: bool, now: f64) -> bool {
        if talks {
            if self.last.is_some_and(|l| now - l > Self::PAUSE) {
                self.turn += 1;
            }
            self.last = Some(now);
        }
        self.last.is_some_and(|l| now - l < Self::STAYS)
    }
}

/// Your words over the picture `av` of `person`, within `within`, while they talk.
pub fn says(ui: &egui::Ui, within: Rect, av: Rect, person: u64, name: &str, talks: bool) {
    if !active() {
        return;
    }
    let words = STATE.with_borrow(|s| s.look.speaks_words.clone());
    if words.is_empty() {
        return;
    }
    let (ctx, id) = (ui.ctx().clone(), egui::Id::new(("glass_says", person)));
    let now = ctx.input(|i| i.time);
    let mut saying = ctx.data(|d| d.get_temp::<Saying>(id)).unwrap_or_default();
    let up = saying.hear(talks, now);
    ctx.data_mut(|d| d.insert_temp(id, saying));
    if up {
        ctx.request_repaint_after(std::time::Duration::from_millis(200));
    }
    let moves = !super::REDUCED_MOTION.load(std::sync::atomic::Ordering::Relaxed);
    let s = ctx.animate_bool_with_time(id.with("up"), up, if moves { 0.22 } else { 0.0 });
    if s <= 0.0 {
        return;
    }
    let text = crate::i18n::tr(&words[(person as usize).wrapping_add(saying.turn) % words.len()]).replace("{name}", name);
    let font = crate::style::medium(14.0);
    let text = super::elide_text_emoji(ui, &text, &font, (within.width() - 40.0).clamp(40.0, 260.0));
    let wide = super::text_emoji_width(ui, &text, &font);
    let size = vec2(wide + 24.0, 30.0);
    // Over their head, or as near to it as there is room.
    let middle = pos2(av.center().x, (av.top() - 24.0 - 5.0 * s).max(within.top() + 6.0 + size.y / 2.0));
    let r = Rect::from_center_size(middle, size * (0.8 + 0.2 * s));
    let p = ui.painter().with_clip_rect(within.expand(2.0).intersect(ui.clip_rect()));
    let edge = STATE.with_borrow(|s| rgb(s.look.speaking));
    p.add(blend(r, egui::Rounding::same(r.height() / 2.0), [Color32::from_black_alpha((205.0 * s) as u8), Color32::from_black_alpha((170.0 * s) as u8)], vec2(0.0, 1.0)));
    p.rect_stroke(r, r.height() / 2.0, egui::Stroke::new(1.5_f32, edge.gamma_multiply(0.9 * s)));
    super::paint_text_emoji(ui, &p, pos2(r.center().x - wide / 2.0, r.center().y), &text, font, Color32::WHITE.gamma_multiply(s));
}

/// The same as [`around`], in the way `speaks`.
fn voice(p: &egui::Painter, av: Rect, strength: f32, speaks: Speaks) {
    STATE.with_borrow_mut(|s| {
        let size = s.look.speaks_size / 100.0;
        if let Some(effect) = speaks.effect().filter(|_| size > 0.0) {
            s.voices = true;
            let op = Op::Voice { av, reach: (av.width() * 0.42).max(8.0) * size, effect, color: rgb(s.look.speaking), strength, speed: s.look.speaks_speed / 100.0 };
            p.add(callback(&mut s.windows, p.ctx(), op));
        }
        if speaks != Speaks::Shapes || (s.look.speaks_with.is_empty() && s.look.speaks_stickers.is_empty()) {
            return;
        }
        s.voices = true;
        let f = Falling { pieces: s.look.speaks_with.clone(), speed: s.look.speaks_speed, opacity: 100.0 * strength, ..Falling::default() };
        let size = (av.width() * 0.13).clamp(5.0, 13.0) * size.max(0.3);
        let area = av.expand(size * 1.5);
        // (Some of the ways they go lead further out.)
        let clip = area.expand(av.width() * 0.45).intersect(p.clip_rect());
        let mut around = Fall { count: 10, size, flight: Flight::Dance(s.look.speaks_dance as u8), trail: false, ..fall(&f, area, clip, 0.0) };
        if let Some(emoji) = OWN.with_borrow(|o| o.1.as_ref()?.part(2, 3)) {
            around.own = Some(emoji);
            around.kinds |= 1 << Piece::Own as u64;
        }
        p.add(callback(&mut s.windows, p.ctx(), Op::Fall(around)));
    });
}

/// How a profile card is drawn, yours (`mine`) or another's, where the look
/// has a say in it.
pub fn profile(mine: bool) -> Option<ProfileLook> {
    active().then(|| STATE.with_borrow(|s| s.look.profile.clone())).filter(|p| p.on && (mine || p.everyone))
}

/// What the Profile Builder puts on your own cards.
pub fn own_bio() -> Option<model::Bio> {
    active().then(|| STATE.with_borrow(|s| s.look.bio.clone())).filter(|b| !b.apart)
}

/// Mentions in colours of their own.
pub fn mentions() -> Option<model::Mentions> {
    active().then(|| STATE.with_borrow(|s| s.look.mentions)).filter(|m| m.on)
}

/// The two colours of a card, dark enough for white text. `picture`: its main
/// colours, once they are known.
pub fn card_colors(look: &ProfileLook, picture: Option<[model::Rgb; 4]>) -> Option<[model::Rgb; 2]> {
    let [a, b] = match look.colors {
        CardColors::Theirs => return None,
        CardColors::Own => look.own,
        CardColors::Picture if picture.is_some() => picture.map(|p| [p[1], p[2]])?,
        // (Also while the picture is on its way.)
        CardColors::Look | CardColors::Picture => STATE.with_borrow(|s| [s.look.accent, s.look.glow_color]),
    };
    Some([a, b].map(crate::palette::for_white_text))
}

/// `rect` with two colours, one passing into the other along `dir`.
pub(super) fn blend(rect: Rect, rounding: Rounding, [a, b]: [Color32; 2], dir: Vec2) -> Shape {
    let mut path = Vec::new();
    egui::epaint::tessellator::path::rounded_rectangle(&mut path, rect, rounding);
    let half = (rect.width() * dir.x.abs() + rect.height() * dir.y.abs()).max(1.0) / 2.0;
    let at = |p: Pos2| a.lerp_to_gamma(b, ((p - rect.center()).dot(dir) / half * 0.5 + 0.5).clamp(0.0, 1.0));
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.center(), at(rect.center()));
    path.iter().for_each(|p| mesh.colored_vertex(*p, at(*p)));
    let n = path.len() as u32;
    (0..n).for_each(|i| mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n));
    Shape::mesh(mesh)
}

/// A line around `rect` (outside it) that passes from one colour to the other.
pub fn outline(rect: Rect, rounding: Rounding, width: f32, [a, b]: [Color32; 2]) -> Shape {
    let out = width / 2.0;
    let wider = |r: f32| if r > 0.0 { r + out } else { 0.0 };
    let mut path = Vec::new();
    egui::epaint::tessellator::path::rounded_rectangle(&mut path, rect.expand(out), Rounding { nw: wider(rounding.nw), ne: wider(rounding.ne), sw: wider(rounding.sw), se: wider(rounding.se) });
    let (middle, half) = (rect.center(), (rect.width() + rect.height()).max(1.0) / 2.0);
    let stroke = egui::epaint::PathStroke::new_uv(width, move |_, p| a.lerp_to_gamma(b, ((p.x - middle.x + p.y - middle.y) / half * 0.5 + 0.5).clamp(0.0, 1.0)));
    Shape::closed_line(path, stroke)
}

/// A banner without a picture: the card's colours, melting into the card.
pub fn banner(rect: Rect, rounding: Rounding, [a, b]: [Color32; 2]) -> Shape {
    Shape::Vec(vec![blend(rect, rounding, [a, a.gamma_multiply(0.0)], vec2(0.0, 1.0)), blend(rect, rounding, [Color32::TRANSPARENT, b.gamma_multiply(0.75)], vec2(0.92, -0.39))])
}

/// A profile card: glass, the colours over it, what falls, and its frame.
pub fn card(ctx: &egui::Context, rect: Rect, rounding: Rounding, look: &ProfileLook, colors: Option<[Color32; 2]>, surface: Color32, picture: Option<Shape>) -> Shape {
    mark(rect, Part::Profiles, Pulse::Still, 0.0);
    let mut shapes = vec![Shape::rect_filled(rect, rounding, surface)];
    if let Some(picture) = picture {
        shapes.push(picture);
    } else if let Some([a, b]) = colors {
        let k = look.strength / 100.0;
        shapes.push(blend(rect.shrink(0.5), rounding, [a.gamma_multiply(k), b.gamma_multiply(k * 0.85)], vec2(0.25, 0.97)));
    }
    if look.falling {
        STATE.with_borrow_mut(|s| {
            if s.look.falling.on && !s.look.falling.is_empty() {
                // (Few and small: there is text on them.)
                let f = fall(&s.look.falling, rect, rect, rounding.sw);
                let pieces = Fall { count: 14, size: f.size.min(11.0) * 0.8, opacity: f.opacity * 0.6, burst: false, ..f };
                shapes.push(callback(&mut s.windows, ctx, Op::Fall(pieces)));
            }
        });
    }
    if let Some(colors) = colors {
        shapes.push(outline(rect.shrink(1.5), rounding, 1.5, colors.map(|c| c.lerp_to_gamma(Color32::WHITE, 0.25))));
    }
    Shape::Vec(shapes)
}

/// `f` as the shader takes it, over `area` and showing within `clip`.
fn fall(f: &Falling, area: Rect, clip: Rect, rounding: f32) -> Fall {
    // (As dense in a small window as in a big one.)
    let room = (area.area() / (1440.0 * 900.0)).clamp(0.1, 2.0);
    // (Your own pictures where they are picked; the emoji always.)
    let own = OWN.with_borrow(|o| o.1.as_ref()?.part(usize::from(!f.pieces.contains(&Piece::Own)), 1 + usize::from(!f.stickers.is_empty())));
    Fall {
        area,
        clip,
        rounding,
        kinds: f.pieces.iter().filter(|p| **p != Piece::Own).fold(u64::from(own.is_some()) << Piece::Own as u64, |bits, p| bits | 1 << *p as u64),
        count: (f.amount / 100.0 * Falling::MOST * room).round() as u32,
        // (Big enough behind the glass to be made out through the blur.)
        size: if f.place == Place::Behind { 30.0 } else { 11.0 } * f.size / 100.0,
        speed: f.speed / 100.0,
        wind: f.wind / 100.0 - 1.0,
        spin: f.spin / 100.0,
        opacity: f.opacity / 100.0,
        push: f.push / 100.0,
        gusts: f.gusts / 100.0,
        depth: f.depth / 100.0,
        rise: f.rise,
        burst: f.burst,
        color: f.tinted.then(|| rgb(f.color)),
        own,
        flight: Flight::Fall,
        style: f.style as u8,
        trail: f.trail,
    }
}

/// Say that `layer` is drawn with a painter alone this frame.
pub fn painted(layer: LayerId) {
    if active() {
        STATE.with_borrow_mut(|s| s.painted.push(layer));
    }
}

/// One of the window's big surfaces, for `theme_surface_shapes`.
pub fn panel(rect: Rect, rounding: f32, surface: super::Surface, t: &Theme) -> Shape {
    use super::Surface;
    let part = match surface {
        Surface::Frame if rect.height() <= super::TITLE_BAR + 1.0 => Part::TitleBar,
        Surface::Frame => Part::Servers,
        Surface::Sidebar => Part::Channels,
        Surface::Chat => Part::Chat,
        Surface::Panel => Part::UserPanel,
        Surface::Input => Part::MessageBox,
    };
    side_panel(rect, rounding, part, t)
}

/// A big surface by its part.
pub fn side_panel(rect: Rect, rounding: f32, part: Part, t: &Theme) -> Shape {
    mark(rect, part, Pulse::Still, 0.0);
    Shape::rect_filled(rect, rounding, t.bg_primary)
}

/// How bright a background's colours come out on average, for what has to
/// have one colour (rings around status dots, text's contrast).
fn average(b: &Background) -> Color32 {
    let n = if b.scene == Scene::Solid { 1 } else { 4 };
    let sum = |i: usize| b.colors[..n].iter().map(|c| f32::from(c[i])).sum::<f32>() / n as f32 * b.brightness / 100.0;
    Color32::from_rgb(sum(0) as u8, sum(1) as u8, sum(2) as u8)
}

/// `theme` in the look's colours. Its surfaces are what the glass comes out
/// as on average: things drawn plain (and the plain look, should the glass
/// fail) match it.
fn tint_theme(theme: &mut Theme, look: &Look, behind: Color32, high_contrast: bool) {
    let glass = |part: Part, lighter: f32| {
        let own = look.own(part);
        behind.lerp_to_gamma(rgb(own.tint.unwrap_or(look.tint)), own.opacity.unwrap_or(look.opacity) / 100.0).lerp_to_gamma(Color32::WHITE, lighter)
    };
    if theme.light {
        *theme = Theme::preset("dark");
    }
    theme.glass = true;
    theme.gradient = None;
    theme.theme_glass = None;
    theme.bg_primary = glass(Part::Chat, 0.0);
    theme.bg_secondary = glass(Part::Channels, 0.0);
    theme.bg_tertiary = glass(Part::Servers, 0.0);
    theme.bg_secondary_alt = glass(Part::UserPanel, 0.02);
    theme.bg_floating = glass(Part::Menus, 0.03);
    theme.surface_high = glass(Part::Dialogs, 0.04);
    theme.input_bg = glass(Part::MessageBox, 0.05);
    theme.card = Some(glass(Part::Messages, 0.035));
    theme.toast.surface = glass(Part::Notifications, 0.04);
    theme.border_subtle = crate::style::rgba(255, 255, 255, 20);
    theme.bg_hover = crate::style::rgba(255, 255, 255, 22);
    theme.bg_selected = crate::style::rgba(255, 255, 255, 38);
    theme.bg_message_hover = crate::style::rgba(255, 255, 255, 10);
    theme.accent = rgb(look.accent);
    if look.mentions.on {
        let [r, g, b] = look.mentions.row;
        theme.bg_mentioned = crate::style::rgba(r, g, b, (look.mentions.row_strength * 2.55) as u8);
    }
    if !high_contrast {
        let text = rgb(look.text);
        theme.text_normal = text;
        theme.header_primary = text.lerp_to_gamma(Color32::WHITE, 0.5);
        theme.interactive_hover = theme.header_primary;
        theme.interactive_active = theme.header_primary;
        let quiet = |k: f32| text.lerp_to_gamma(theme.bg_primary, k);
        theme.header_secondary = quiet(0.18);
        theme.interactive_normal = quiet(0.2);
        theme.channel_default = quiet(0.26);
        theme.text_muted = quiet(0.32);
    }
}

/// The plugin is on, as saved: on Windows it needs OpenGL, which has to be
/// known before there is a window.
#[cfg(windows)]
pub fn switched_on() -> bool {
    let saved = crate::paths::config_dir().and_then(|d| std::fs::read(d.join("rencord.json")).ok());
    let json: Option<serde_json::Value> = saved.and_then(|s| serde_json::from_slice(&s).ok());
    json.is_some_and(|j| j["plugins"][model::ID]["enabled"] == true)
}

impl RustCord {
    fn glass_index(&self) -> Option<usize> {
        self.rencord.entries().iter().position(|e| e.meta.id == model::ID)
    }

    /// Before a frame is drawn: the plugin's switch and look as they are now.
    pub(crate) fn glass_tick(&mut self, ctx: &egui::Context) {
        self.wear_effects();
        self.wear_name();
        self.glass_card_act(ctx);
        self.glass_look_for_updates();
        let Some(entry) = self.glass_index().map(|i| &self.rencord.entries()[i]) else { return };
        // (Changed elsewhere too: a plugin profile, a restored backup.)
        let saved = |key: &str| match entry.settings.values().get(key) {
            Some(rencord::SettingValue::Text(s)) => s.as_str(),
            _ => "",
        };
        let mut changed = false;
        if self.glass.saved_look != saved(model::LOOK) || !self.glass.loaded {
            self.glass.saved_look = saved(model::LOOK).to_owned();
            self.glass.look = Look::from_json(&self.glass.saved_look);
            changed = true;
        }
        if self.glass.saved_presets != saved(model::PRESETS) {
            self.glass.saved_presets = saved(model::PRESETS).to_owned();
            self.glass.presets = model::presets(&self.glass.saved_presets);
        }
        if self.glass.language != saved(model::LANGUAGE) {
            self.glass.language = saved(model::LANGUAGE).to_owned();
        }
        self.glass.loaded = true;
        let on = entry.enabled && gpu::usable();
        changed |= std::mem::take(&mut self.glass.changed);
        // Colours that change by themselves: a step of the way round at a time,
        // the whole way in 20 seconds at the fastest.
        let cycle = self.glass.look.cycle;
        let step = if on && cycle >= 1.0 && super::may_animate() {
            let every = 0.2 / f64::from(cycle / 100.0).max(0.1);
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(every));
            (ctx.input(|i| i.time) / every) as u32 % 100 + 1
        } else {
            0
        };
        changed |= std::mem::replace(&mut self.glass.step, step) != step;
        if ACTIVE.swap(on, Relaxed) != on || (on && changed) {
            let look = &self.glass.shown();
            STATE.with_borrow_mut(|s| {
                s.look = look.clone();
                // Badges you wear only for yourself: the builder's too.
                if !look.bio.apart {
                    s.look.profile.badges.extend(look.bio.badges.iter().cloned());
                }
                s.parts = Part::ALL.into_iter().map(|p| (p, look.own(p))).collect();
            });
            motion::set_speed(if on { look.speed / 100.0 } else { 1.0 });
            super::speaking_ring::glass(on.then(|| rgb(look.speaking)), look.speaks != Speaks::Nothing);
            load_own(ctx, look);
            self.apply_theme();
            ctx.request_repaint();
        }
    }

    /// For `apply_theme`, once the theme picked is worked out.
    pub(crate) fn glass_theme(&mut self, high_contrast: bool) {
        if !active() {
            return;
        }
        if std::mem::take(&mut self.glass.wear_theme) {
            self.glass_wear();
        }
        let look = &self.glass.shown();
        let behind = match self.theme_extra.wallpaper_average {
            Some([r, g, b]) if look.background.scene == Scene::Picture => Color32::from_rgb(r, g, b),
            _ => average(&look.background),
        };
        tint_theme(&mut self.theme, look, behind, high_contrast);
    }

    /// Puts the look in the colours of the theme that was just loaded: they
    /// are in `self.theme` now, before the glass takes it over.
    fn glass_wear(&mut self) {
        let Some(report) = self.theme_report.as_ref() else { return };
        if report.palette.0.is_empty() && report.wallpaper.is_none() {
            self.theme_status = crate::i18n::tr("This theme only changes Discord's layout: it has no colours to use.").to_owned();
            return;
        }
        let of = |c: Color32| [c.r(), c.g(), c.b()];
        let solid = |slot: &str| report.palette.get(slot).filter(|c| c[3] > 200).map(|[r, g, b, _]| [r, g, b]);
        // (One that clears the chat has its colour on the panels.)
        let cleared = report.palette.get("bg_primary").is_some_and(|c| c[3] < 30);
        let chat = solid("bg_secondary").filter(|_| cleared).unwrap_or_else(|| of(self.theme.bg_primary));
        let accent = report.accent_hint.map_or_else(|| of(self.theme.accent), |[r, g, b, _]| [r, g, b]);
        let worn = Worn { chat, side: of(self.theme.bg_tertiary), text: of(self.theme.text_normal), accent, link: solid("text_link").unwrap_or(accent), picture: report.wallpaper.is_some() };
        let before = self.glass.look.clone();
        self.glass.look.wear(&worn);
        self.glass.worn(before);
        self.glass.saved_look = self.glass.look.to_json();
        if let Some(i) = self.glass_index() {
            self.rencord.set_setting(i, model::LOOK, rencord::SettingValue::Text(self.glass.saved_look.clone()));
        }
    }

    /// The background, before the panels. (Instead of a theme's wallpaper.)
    pub(crate) fn glass_background(&self, ctx: &egui::Context) {
        let screen = ctx.screen_rect();
        let p = ctx.layer_painter(LayerId::background());
        let picture = self.theme_extra.wallpaper_texture.as_ref().filter(|_| self.glass.look.background.scene == Scene::Picture);
        STATE.with_borrow_mut(|s| {
            let b = s.look.background.clone();
            p.add(s.scene(ctx, screen, 0.0, &b));
            s.follow(ctx);
            if let Some(texture) = s.tick(ctx) {
                // (On screen, so that a tick has the frame drawn again.)
                let mut dot = egui::Mesh::with_texture(texture);
                dot.add_rect_with_uv(Rect::from_min_size(screen.min, vec2(1.0, 1.0)), Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::from_black_alpha(1));
                p.add(Shape::mesh(dot));
            }
        });
        if let Some(picture) = picture {
            super::paint_wallpaper(ctx, picture);
        }
        let key = picture.map_or(0, |t| hash(&t.id()));
        STATE.with_borrow_mut(|s| {
            if s.falls(Place::Behind) {
                p.add(s.pieces(ctx, screen));
            }
            p.add(s.keep_background(ctx, screen, key));
        });
        let page = hash(&(self.current_guild, self.current_channel, self.friends_open, self.requests_open, self.store_page.map(|p| p as u8)));
        let settings = hash(&(self.settings_tab as u8));
        let now = motion::clock(ctx);
        STATE.with_borrow_mut(|s| {
            for (was, is) in s.pages.iter_mut().zip([page, settings]) {
                if was.0 != is {
                    // (Not for the page RustCord starts on.)
                    *was = (is, if was.0 == 0 { 0.0 } else { now });
                }
            }
        });
    }

    /// Behind a call, instead of black. False without it.
    pub(crate) fn glass_call_background(&self, ui: &egui::Ui, rect: Rect) -> bool {
        if !active() || !self.glass.look.call_scene {
            return false;
        }
        STATE.with_borrow_mut(|s| {
            let calls = s.look.calls.clone();
            ui.painter().add(s.scene(ui.ctx(), rect, 0.0, &calls));
            if s.look.falling.on && s.look.falling.calls && s.look.falling.place != Place::Over {
                ui.painter().add(s.pieces(ui.ctx(), rect));
            }
            ui.painter().add(s.keep_background(ui.ctx(), rect, 1));
            s.panels.push((rect, Part::Calls));
        });
        true
    }
}

/// A small background with glass on it to come: the control centre's preview.
fn stage(ui: &egui::Ui, rect: Rect, b: &Background) {
    STATE.with_borrow_mut(|s| {
        let keep = Op::Keep { rect, behind: Behind::Drawn, key: 0, divisor: s.look.detail.divisor() };
        let shapes = [s.scene(ui.ctx(), rect, 12.0, b), callback(&mut s.windows, ui.ctx(), keep)];
        ui.painter().extend(shapes);
        // (Not one of the window's own backgrounds.)
        s.scenes.pop();
    });
}

/// What falls, over the preview.
fn shower(p: &egui::Painter, ctx: &egui::Context, rect: Rect) {
    STATE.with_borrow_mut(|s| {
        let few = Fall { count: 26, size: 7.0 * s.look.falling.size / 100.0, ..fall(&s.look.falling, rect, rect, 12.0) };
        p.add(callback(&mut s.windows, ctx, Op::Fall(few)));
    });
}

/// One `piece` in the middle of `rect`, as it looks when it falls.
fn sample(ui: &egui::Ui, rect: Rect, piece: Piece, color: Option<Color32>, style: model::Style, trail: bool) {
    STATE.with_borrow_mut(|s| {
        let f = Falling { pieces: [piece].into(), opacity: 100.0, style, trail, ..Falling::default() };
        let one = Fall { size: rect.width().min(rect.height()) * 0.46, color, flight: Flight::Sample, ..fall(&f, rect, rect, 0.0) };
        ui.painter().add(callback(&mut s.windows, ui.ctx(), Op::Fall(one)));
    });
}

impl State {
    /// Things may move, also (where the look says so) behind another window.
    fn alive(&self) -> bool {
        super::animating() || self.look.away && super::may_animate()
    }

    /// Something falls, and there.
    fn falls(&self, place: Place) -> bool {
        self.look.falling.on && self.look.falling.place == place && !self.look.falling.is_empty()
    }

    /// What falls, over `rect`.
    fn pieces(&mut self, ctx: &egui::Context, rect: Rect) -> Shape {
        let op = Op::Fall(fall(&self.look.falling, rect, rect, 0.0));
        // (Part of the background: it has to be kept again when it changes.)
        self.scenes.push((rect, hash(&format!("{:?}", self.look.falling))));
        callback(&mut self.windows, ctx, op)
    }

    /// The shape of a background over `rect`.
    fn scene(&mut self, ctx: &egui::Context, rect: Rect, rounding: f32, b: &Background) -> Shape {
        let scene = match b.scene {
            Scene::Aurora => 0,
            Scene::Gradient => 1,
            // (A picture covers it, once there is one.)
            Scene::Solid | Scene::Picture => 2,
            Scene::Waves => 3,
            Scene::Space => 4,
            Scene::Lava => 5,
            Scene::Rays => 6,
            Scene::Silk => 7,
        };
        self.scenes.push((rect, hash(&(scene, b.colors, b.angle.to_bits(), b.brightness.to_bits()))));
        // (Only the main window's last frame is drawn again by itself.)
        let moves = self.alive() && self.look.speed >= 1.0 && (self.look.ambient || self.look.falling.on);
        let tick = if moves && ctx.viewport_id() != egui::ViewportId::ROOT {
            let every = self.every();
            ctx.request_repaint_after(std::time::Duration::from_millis(every));
            (ctx.input(|i| i.time) * 1000.0) as u32 / every as u32
        } else {
            0
        };
        let op = Op::Scene { rect, rounding, scene, brightness: b.brightness / 100.0, colors: b.colors.map(rgb), dir: direction(b.angle), drifts: self.look.ambient, tick };
        callback(&mut self.windows, ctx, op)
    }

    /// Keeps what was drawn of the background, for the panes on it.
    fn keep_background(&mut self, ctx: &egui::Context, rect: Rect, key: u64) -> Shape {
        // (The last frame's: another part of the background came or went, which
        // the copy has in it.)
        let last = self.windows.get(&window(ctx)).map_or(0, |w| w.scenes);
        let key = hash(&(key, &self.scenes.iter().map(|(r, k)| (hash(&r.min.x.to_bits()), k)).collect::<Vec<_>>(), last));
        let op = Op::Keep { rect, behind: Behind::Background, key, divisor: self.look.detail.divisor() };
        callback(&mut self.windows, ctx, op)
    }

    /// Notes where the pointer is, for its light.
    fn follow(&mut self, ctx: &egui::Context) {
        let (at, now) = ctx.input(|i| (i.pointer.hover_pos().filter(|_| i.focused || i.pointer.any_down()), i.time));
        if at != self.pointer.0 {
            self.pointer = (at, now);
            if self.look.smooth && self.look.follow_pointer && super::animating() {
                ctx.request_repaint();
            }
        }
        let moves = self.look.speed >= 1.0 && self.alive();
        if moves && self.look.falling.on && self.look.falling.burst {
            if let Some(p) = ctx.input(|i| i.pointer.any_pressed().then(|| i.pointer.interact_pos()).flatten()) {
                gpu::burst(window(ctx), p);
            }
        }
        gpu::set_air(Air {
            pointer: at.filter(|_| self.look.follow_pointer || (self.look.falling.on && self.look.falling.push > 0.0)).map(|p| (window(ctx), p)),
            rate: if moves { self.look.speed / 100.0 } else { 0.0 },
            listening: self.look.speaks.glows() && self.talking,
        });
    }

    /// Milliseconds from tick to tick. (Light alone moves too slowly to need more.)
    fn every(&self) -> u64 {
        if self.look.falling.on || self.talking && self.look.speaks != Speaks::Glow { self.look.frames.every() } else { model::Frames::Calm.every() }
    }

    /// While light moves: the texture whose ticks have the frame drawn again.
    fn tick(&mut self, ctx: &egui::Context) -> Option<egui::TextureId> {
        let now = ctx.input(|i| i.time);
        let talks = self.look.speaks.glows() && self.talking;
        let trails = self.look.follow_pointer && now - self.pointer.1 < 0.7;
        if !self.alive() || self.look.speed < 1.0 || !(self.look.ambient || self.look.falling.on || talks || trails) {
            return None;
        }
        let every = self.every();
        let texture = self.ticker.get_or_insert_with(|| ctx.load_texture("glass-tick", egui::ColorImage::new([1, 1], Color32::BLACK), egui::TextureOptions::NEAREST));
        crate::video::keep_ticking(ctx, texture.clone(), every, gpu::drawn_ago(window(ctx)));
        Some(texture.id())
    }
}

/// The parts of the layers whose names say it. The others go by their place
/// and size (see [`part_of`]).
static NAMED: LazyLock<HashMap<Id, Part>> = LazyLock::new(|| {
    let of = |part: Part, names: &'static [&'static str]| names.iter().map(move |n| (Id::new(*n), part));
    of(Part::UserPanel, &["floating_user_panel"])
        .chain(of(Part::Settings, &["settings_window", "server_settings"]))
        .chain(of(Part::Profiles, &["profile_popout", "full_profile", "profile_more_menu", "account_menu", "account_flyout", "orbs_flyout", "badges_window"]))
        .chain(of(Part::Notifications, &["toast", "toast_leaving", "inbox_notice", "spam_warnings", "inbox_popout"]))
        .chain(of(Part::Pickers, &["emoji_picker", "expression_picker", "emoji_popout", "sticker_popout", "app_launcher"]))
        .chain(of(Part::Search, &["switcher", "search_suggest", "search_filters_list"]))
        .chain(of(Part::Calls, &["incoming_call", "fake_incoming_call", "call_stream_volume_pop", "soundboard_picker", "voice_submenu"]))
        .chain(of(Part::Dialogs, &["guild_dialog", "add_server"]))
        .collect()
});

/// Layers drawn with a painter alone, which egui doesn't list. (One without a
/// fixed name says so with [`painted`].)
const PAINTED: [(Order, &str); 6] = [
    (Order::Tooltip, "toast"),
    (Order::Tooltip, "toast_leaving"),
    (Order::Tooltip, "inbox_notice"),
    (Order::Tooltip, "voice_volume_bubble"),
    (Order::Foreground, "drop_overlay"),
    (Order::Middle, "content_frame"),
];

/// Which part a floating layer is.
fn part_of(layer: LayerId, rect: Option<Rect>, screen: Rect, dimmed: bool) -> Part {
    if let Some(part) = NAMED.get(&layer.id) {
        return *part;
    }
    let Some(rect) = rect else { return Part::Controls };
    let centred = (rect.center().x - screen.center().x).abs() <= 1.5;
    match layer.order {
        _ if dimmed && centred => Part::Dialogs,
        Order::Tooltip if rect.width() <= 420.0 && rect.height() <= 140.0 => Part::Tooltips,
        Order::Background | Order::Middle => Part::Messages,
        _ => Part::Menus,
    }
}

/// Everything about a frame that decides how a shape comes out.
struct Pass<'a> {
    look: &'a Look,
    parts: &'a HashMap<Part, Own>,
    marks: &'a [Mark],
    panels: &'a [(Rect, Part)],
    callbacks: &'a mut Callbacks,
    window: u64,
    screen: Rect,
    /// The theme's solid surfaces.
    surfaces: [Color32; 12],
    hover: [Color32; 2],
    message_hover: Color32,
    pointer: Option<Pos2>,
    flow: &'a mut Option<Flow>,
    now: f64,
    // The layer at hand:
    layer: LayerId,
    part: Option<Part>,
    /// What `layer_transforms` does to it afterwards (not to a callback's inside).
    moved: Option<TSTransform>,
    /// Where its glass looks through to what was drawn before it.
    seen: Option<Rect>,
    /// A highlight is on its way.
    seen_moving: bool,
    animating: bool,
}

/// `c` is `of`, faded or not.
fn same_color(c: Color32, of: Color32) -> bool {
    if c == of {
        return true;
    }
    let a = c.a();
    if a < 24 || of.a() != 255 {
        return false;
    }
    let near = |c: u8, of: u8| (u16::from(of) * u16::from(a) / 255).abs_diff(u16::from(c)) <= 2;
    near(c.r(), of.r()) && near(c.g(), of.g()) && near(c.b(), of.b())
}

/// The colour without its alpha, and that from 0 to 1.
fn apart(c: Color32) -> (Color32, f32) {
    let a = c.a();
    if a == 0 {
        // (Light added to what is there.)
        return (c, 0.0);
    }
    let un = |v: u8| ((u32::from(v) * 255 + u32::from(a) / 2) / u32::from(a)).min(255) as u8;
    (Color32::from_rgb(un(c.r()), un(c.g()), un(c.b())), f32::from(a) / 255.0)
}

/// Smaller than this it isn't a surface: a badge, a bar, a dot.
const LEAST: f32 = 17.0;
/// Up to this tall it is a control.
const CONTROL: f32 = 48.0;

impl Pass<'_> {
    fn behind(&self) -> Behind {
        if self.layer == LayerId::background() { Behind::Background } else { Behind::Drawn }
    }

    /// `shape` with glass for its surfaces.
    fn shape(&mut self, shape: &mut Shape, clip: Rect) {
        match shape {
            Shape::Vec(shapes) => shapes.iter_mut().for_each(|s| self.shape(s, clip)),
            Shape::Rect(r) if r.fill_texture_id == egui::TextureId::default() => {
                if let Some(glass) = self.rect(r, clip) {
                    *shape = glass;
                }
            }
            Shape::Circle(c) if c.radius * 2.0 >= 30.0 && c.fill.a() > 0 => {
                let mut r = RectShape::filled(Rect::from_center_size(c.center, Vec2::splat(c.radius * 2.0)), c.radius, c.fill);
                if let Some(glass) = self.rect(&mut r, clip) {
                    let ring = Shape::Circle(CircleShape { fill: Color32::TRANSPARENT, ..*c });
                    *shape = if c.stroke.is_empty() { glass } else { Shape::Vec(vec![glass, ring]) };
                }
            }
            _ => {}
        }
    }

    fn rect(&mut self, r: &mut RectShape, clip: Rect) -> Option<Shape> {
        if !r.rect.intersects(clip) || !r.rect.is_finite() {
            return None;
        }
        if r.blur_width > 0.0 {
            let own = &self.parts[&self.part.unwrap_or(Part::Menus)];
            let k = if self.look.shadows { own.shadow.unwrap_or(0.0) / 70.0 } else { 0.0 };
            r.fill = r.fill.gamma_multiply(k.min(1.0));
            r.blur_width *= k.max(1.0);
            return None;
        }
        let mark = self.marks.iter().rev().find(|m| m.rect == r.rect).copied();
        if r.fill.a() == 0 && mark.is_none_or(|m| m.pulse == Pulse::Still) {
            return None;
        }
        let short = r.rect.width().min(r.rect.height());
        if short < LEAST && mark.is_none() {
            return None;
        }
        let k = r.rounding;
        let square = k.nw.max(k.ne).max(k.sw).max(k.se) <= 0.0;
        let surface = mark.is_some_and(|m| m.pulse == Pulse::Still) || self.surfaces.iter().any(|s| same_color(r.fill, *s));
        let solid = surface || r.fill.a() >= 250;
        let message = same_color(r.fill, self.message_hover) || r.fill == self.message_hover;
        // (A coloured bar across the window: a notice.)
        let notice = square && solid && !surface && mark.is_none() && self.part.is_none() && (28.0..=56.0).contains(&short) && r.rect.width() > 300.0;
        if square && !surface && !message && !notice {
            // The dim behind a dialog lets more through: the glass does its part.
            if !solid && r.rect.contains_rect(self.screen.shrink(1.0)) && r.fill.r().max(r.fill.g()).max(r.fill.b()) == 0 {
                r.fill = r.fill.gamma_multiply(0.62);
            }
            return None;
        }

        let on_panel = self.panels.iter().rev().find(|(p, _)| p.contains(r.rect.center())).map(|p| p.1);
        let place = mark.map(|m| m.part).or(self.part).or(match on_panel {
            Some(Part::Chat) => Some(Part::Messages),
            other => other,
        });
        let control = mark.is_none_or(|m| m.pulse != Pulse::Still) && solid && short <= CONTROL && r.rect.width() <= 420.0 && self.part != Some(Part::Tooltips) && self.part != Some(Part::Notifications);
        let part = if notice { Part::Notifications } else if control { Part::Controls } else { place.unwrap_or(Part::Messages) };
        let own = &self.parts[&part];
        if own.off {
            return None;
        }

        // A panel floats a little inside its place, with corners of its own.
        let panel = mark.is_some_and(|m| m.pulse == Pulse::Still) && square && short >= 28.0;
        let mut rect = r.rect;
        let scale = own.radius.unwrap_or(100.0) / 100.0;
        let mut rounding = k;
        if panel && (rect.height() > 160.0 || part == Part::TitleBar) {
            rect = rect.shrink(3.0);
            rounding = Rounding::same(10.0);
        } else if notice {
            rect = rect.shrink(3.0);
            rounding = Rounding::same(8.0);
        } else if message && square {
            rect = rect.shrink2(vec2(8.0, 0.0));
            rounding = Rounding::same(7.0);
        }
        let most = rect.width().min(rect.height()) / 2.0;
        // (A corner that is square joins something, and stays.)
        // (A call's tile comes with its corners: see `tile_corner`.)
        // (And a profile's: see `card`.)
        let scale = if mark.is_some_and(|m| m.pulse == Pulse::Speaking || m.part == Part::Profiles) { 1.0 } else { scale };
        let corner = |c: f32| if c <= 0.0 { 0.0 } else { (c * scale).min(most) };
        let round = Rounding { nw: corner(rounding.nw), ne: corner(rounding.ne), sw: corner(rounding.sw), se: corner(rounding.se) };

        let film = !solid;
        let hovered = film && self.hover.contains(&r.fill) && self.pointer.is_some_and(|p| rect.contains(p) && clip.contains(p));
        if hovered && self.look.morph && self.animating {
            rect = self.flow_to(rect);
        }

        let (own_color, alpha) = apart(r.fill);
        let presence = if solid { alpha } else { 1.0 };
        let mut opacity = own.opacity.unwrap_or(0.0) / 100.0;
        let mut tint = rgb(own.tint.unwrap_or(self.look.tint));
        let mut brightness = own.brightness.unwrap_or(100.0) / 100.0;
        if film {
            (tint, opacity) = (own_color, alpha);
            // (A row's highlight stays what it is: it has to stand out.)
            if let Some(set) = self.look.parts.get(&part).filter(|_| !self.hover.contains(&r.fill)) {
                tint = set.tint.map_or(tint, rgb);
                opacity = set.opacity.map_or(opacity, |o| (alpha * o / 25.0).min(1.0));
            }
        } else if !surface {
            // Coloured glass: a button, a call's tile, a reaction.
            (tint, opacity) = (own_color, if part == Part::Calls && !control { self.look.tile_strength / 100.0 } else { 0.8 });
        } else if mark.is_none() {
            // A card on glass: a clearer, brighter piece.
            opacity *= 0.82;
            brightness *= 1.12;
            tint = tint.lerp_to_gamma(Color32::WHITE, 0.05);
        }

        let look = self.look;
        let light = if look.reflections { own.reflection.unwrap_or(0.0) / 100.0 } else { 0.0 };
        let mut glow = if look.glows { own.glow.unwrap_or(0.0) / 100.0 } else { 0.0 };
        let mut glow_color = rgb(look.glow_color);
        let mut pulse = Pulse::Still;
        // (Only what floats shines onto what is around it.)
        if film || (panel && part != Part::UserPanel) || (control && surface) {
            glow *= 0.25;
        } else if control {
            glow_color = tint.lerp_to_gamma(Color32::WHITE, 0.2);
        }
        if let Some(m) = mark.filter(|m| m.pulse != Pulse::Still) {
            if look.speaks.glows() && m.strength > 0.0 {
                (pulse, glow, glow_color) = (m.pulse, m.strength * 1.7, rgb(look.speaking));
            }
        }
        let short = rect.width().min(rect.height());
        // A piece that joins another on the same glass (a side bar, a footer)
        // has only a faint edge, or the seams would outshine the whole.
        let joined = solid && surface && !panel && mark.is_none() && [k.nw, k.ne, k.sw, k.se].iter().any(|c| *c <= 0.0);
        let edge = if film || joined { 0.35 } else { 1.0 };
        let big = short > 120.0;
        let pane = Pane {
            rect,
            rounding: round,
            tint,
            opacity,
            tint2: rgb(look.tint2),
            gradient: if film || !surface { 0.0 } else { look.gradient / 100.0 },
            gradient_dir: direction(look.gradient_angle),
            light_dir: direction(look.light),
            blur: own.blur.unwrap_or(0.0),
            brightness,
            saturation: look.saturation / 100.0,
            presence,
            reflection: light * if film { 0.55 } else { edge },
            border: look.border / 100.0 * edge,
            refraction: if look.refracts { look.refraction / 100.0 * short.min(90.0) * 0.55 } else { 0.0 },
            dispersion: look.dispersion / 100.0,
            bevel: ((short * 0.3).clamp(3.0, if big { 20.0 } else { 14.0 }) * look.thickness / 50.0).min(short / 2.0),
            glow_color,
            glow: glow * if pulse == Pulse::Still { presence } else { 1.0 },
            glow_size: look.glow_size,
            pulse,
            follows: look.follow_pointer,
            gleams: look.ambient && look.reflections && !film,
            film,
            // (Bars and rows would only look striped.)
            gloss: if film || joined || notice || part == Part::TitleBar { 0.0 } else { look.gloss / 100.0 },
            // (What says who speaks keeps its colour.)
            rainbow: if pulse == Pulse::Still { look.rainbow / 100.0 * edge } else { 0.0 },
        };
        // A hairline of the theme's gives way to the glass's own edge; a ring
        // that says something (picked, focused, failed) stays.
        let hairline = r.stroke.is_empty() || r.stroke.width <= 1.0 && r.stroke.color.a() < 90;
        let mut glass = self.add(pane, clip);
        // Petals lie on the panels, under what is written there.
        let falling = &look.falling;
        let page = panel && self.layer == LayerId::background() || part == Part::Settings && surface && !film && rect.width() > 300.0;
        if page && falling.on && falling.place == Place::Inside && rect.height() > 160.0 {
            let pieces = self.callbacks.shape(self.window, Op::Fall(fall(falling, self.screen, rect, round.nw)));
            glass = Shape::Vec(vec![glass, pieces]);
        }
        Some(if hairline { glass } else { Shape::Vec(vec![glass, Shape::Rect(RectShape { rect, rounding: round, fill: Color32::TRANSPARENT, ..*r })]) })
    }

    /// The pane as a shape, in its place on screen.
    fn add(&mut self, mut pane: Pane, clip: Rect) -> Shape {
        if !pane.film {
            let seen = pane.rect.intersect(clip);
            self.seen = Some(self.seen.map_or(seen, |s| s.union(seen)));
        }
        let mut back = None;
        if let Some(t) = self.moved {
            pane.rect = t * pane.rect;
            back = Some(t.inverse());
        }
        let mut shape = self.callbacks.shape(self.window, Op::Pane(pane, self.behind()));
        // (egui moves the callback's rect with its layer: only what is inside
        // it has to be there already.)
        if let (Some(back), Shape::Callback(c)) = (back, &mut shape) {
            c.rect = back * c.rect;
        }
        shape
    }

    /// The highlight for `to`, on its way there from where it was.
    fn flow_to(&mut self, to: Rect) -> Rect {
        let at = |f: &Flow| {
            let (p, done) = Spring::SLIDE.progress((self.now - f.since) as f32);
            (between(f.from, f.to, p), done)
        };
        let near = |f: &Flow| self.now - f.since < 30.0 && (f.to.width() - to.width()).abs() < 40.0 && (f.to.height() - to.height()).abs() < 20.0 && f.to.center().distance(to.center()) < 140.0;
        let last = self.flow.filter(|f| f.layer == self.layer);
        if let Some(f) = last.filter(|f| f.to == to) {
            let (rect, done) = at(&f);
            self.seen_moving |= !done;
            return rect;
        }
        // From a row beside it of about its size; else it's just there.
        let from = last.filter(near).map_or(to, |f| at(&f).0);
        self.seen_moving |= from != to;
        *self.flow = Some(Flow { layer: self.layer, from, to, since: self.now });
        from
    }
}

/// `p` of the way from one place to another.
fn between(from: Rect, to: Rect, p: f32) -> Rect {
    Rect::from_min_max(from.min + (to.min - from.min) * p, from.max + (to.max - from.max) * p)
}

/// Run once per frame and window, after everything is drawn and moved.
pub fn end_frame(ctx: &egui::Context, t: &Theme) {
    if !active() {
        return;
    }
    let screen = ctx.screen_rect();
    let now = motion::clock(ctx);
    let animating = motion::enabled();
    let mut over = None;
    STATE.with_borrow_mut(|s| {
        let id = window(ctx);
        let own = s.windows.entry(id).or_default();
        if animating && s.look.magnetic {
            own.pull_at(ctx);
        }
        let marks = std::mem::take(&mut s.marks);
        s.talking = std::mem::take(&mut s.voices) || marks.iter().any(|m| m.pulse != Pulse::Still && m.strength > 0.0);
        let panels: Vec<(Rect, Part)> = std::mem::take(&mut s.panels).into_iter().chain(marks.iter().filter(|m| m.pulse == Pulse::Still).map(|m| (m.rect, m.part))).collect();
        let layers: Vec<(LayerId, Option<Rect>, Option<TSTransform>)> = ctx.memory(|m| {
            let listed = m.layer_ids().filter(|l| *l != LayerId::background()).map(|l| (l, m.area_rect(l.id), m.layer_transforms.get(&l).copied()));
            let painted = PAINTED.into_iter().map(|(order, name)| LayerId::new(order, Id::new(name))).chain(std::mem::take(&mut s.painted));
            std::iter::once(LayerId::background()).chain(painted).map(|l| (l, None, None)).chain(listed).collect()
        });
        let dimmed = layers.iter().any(|(l, r, _)| l.order != Order::Background && r.is_some_and(|r| r.contains_rect(screen.shrink(2.0))));
        let mut pass = Pass {
            look: &s.look,
            parts: &s.parts,
            marks: &marks,
            panels: &panels,
            callbacks: &mut own.callbacks,
            window: id,
            screen,
            surfaces: [t.bg_primary, t.bg_secondary, t.bg_secondary_alt, t.bg_tertiary, t.bg_floating, t.surface_high, t.input_bg, t.toast.surface, t.card.unwrap_or(t.bg_primary), Color32::from_rgb(10, 10, 12), Color32::from_rgb(0x11, 0x12, 0x14), Color32::from_rgb(0x2b, 0x2d, 0x31)],
            hover: [t.bg_hover, t.bg_selected],
            message_hover: t.bg_message_hover,
            pointer: ctx.input(|i| i.pointer.hover_pos()),
            flow: &mut own.flow,
            now,
            layer: LayerId::background(),
            part: None,
            moved: None,
            seen: None,
            seen_moving: false,
            animating,
        };
        let page = |i: usize| Some(((now - s.pages[i].1) / 0.24) as f32).filter(|p| animating && pass.look.pages && (0.0..1.0).contains(p));
        let (chat_page, settings_page) = (page(0), page(1));
        let chat = panels.iter().find(|p| p.1 == Part::Chat).map(|p| p.0);
        let divisor = pass.look.detail.divisor();
        let mut moving = chat_page.is_some() || settings_page.is_some();
        ctx.graphics_mut(|g| {
            for (layer, rect, moved) in layers {
                let Some(list) = g.get_mut(layer).filter(|l| !l.is_empty()) else { continue };
                let n = list.next_idx().0;
                let shape = egui::layers::ShapeIdx;
                if layer.id == Id::new("content_frame") {
                    // (The panels have edges of their own.)
                    (0..n).for_each(|i| list.mutate_shape(shape(i), |c| c.shape = Shape::Noop));
                    continue;
                }
                let background = layer == LayerId::background();
                pass.layer = layer;
                pass.part = (!background).then(|| part_of(layer, rect, screen, dimmed));
                pass.moved = moved;
                pass.seen = None;
                // A page that has just come rises into place.
                let arrives = match (background, pass.part) {
                    (true, _) => chat_page.zip(chat),
                    (_, Some(Part::Settings)) => settings_page.zip(rect.map(|r| Rect::from_min_max(pos2(r.left() + (r.width() * 0.3).clamp(200.0, 254.0), r.top()), r.max))),
                    _ => None,
                };
                for i in 0..n {
                    list.mutate_shape(shape(i), |c| {
                        if let Some((p, _)) = arrives.filter(|(_, area)| area.expand(1.0).contains_rect(c.clip_rect.intersect(screen)) && !matches!(c.shape, Shape::Callback(_)) && !is_panel(&c.shape, &marks)) {
                            let e = motion::ease_out(p);
                            c.shape.translate(vec2(0.0, 14.0 * (1.0 - e)));
                            motion::fade(&mut c.shape, e);
                        }
                        pass.shape(&mut c.shape, c.clip_rect);
                    });
                }
                if let Some(seen) = pass.seen.filter(|_| !background) {
                    // Before the layer's first shape (its shadow, often).
                    let seen = moved.map_or(seen, |t| t * seen);
                    // (As far as the widest blur looks past an edge.)
                    let keep = Op::Keep { rect: seen.expand(140.0).intersect(screen), behind: Behind::Drawn, key: 0, divisor };
                    let keep = pass.callbacks.shape(pass.window, keep);
                    list.mutate_shape(shape(0), |c| {
                        // (A callback runs only if some of it is to be seen.)
                        if !c.clip_rect.is_positive() {
                            c.clip_rect = screen;
                            c.shape = Shape::Noop;
                        }
                        let first = std::mem::replace(&mut c.shape, Shape::Noop);
                        c.shape = Shape::Vec(vec![keep, first]);
                    });
                }
            }
        });
        moving |= pass.seen_moving;
        if s.look.falling.on && s.look.falling.place == Place::Over && (s.look.falling.calls || id == egui::ViewportId::ROOT.0.value()) {
            let pieces = own.callbacks.shape(id, Op::Fall(fall(&s.look.falling, screen, screen, 0.0)));
            over = Some(pieces);
        }
        own.callbacks.next_frame();
        let scenes = hash(&s.scenes.drain(..).map(|(r, k)| (r.min.x.to_bits(), r.max.x.to_bits(), k)).collect::<Vec<_>>());
        moving |= std::mem::replace(&mut own.scenes, scenes) != scenes;
        if animating && s.look.floating && super::animating() {
            float(ctx, now);
        }
        if moving {
            ctx.request_repaint();
        }
    });
    if let Some(pieces) = over {
        ctx.layer_painter(LayerId::new(Order::Debug, Id::new("glass_fall"))).add(pieces);
    }
}

fn is_panel(shape: &Shape, marks: &[Mark]) -> bool {
    matches!(shape, Shape::Rect(r) if marks.iter().any(|m| m.rect == r.rect && m.pulse == Pulse::Still))
}

/// Your panel hovers: a point and a half up and down in six seconds.
fn float(ctx: &egui::Context, now: f64) {
    let layer = LayerId::new(Order::Middle, Id::new("floating_user_panel"));
    let up = (now * std::f64::consts::TAU / 6.0).sin() as f32 * 1.5;
    ctx.set_transform_layer(layer, TSTransform::from_translation(vec2(0.0, up)));
    ctx.request_repaint_after(std::time::Duration::from_millis(33));
}

impl Window {
    /// The button under the pointer leans toward it, and springs back.
    fn pull_at(&mut self, ctx: &egui::Context) {
        /// How far a button goes, and what is small enough to be one.
        const FAR: f32 = 3.5;
        const MOST: Vec2 = vec2(230.0, 52.0);
        let (pointer, down, now, dt) = ctx.input(|i| (i.pointer.hover_pos(), i.pointer.any_down(), i.time, i.stable_dt.min(0.05)));
        let over = pointer.filter(|_| !down).and_then(|p| {
            let hovered = ctx.interaction_snapshot(|i| i.hovered.iter().copied().collect::<Vec<_>>());
            hovered
                .into_iter()
                .filter_map(|id| ctx.read_response(id))
                .filter(|r| r.sense.click && !r.sense.drag && r.enabled() && r.rect.width() <= MOST.x && r.rect.height() <= MOST.y && r.rect.contains(p))
                .min_by(|a, b| a.rect.area().total_cmp(&b.rect.area()))
                .map(|r| (r.id, (p - r.rect.center()) / (r.rect.size() / 2.0) * FAR))
        });
        let (id, target) = match (over, self.pull) {
            (Some((id, target)), _) => (id, target),
            (None, Some(p)) => (p.id, Vec2::ZERO),
            (None, None) => return,
        };
        let from = self.pull.filter(|p| p.id == id && now - p.at < 0.25).map_or(Vec2::ZERO, |p| p.offset);
        let offset = from + (target - from) * (1.0 - (-dt * 16.0).exp());
        let settled = (target - offset).length() < 0.05;
        self.pull = (!(settled && target == Vec2::ZERO)).then_some(Pull { id, offset, at: now });
        if !settled {
            ctx.request_repaint();
        }
        if let Some(r) = ctx.read_response(id).filter(|_| offset.length() > 0.02) {
            super::press::move_inside(ctx, r.layer_id, r.rect.expand(1.0), TSTransform::from_translation(offset));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_change_after_a_pause_and_stay_a_moment() {
        let mut s = super::Saying::default();
        assert!(!s.hear(false, 1.0));
        assert!(s.hear(true, 2.0) && s.hear(false, 2.5) && s.hear(true, 3.0));
        assert_eq!(s.turn, 0, "a breath is no new turn");
        assert!(!s.hear(false, 5.0));
        assert!(s.hear(true, 9.0));
        assert_eq!(s.turn, 1);
    }

    #[test]
    fn a_picture_of_your_own_is_kept_whole() {
        let mut png = Vec::new();
        image::RgbImage::from_pixel(300, 100, image::Rgb([200, 10, 20])).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        let kept = image::load_from_memory(&squared(&png).unwrap()).unwrap().to_rgba8();
        assert_eq!(kept.dimensions(), (OWN_PX, OWN_PX));
        assert_eq!((kept.get_pixel(64, 64).0, kept.get_pixel(64, 5).0[3]), ([200, 10, 20, 255], 0));
        assert!(squared(b"no picture").is_err());
    }

    #[test]
    fn the_shader_has_room_for_every_piece() {
        assert!(include_str!("fall.vert").contains(&format!("u_kinds[{}]", Piece::ALL.len())));
        for (i, (piece, name)) in Piece::ALL.into_iter().enumerate() {
            assert_eq!(piece as usize, i, "{name}");
        }
    }

    #[test]
    fn a_faded_surface_is_still_that_surface() {
        let surface = Color32::from_rgb(40, 44, 60);
        assert!(same_color(surface, surface));
        assert!(same_color(surface.gamma_multiply(0.5), surface));
        assert!(!same_color(Color32::from_rgb(200, 40, 40), surface));
        assert!(!same_color(crate::style::rgba(255, 255, 255, 22), surface), "a hovered row is a film");
        assert!(!same_color(Color32::from_black_alpha(120), surface));
        let (c, a) = apart(crate::style::rgba(200, 100, 50, 128));
        assert!(c.r().abs_diff(200) <= 1 && c.g().abs_diff(100) <= 1 && (a - 0.5).abs() < 0.01);
    }

    #[test]
    fn layers_are_told_apart() {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 800.0));
        let middle = Rect::from_center_size(screen.center(), vec2(400.0, 300.0));
        let side = Rect::from_min_size(pos2(20.0, 20.0), vec2(200.0, 300.0));
        let layer = |order, id: &str| LayerId::new(order, Id::new(id));
        assert_eq!(part_of(layer(Order::Foreground, "settings_window"), Some(middle), screen, true), Part::Settings);
        assert_eq!(part_of(layer(Order::Tooltip, "anything"), Some(middle), screen, true), Part::Dialogs);
        assert_eq!(part_of(layer(Order::Foreground, "anything"), Some(side), screen, false), Part::Menus);
        assert_eq!(part_of(layer(Order::Tooltip, "anything"), Some(Rect::from_min_size(pos2(5.0, 5.0), vec2(90.0, 30.0))), screen, false), Part::Tooltips);
    }

    #[test]
    fn the_same_glass_is_the_same_shape_from_frame_to_frame() {
        let mut callbacks = Callbacks::default();
        let op = |x: f32| Op::Keep { rect: Rect::from_min_size(pos2(x, 0.0), vec2(9.0, 9.0)), behind: Behind::Drawn, key: 0, divisor: 2 };
        let first = callbacks.shape(1, op(0.0));
        callbacks.next_frame();
        assert!(callbacks.shape(1, op(0.0)) == first, "nothing changed: the frame isn't drawn again");
        assert!(callbacks.shape(1, op(1.0)) != first);
        assert!(callbacks.shape(2, op(0.0)) != first, "another window's");
    }
}
