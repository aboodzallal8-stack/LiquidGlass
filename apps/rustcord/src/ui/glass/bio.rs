//! The Profile Builder: a profile page of your own in the style of one-link
//! profile sites, made and shown here in RustCord. It is kept on this device;
//! nobody else sees it.

use super::badges;
use super::control::{amounts, choice, percent, pixels, subheading, switch};
use super::model::{self, Bio, BioEffect, BioLayout, Card, CardPart, Game, LinkCard, Rgb, Section, Social, Work};
use super::net::{ending, Body, Job, Song};
use super::picker::colour;
use super::{rgb, studio};
use crate::app::RustCord;
use crate::backend::Command;
use crate::i18n::{tr, trf};
use crate::style::{bold_font, icon, icon_font, medium, Theme};
use crate::ui::button::{icon_button, Button, Size};
use crate::ui::person_look::{self, SCHEME};
use crate::ui::Plate;
use crate::ui::settings::note;
use discord::model::{AvatarDecoration, Collectibles, DisplayNameStyle, Gif, Id as Sku, Nameplate, User};
use eframe::egui::{self, pos2, vec2, Align2, Color32, CursorIcon, FontId, Frame, Id, Key, Margin, Pos2, Rect, RichText, Rounding, Sense, Shape, Stroke, TextEdit, Ui, Vec2};
use egui::epaint::RectShape;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::mpsc::Receiver;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// Marks the picture services' answers that are for here.
pub(super) const TAG: &str = "bio|";
/// A file larger than this isn't taken.
const MAX_FILE: u64 = 64 << 20;
const PICTURES: [&str; 7] = ["png", "jpg", "jpeg", "webp", "gif", "bmp", "mp4"];
const SONGS: [&str; 6] = ["mp3", "wav", "ogg", "flac", "m4a", "aac"];

// ---- the services one can be on --------------------------------------------

/// A service: its id, name, where a name on it leads ("{}"), and its sign.
#[derive(serde::Deserialize)]
struct Service {
    id: String,
    name: String,
    url: String,
    path: String,
}

fn services() -> &'static Vec<Service> {
    static ALL: OnceLock<Vec<Service>> = OnceLock::new();
    ALL.get_or_init(|| serde_json::from_str(include_str!("../../../assets/glass/socials.json")).unwrap_or_default())
}

fn service(kind: &str) -> Option<&'static Service> {
    services().iter().find(|s| s.id == kind.trim().to_ascii_lowercase())
}

/// Where a social leads: the link typed, or the name typed on its service.
fn leads_to(s: &Social) -> Option<String> {
    let typed = s.url.trim();
    if typed.starts_with("https://") || typed.starts_with("http://") {
        return Some(typed.to_owned());
    }
    let name = typed.trim_start_matches('@');
    let of = service(&s.kind)?;
    // (A name, never something that leads elsewhere.)
    let plain = !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || matches!(c, '.' | '_' | '-'));
    (plain && !of.url.is_empty()).then(|| of.url.replace("{}", name))
}

/// How finely a drawing `side` points wide is made: its texture is kept at the
/// size it is first shown at, so each size has an address of its own.
fn fine(ui: &Ui, side: f32) -> u32 {
    ((side * ui.ctx().pixels_per_point() / 16.0).ceil() as u32 * 16).clamp(16, 256)
}

/// The service's sign in white, to be tinted, for a place `side` wide.
fn sign(ui: &Ui, of: &Service, side: f32) -> String {
    let px = fine(ui, side);
    let uri = format!("bytes://bio-{}-{px}.svg", of.id);
    let svg = || format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{px}\" height=\"{px}\" viewBox=\"0 0 24 24\"><path fill=\"#fff\" d=\"{}\"/></svg>", of.path);
    if ui.ctx().data_mut(|d| !std::mem::replace(d.get_temp_mut_or_default::<bool>(Id::new(&uri)), true)) {
        ui.ctx().include_bytes(uri.clone(), svg().into_bytes());
    }
    uri
}

/// A badge's picture, as fine as `side` needs.
fn badge(ui: &Ui, icon: &str, side: f32) -> String {
    format!("{icon}#{}", fine(ui, side))
}

/// Looks to start from: name, main colour, behind it, how solid, how strong an edge.
const THEMES: [(&str, Rgb, Rgb, f32, f32); 7] = [
    ("Glass", [255, 255, 255], [14, 14, 18], 45.0, 60.0),
    ("Dark", [150, 158, 190], [18, 20, 30], 80.0, 20.0),
    ("Black", [255, 255, 255], [0, 0, 0], 95.0, 10.0),
    ("Purple", [186, 120, 255], [26, 12, 46], 55.0, 70.0),
    ("Red", [255, 92, 92], [34, 8, 12], 55.0, 70.0),
    ("Blue", [96, 165, 255], [8, 18, 44], 55.0, 70.0),
    ("Minimal", [235, 235, 240], [22, 22, 26], 0.0, 0.0),
];

/// Discord's display-name fonts and effects, by its numbers.
const FONTS: [(u32, &str); 12] = [(11, "gg sans"), (3, "Sakura"), (4, "Jellybean"), (6, "Modern"), (7, "Medieval"), (8, "8Bit"), (10, "Vampyre"), (12, "Tempo"), (13, "Monkey Bars"), (14, "Mainframe"), (15, "Headbang"), (16, "Journal")];
const EFFECTS: [(u32, &str); 8] = [(6, "Glow"), (1, "Solid"), (2, "Gradient"), (3, "Neon"), (4, "Toon"), (5, "Pop"), (7, "Prism"), (8, "Gummy")];

/// Popular games offered as quick picks; any other name can be typed in.
const GAMES: [&str; 12] =
    ["Roblox", "Minecraft", "Valorant", "Fortnite", "League of Legends", "CS2", "Genshin Impact", "Overwatch 2", "Apex Legends", "Call of Duty", "GTA V", "osu!"];

// ---- what is being done on the page ----------------------------------------

/// Something on the profile that is a picture or a song.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
enum Slot {
    Avatar,
    Banner,
    Background,
    Cover,
    Song,
    Game(usize),
    Work(usize),
}

impl Slot {
    fn of(self, bio: &mut Bio) -> Option<&mut String> {
        Some(match self {
            Slot::Avatar => &mut bio.avatar,
            Slot::Banner => &mut bio.banner,
            Slot::Background => &mut bio.background,
            Slot::Cover => &mut bio.cover,
            Slot::Song => &mut bio.music,
            Slot::Game(i) => &mut bio.games.get_mut(i)?.image,
            Slot::Work(i) => &mut bio.works.get_mut(i)?.image,
        })
    }
    fn wide(self) -> bool {
        matches!(self, Slot::Banner | Slot::Background)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Page {
    #[default]
    Me,
    Pictures,
    Card,
    Discord,
    Frame,
    Badges,
    Socials,
    Games,
    Links,
    Music,
    Order,
}

const PAGES: [(Page, &str); 11] = [
    (Page::Me, "Who you are"),
    (Page::Pictures, "Pictures"),
    (Page::Card, "Look of the card"),
    (Page::Discord, "My Discord card"),
    (Page::Frame, "Avatar decoration"),
    (Page::Badges, "Badges"),
    (Page::Socials, "Socials"),
    (Page::Games, "Games"),
    (Page::Links, "Links and projects"),
    (Page::Music, "Music"),
    (Page::Order, "Order"),
];

/// A picture found: how it is shown in the gallery, and what is taken.
#[derive(Clone)]
struct Found {
    thumb: String,
    full: String,
}

/// The gallery under a picture's field.
struct Gallery {
    slot: Slot,
    moving: bool,
    /// Showing avatars of people on your Discord, not a web search.
    people: bool,
    typed: String,
    /// What was asked for last (None: nothing yet), and when typing changed it.
    asked: Option<(bool, String)>,
    edited: Option<Instant>,
    found: Vec<Found>,
    waiting: usize,
    error: Option<String>,
}

#[derive(Default)]
pub struct Desk {
    page: Page,
    /// The profile fills the window.
    pub(super) full: bool,
    gallery: Option<Gallery>,
    /// Links that were looked behind: what was wrong with them, if something was.
    links: HashMap<String, Option<String>>,
    /// The links as they are, and since when: one being typed isn't asked for.
    settled: HashMap<Slot, (String, Instant)>,
    file: Option<(Slot, Receiver<Result<String, String>>)>,
    find: String,
    people: Vec<Found>,
    tune: String,
    tune_edited: Option<Instant>,
    tune_asked: Option<String>,
    songs: Vec<Song>,
    tune_waiting: bool,
    tune_error: Option<String>,
}

/// An address that is a file itself, by its ending.
fn direct(url: &str) -> bool {
    url.starts_with(SCHEME) || PICTURES.contains(&ending(url).as_str()) || SONGS.contains(&ending(url).as_str())
}

impl Desk {
    /// Links that may be pages, once they stand still: what is behind them is asked for.
    fn look_behind(&mut self, bio: &mut Bio, ctx: &egui::Context) -> Vec<Job> {
        let slots = [Slot::Avatar, Slot::Banner, Slot::Background, Slot::Cover].into_iter().chain((0..bio.games.len()).map(Slot::Game)).chain((0..bio.works.len()).map(Slot::Work));
        let mut jobs = Vec::new();
        for slot in slots {
            let Some(url) = slot.of(bio).map(|v| v.trim().to_owned()) else { continue };
            if !url.starts_with("https://") || direct(&url) || self.links.contains_key(&url) {
                continue;
            }
            let (was, since) = self.settled.entry(slot).or_insert_with(|| (String::new(), Instant::now()));
            if *was != url {
                (*was, *since) = (url, Instant::now());
            } else if since.elapsed() > Duration::from_millis(500) {
                self.links.insert(url.clone(), None);
                jobs.push(Job::Real(url));
                continue;
            }
            ctx.request_repaint_after(Duration::from_millis(200));
        }
        jobs
    }

    /// The page with what is put back.
    pub(super) fn at_order(&self) -> bool {
        self.page == Page::Order
    }
    pub(super) fn page_number(&self) -> u8 {
        self.page as u8
    }

    /// What is behind `url`: it takes the link's place wherever that is. True
    /// when it did.
    pub(super) fn looked(&mut self, url: &str, result: Result<String, String>, bio: &mut Bio) -> bool {
        let mut changed = false;
        match result {
            Ok(real) => {
                self.links.insert(real.clone(), None);
                let (games, works) = (bio.games.iter_mut().map(|g| &mut g.image), bio.works.iter_mut().map(|w| &mut w.image));
                for v in [&mut bio.avatar, &mut bio.banner, &mut bio.background, &mut bio.cover].into_iter().chain(games).chain(works) {
                    if v.trim() == url && *v != real {
                        *v = real.clone();
                        changed = true;
                    }
                }
            }
            Err(e) => drop(self.links.insert(url.to_owned(), Some(e))),
        }
        changed
    }

    /// A picture service's answer, for the gallery that asked.
    pub(super) fn pictures(&mut self, tag: &str, result: Result<Value, String>) {
        let Some(g) = &mut self.gallery else { return };
        let mut parts = tag.trim_start_matches(TAG).splitn(2, '|');
        let (from, words) = (parts.next().unwrap_or_default(), parts.next().unwrap_or_default());
        if g.asked != Some((false, words.to_owned())) {
            return;
        }
        g.waiting = g.waiting.saturating_sub(1);
        match result {
            Ok(v) => {
                let pics = match from {
                    "wall" => studio::from_wallhaven(&v),
                    "anime" => studio::from_safebooru(&v),
                    _ => studio::from_openverse(&v),
                };
                g.found.extend(pics.into_iter().map(|p| Found { thumb: small(&p.thumb), full: p.full }));
            }
            Err(e) => g.error = Some(e),
        }
    }

    /// Songs whose name is like what was typed (iTunes Search).
    pub(super) fn songs_found(&mut self, query: &str, result: Result<Vec<Song>, String>) {
        if self.tune_asked.as_deref() != Some(query) {
            return;
        }
        self.tune_waiting = false;
        self.tune_error = result.as_ref().err().cloned();
        self.songs = result.unwrap_or_default();
    }

    /// GIFs from Discord's own search, for the gallery that asked.
    pub(super) fn gifs(&mut self, query: &Option<String>, result: &Result<Vec<Gif>, String>) {
        let Some(g) = self.gallery.as_mut().filter(|g| g.asked == Some((true, query.clone().unwrap_or_default()))) else { return };
        g.waiting = 0;
        match result {
            Ok(list) => g.found = list.iter().filter(|g| g.animated().starts_with("https://")).map(|g| Found { thumb: g.still().to_owned(), full: g.animated().to_owned() }).collect(),
            Err(e) => g.error = Some(e.clone()),
        }
    }
}

impl super::control::ControlCentre {
    pub(crate) fn bio_gifs(&mut self, query: &Option<String>, result: &Result<Vec<Gif>, String>) {
        self.bio.gifs(query, result);
    }
}

/// Safebooru gives whole drawings only: its small ones are beside them.
fn small(url: &str) -> String {
    match url.strip_prefix("https://safebooru.org/images/").and_then(|p| p.split_once('/')) {
        Some((dir, file)) => format!("https://safebooru.org/thumbnails/{dir}/thumbnail_{}.jpg", file.rsplit_once('.').map_or(file, |f| f.0)),
        None => url.to_owned(),
    }
}

/// Copies `from` to RustCord's folder; the address it has there.
fn keep_file(from: &std::path::Path, used: &str) -> Result<String, String> {
    if std::fs::metadata(from).map_err(|e| e.to_string())?.len() > MAX_FILE {
        return Err(trf("it is larger than {n} MB", &[("n", &(MAX_FILE >> 20))]));
    }
    let end = from.extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase();
    if !PICTURES.contains(&end.as_str()) && !SONGS.contains(&end.as_str()) {
        return Err(tr("it isn't a picture RustCord can show").to_owned());
    }
    let dir = person_look::dir().ok_or_else(|| tr("RustCord couldn't write that file.").to_owned())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    // (Those taken before that nothing uses any more.)
    for old in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
        let name = old.file_name().to_string_lossy().into_owned();
        if name.starts_with("bio-") && !used.contains(&name) {
            let _ = std::fs::remove_file(old.path());
        }
    }
    let name = format!("bio-{}.{end}", chrono::Utc::now().timestamp_millis());
    std::fs::copy(from, dir.join(&name)).map_err(|e| e.to_string())?;
    Ok(format!("{SCHEME}{name}"))
}

/// Asks for a file and takes it, on a thread.
fn choose_file(ctx: &egui::Context, song: bool, used: String) -> Option<Receiver<Result<String, String>>> {
    let (title, kinds): (_, &[&str]) = if song { ("Choose a song", &SONGS) } else { ("Choose a Picture", &PICTURES) };
    let path = rfd::FileDialog::new().set_title(tr(title)).add_filter(tr(title), kinds).pick_file()?;
    let (tx, rx) = std::sync::mpsc::channel();
    let ctx = ctx.clone();
    std::thread::Builder::new()
        .name("rustcord-bio-file".into())
        .spawn(move || {
            let _ = tx.send(keep_file(&path, &used));
            ctx.request_repaint();
        })
        .ok()?;
    Some(rx)
}

// ---- drawing ---------------------------------------------------------------

/// The part of a `size` picture that fills `rect`: `at` across and down, and how near.
fn part(rect: Vec2, size: Vec2, at: [f32; 3]) -> Rect {
    let k = (rect.x / rect.y.max(1.0)) / (size.x / size.y.max(1.0)).max(0.001);
    let shown = if k < 1.0 { vec2(k, 1.0) } else { vec2(1.0, 1.0 / k) } / (at[2] / 100.0).max(1.0);
    Rect::from_min_size(pos2((1.0 - shown.x) * at[0] / 100.0, (1.0 - shown.y) * at[1] / 100.0), shown)
}

/// A picture, GIF or clip over all of `rect`, moving if it does. `fade`: it
/// melts away towards the bottom. False while there is nothing to show.
pub(in crate::ui) fn media(ui: &Ui, rect: Rect, rounding: Rounding, url: &str, at: [f32; 3], fade: bool) -> bool {
    let shapes = media_shapes(ui.ctx(), rect, rounding, url, at, fade, false);
    let there = !shapes.is_empty();
    ui.painter().extend(shapes);
    there
}

/// What [`media`] draws: nothing while there is nothing to show. `bars`: a
/// film's black bars that are part of the picture are left out.
fn media_shapes(ctx: &egui::Context, rect: Rect, rounding: Rounding, url: &str, at: [f32; 3], fade: bool, bars: bool) -> Vec<Shape> {
    let url = url.trim();
    if !url.starts_with("https://") && !url.starts_with(SCHEME) {
        return Vec::new();
    }
    let kind = ending(url);
    let clip = kind == "mp4";
    let frame = matches!(kind.as_str(), "gif" | "mp4" | "webp").then(|| crate::video::frame_uri(&crate::video::effect_key(url, rect.width() * ctx.pixels_per_point()), crate::ui::animating())).flatten();
    let Some(uri) = frame.or_else(|| (!clip).then(|| url.to_owned())) else { return Vec::new() };
    let Ok(egui::load::TexturePoll::Ready { texture }) = egui::Image::new(uri.clone()).load_for_size(ctx, rect.size()) else { return Vec::new() };
    let seen = if bars { within_bars(ctx, url, &uri) } else { Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)) };
    let uv = part(rect.size(), texture.size * seen.size(), at);
    let uv = Rect::from_min_size(seen.min + uv.min.to_vec2() * seen.size(), uv.size() * seen.size());
    let slice = |r: Rect, rounding: Rounding, alpha: f32| {
        let y = |v: f32| uv.top() + uv.height() * (v - rect.top()) / rect.height();
        let uv = Rect::from_min_max(pos2(uv.left(), y(r.top())), pos2(uv.right(), y(r.bottom())));
        Shape::from(RectShape { fill_texture_id: texture.id, uv, ..RectShape::filled(r, rounding, Color32::WHITE.gamma_multiply(alpha)) })
    };
    if !fade {
        return vec![slice(rect, rounding, 1.0)];
    }
    let solid = rect.top() + (rect.height() * 0.4).floor();
    let top = slice(rect.with_max_y(solid + 1.0), Rounding { sw: 0.0, se: 0.0, ..rounding }, 1.0);
    let mut mesh = egui::Mesh::with_texture(texture.id);
    let v = uv.top() + uv.height() * (solid - rect.top()) / rect.height();
    for (y, v, alpha) in [(solid, v, 1.0), (rect.bottom(), uv.bottom(), 0.0)] {
        for (x, u) in [(rect.left(), uv.left()), (rect.right(), uv.right())] {
            mesh.vertices.push(egui::epaint::Vertex::new(pos2(x, y), pos2(u, v), Color32::WHITE.gamma_multiply(alpha)));
        }
    }
    mesh.indices.extend([0, 1, 2, 1, 3, 2]);
    vec![top, Shape::mesh(mesh)]
}

/// What of `url`'s picture is inside the black bars above and below it, or
/// beside it. A clip is looked at in several of its frames (`uri` is the one
/// now): one of them may be dark all over.
fn within_bars(ctx: &egui::Context, url: &str, uri: &str) -> Rect {
    type Looked = (Option<Vec2>, u8, Instant);
    static LOOKED: std::sync::Mutex<Option<HashMap<String, Looked>>> = std::sync::Mutex::new(None);
    const LOOKS: u8 = 12;
    let of = |bar: Option<Vec2>| bar.map_or(Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), |b| Rect::from_min_max(b.to_pos2(), Pos2::new(1.0, 1.0) - b));
    let known = |f: &dyn Fn(&mut HashMap<String, Looked>) -> Option<Looked>| f(LOOKED.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get_or_insert_with(HashMap::new));
    let (bar, looks, at) = known(&|m| m.get(url).copied()).unwrap_or((None, 0, Instant::now()));
    if looks >= LOOKS || (looks > 0 && at.elapsed() < Duration::from_millis(150)) {
        return of(bar);
    }
    let Ok(egui::load::ImagePoll::Ready { image }) = ctx.try_load_image(uri, egui::SizeHint::default()) else { return of(bar) };
    // (The least of all its frames; a still picture has one.)
    let bar = match (bar, black_bars(&image)) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    };
    let looks = if uri == url { LOOKS } else { looks + 1 };
    known(&|m| m.insert(url.to_owned(), (bar, looks, Instant::now())));
    of(bar)
}

/// How much of a picture is a black bar on its left and right, and above and
/// below (from 0 to 1, as much on both sides). None for one black all over.
fn black_bars(image: &egui::ColorImage) -> Option<Vec2> {
    let [w, h] = image.size;
    let dark = |x: usize, y: usize| {
        let c = image.pixels[y * w + x];
        c.r().max(c.g()).max(c.b()) <= 20
    };
    let across = |y: usize| (0..w).filter(|x| !dark(*x, y)).count() * 200 <= w;
    let down = |x: usize| (0..h).filter(|y| !dark(x, *y)).count() * 200 <= h;
    let top = (0..h).position(|y| !across(y))?;
    let left = (0..w).position(|x| !down(x))?;
    let bottom = (0..h).rev().position(|y| !across(y))?;
    let right = (0..w).rev().position(|x| !down(x))?;
    // Bars are alike on both sides: a dark sky or a dark floor isn't one. (A
    // point more: a bar's edge is smeared in a clip.)
    let bar = |a: usize, b: usize, all: usize| {
        let least = a.min(b);
        if a.abs_diff(b) * 25 > all || least * 50 < all || least * 5 > all * 2 { 0.0 } else { (a.max(b) + 1) as f32 / all as f32 }
    };
    Some(vec2(bar(left, right, w), bar(top, bottom, h)))
}

/// The background picked in the builder with what falls over it, behind one of
/// your Discord cards, under a shade for the text on it (`light`: a light one,
/// for dark text). None without one.
pub(in crate::ui) fn card_behind(ctx: &egui::Context, rect: Rect, rounding: Rounding, bio: &Bio, light: bool) -> Option<Shape> {
    let mut shapes = media_shapes(ctx, rect, rounding, &bio.background, bio.background_at, false, true);
    if shapes.is_empty() {
        return None;
    }
    // (Not a plain rectangle: that would turn to glass and hide the picture.)
    let dark = bio.card.dark / 100.0;
    let shade = [160.0, 370.0].map(|most| (most * dark).min(240.0) as u8).map(if light { Color32::from_white_alpha } else { Color32::from_black_alpha });
    shapes.push(super::blend(rect, rounding, shade, vec2(0.0, 1.0)));
    shapes.extend(weather(ctx, rect, bio.effect));
    Some(Shape::Vec(shapes))
}

/// Your name as the builder has it, once anything of it was changed there.
pub(in crate::ui) fn name_style(bio: &Bio) -> Option<DisplayNameStyle> {
    let new = Bio::default();
    let changed = !bio.display.trim().is_empty() || (bio.font, bio.name_effect, bio.accent) != (new.font, new.name_effect, new.accent);
    changed.then(|| DisplayNameStyle { font_id: bio.font, effect_id: bio.name_effect, colors: name_colors(bio) })
}

/// `fill` as it is. (LiquidGlass makes glass of rectangles, which shows what
/// lies under the whole layer: here that would leave out the profile's own
/// background. An outline drawn point by point it lets be.)
fn plain(ui: &Ui, rect: Rect, round: f32, fill: Color32) {
    let mut around = Vec::new();
    egui::epaint::tessellator::path::rounded_rectangle(&mut around, rect, Rounding::same(round.min(rect.width().min(rect.height()) / 2.0)));
    ui.painter().add(egui::Shape::convex_polygon(around, fill, Stroke::NONE));
}

/// `uri` in `rect`, or nothing while it isn't there (never egui's warning sign).
fn quiet(ui: &Ui, rect: Rect, uri: String, tint: Color32) -> bool {
    let image = egui::Image::new(uri).tint(tint);
    let there = matches!(image.load_for_size(ui.ctx(), rect.size()), Ok(egui::load::TexturePoll::Ready { .. }));
    if there {
        crate::ui::paint_contained(ui, rect, image);
    }
    there
}

/// `text` in one line no wider than `w`.
fn line(ui: &Ui, text: &str, font: FontId, color: Color32, w: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(w.max(1.0));
    ui.painter().layout_job(job)
}

/// What was pressed on the profile.
#[derive(Clone)]
enum Act {
    Open(String),
    Song,
    Seek(f32),
}

/// One of the small boxes on the card.
struct Tile {
    image: String,
    title: String,
    sub: String,
    more: String,
    url: String,
    /// Your Discord: its status as a dot. Or the clock.
    status: Option<String>,
    clock: bool,
}

/// All the profile shows, gathered before it is drawn.
struct Shown<'a> {
    bio: &'a Bio,
    me: Option<&'a User>,
    name: String,
    /// Pictures of badges, and those of your own making.
    badges: Vec<&'static str>,
    custom: Vec<&'a model::CustomBadge>,
    tiles: Vec<Tile>,
    song: crate::audio::TrackState,
    frost: bool,
}

fn clock_tile() -> Tile {
    Tile { image: String::new(), title: tr("Time").to_owned(), sub: chrono::Local::now().format("%-I:%M %p").to_string(), more: String::new(), url: String::new(), status: None, clock: true }
}

fn shown<'a>(bio: &'a Bio, me: Option<&'a User>, custom: &'a [model::CustomBadge], store: &crate::store::Store, audio: &crate::audio::AudioPlayer) -> Shown<'a> {
    let own = |s: &str| Some(s.trim().to_owned()).filter(|s| !s.is_empty());
    let name = own(&bio.display).or_else(|| own(&bio.username)).or_else(|| me.map(|u| crate::streamer::name(u).into_owned())).unwrap_or_else(|| tr("Your name").to_owned());
    let mut tiles = Vec::new();
    if let Some(u) = me.filter(|_| bio.discord) {
        let doing = store.activities_of(u.id);
        let (sub, image) = match (doing.iter().find(|a| a.kind != 4), doing.iter().find(|a| a.kind == 4).and_then(|a| a.state.clone())) {
            // (Listening: the song says more than "Spotify".)
            (Some(a), _) if a.kind == 2 => (a.details.clone().unwrap_or_else(|| a.name.clone()), a.large_image_url()),
            (Some(a), _) => (a.name.clone(), a.large_image_url()),
            (None, Some(said)) => (said, None),
            (None, None) => (tr("Currently doing nothing").to_owned(), None),
        };
        tiles.push(Tile { image: u.avatar_or_default(80), title: crate::streamer::name(u).into_owned(), sub, more: image.unwrap_or_default(), url: String::new(), status: Some(store.status_of(u.id).to_owned()), clock: false });
    }
    if bio.clock {
        tiles.push(clock_tile());
    }
    let tile = |image: &str, title: &str, sub: String, url: &str| Tile { image: image.to_owned(), title: title.trim().to_owned(), sub, more: String::new(), url: url.trim().to_owned(), status: None, clock: false };
    let both = |a: &str, b: &str| [a.trim(), b.trim()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
    for s in &bio.sections {
        match s {
            Section::Links => tiles.extend(bio.links.iter().filter(|l| !l.title.trim().is_empty()).map(|l| tile(&l.icon, &l.title, l.about.trim().to_owned(), &l.url))),
            Section::Games => tiles.extend(bio.games.iter().filter(|g| !g.name.trim().is_empty()).map(|g| tile(&g.image, &g.name, both(&g.username, &g.about), &g.url))),
            Section::Portfolio => tiles.extend(bio.works.iter().filter(|w| !w.title.trim().is_empty()).map(|w| tile(&w.image, &w.title, w.about.trim().to_owned(), &w.url))),
            _ => {}
        }
    }
    let worn = bio.shows(Section::Badges);
    Shown {
        name,
        badges: badges::ALL.iter().filter(|b| worn && bio.badges.contains(b.id)).map(|b| b.icon).collect(),
        custom: custom.iter().filter(|b| worn && b.on).collect(),
        tiles,
        song: audio.state(bio.music.trim()),
        frost: false,
        bio,
        me,
    }
}

/// The background and what moves over it.
fn behind(ui: &Ui, rect: Rect, rounding: Rounding, bio: &Bio) {
    plain(ui, rect, rounding.nw, rgb(bio.accent2));
    let picture = media_shapes(ui.ctx(), rect, rounding, &bio.background, bio.background_at, false, true);
    if !picture.is_empty() {
        ui.painter().extend(picture);
        plain(ui, rect, rounding.nw, Color32::from_black_alpha(70));
    }
    ui.painter().extend(weather(ui.ctx(), rect, bio.effect));
}

/// Snow, rain or stars over `rect`, never past its edges.
fn weather(ctx: &egui::Context, rect: Rect, effect: BioEffect) -> Vec<Shape> {
    let mut shapes = Vec::new();
    if effect == BioEffect::None {
        return shapes;
    }
    let time = if crate::ui::may_animate() { ctx.input(|i| i.time) as f32 } else { 0.0 };
    // (From its number alone: nothing to keep between frames.)
    let of = |i: usize, k: u32| ((i as u32).wrapping_mul(2_654_435_761).wrapping_add(k.wrapping_mul(0x9e37_79b9)).rotate_left(k * 7 + 5).wrapping_mul(0x85eb_ca6b) >> 8) as f32 / 16_777_216.0;
    let seen = |a: f32| Color32::WHITE.gamma_multiply(a);
    for i in 0..(rect.area() / 4200.0).clamp(30.0, 220.0) as usize {
        let (x, y, z) = (of(i, 1), of(i, 2), of(i, 3));
        let at = |x: f32, y: f32| rect.min + vec2(x.rem_euclid(1.0) * rect.width(), y.rem_euclid(1.0) * rect.height());
        shapes.push(match effect {
            BioEffect::Snow => Shape::circle_filled(at(x + (time * 0.4 + z * 9.0).sin() * 0.012, y + time * (0.03 + z * 0.05)), 1.0 + z * 1.8, seen(0.35 + z * 0.5)),
            BioEffect::Rain => {
                let from = at(x, y + time * (0.9 + z * 0.7));
                Shape::line_segment([from, from + vec2(-1.0, 9.0 + z * 9.0)], Stroke::new(1.0_f32, seen(0.16 + z * 0.22)))
            }
            _ => Shape::circle_filled(at(x, y), 0.6 + z * 1.3, seen(0.15 + 0.75 * (0.5 + 0.5 * (time * (0.6 + z * 1.6) + x * 40.0).sin()))),
        });
    }
    shapes.retain(|s| rect.contains_rect(s.visual_bounding_rect()));
    if crate::ui::may_animate() {
        ctx.request_repaint_after(Duration::from_millis(33));
    }
    shapes
}

/// A glass panel of the profile, its edge alight.
/// (`frost`: the background is in a layer under this one, and blurs through.)
fn panel(ui: &Ui, rect: Rect, bio: &Bio, k: f32, frost: bool) {
    let p = ui.painter();
    let round = bio.round * k;
    let edge = bio.edge / 100.0;
    for i in 1..=6 {
        p.rect_stroke(rect.expand(i as f32 * 1.4 * k), round + i as f32 * 1.4 * k, Stroke::new(1.6 * k, rgb(bio.accent).gamma_multiply(edge * 0.13 * (1.0 - i as f32 / 7.0))));
    }
    if frost && super::active() {
        super::mark(rect, model::Part::Profiles, super::gpu::Pulse::Still, 0.0);
        p.rect_filled(rect, round, Color32::from_rgb(20, 20, 24));
    }
    plain(ui, rect, round, Color32::from_black_alpha((bio.solid / 100.0 * 255.0) as u8));
}

/// White, `a` of 255 solid.
fn white(a: u8) -> Color32 {
    // (egui's own `from_white_alpha` counts in light, and comes out far brighter.)
    Color32::from_rgba_premultiplied(a, a, a, a)
}

const PAD: f32 = 18.0;
const AVATAR: f32 = 68.0;
const TILE: f32 = 58.0;
const SONG: f32 = 64.0;

/// Draws the profile in `area`, as large as fits up to `most` times its size.
fn profile(ui: &mut Ui, area: Rect, s: &Shown, most: f32) -> (Option<Act>, Rect) {
    // How high it is at its usual size decides how large it can be.
    let usual = laid(ui, area, s, 1.0, false).0;
    let k = most.min((area.height() - 28.0) / usual).min((area.width() - 40.0) / 560.0).max(0.45);
    let (h, _, _) = laid(ui, area, s, k, false);
    let w = 560.0 * k;
    let top = Rect::from_center_size(area.center(), vec2(w, h.min(area.height())));
    let (_, act, card) = laid(ui, top, s, k, true);
    (act, card)
}

/// The profile `k` times its usual size, from the top of `area` down: how high
/// it is and what was pressed. It is only measured unless `draw`.
fn laid(ui: &mut Ui, area: Rect, s: &Shown, k: f32, draw: bool) -> (f32, Option<Act>, Rect) {
    let bio = s.bio;
    let accent = rgb(bio.accent);
    let (w, pad) = (560.0 * k, PAD * k);
    let left = area.center().x - w / 2.0;
    let inner = w - 2.0 * pad;
    let middle = bio.layout == BioLayout::Middle;
    let av = AVATAR * k * if middle { 1.2 } else { 1.0 };
    let banner = !bio.banner.trim().is_empty();
    let mut act = None;

    // ---- heights
    let about = Some(bio.about.trim()).filter(|a| !a.is_empty() && bio.shows(Section::About));
    let text_w = if middle { inner } else { inner - av - 14.0 * k };
    let font = FontId::proportional(13.5 * k);
    let wrapped = |text: &str| {
        let mut job = egui::text::LayoutJob::simple(text.to_owned(), font.clone(), white(215), text_w);
        job.halign = if middle { egui::Align::Center } else { egui::Align::LEFT };
        job
    };
    let about_h = about.map_or(0.0, |a| ui.painter().layout_job(wrapped(a)).size().y + 4.0 * k);
    // (Your own on Discord until you write one.)
    let real = s.me.map(|u| crate::streamer::username(u).into_owned()).unwrap_or_default();
    let username = self::username(bio).unwrap_or(&real).trim_start_matches('@');
    let user_h = if username.is_empty() { 0.0 } else { 17.0 * k };
    let name_h = 28.0 * k;
    let badge_h = 24.0 * k;
    let any_badge = !s.badges.is_empty() || !s.custom.is_empty();
    // (In the middle the picture stands over the card's edge.)
    let over = if middle { av * 0.5 } else { 0.0 };
    let text_h = name_h + user_h + about_h + if middle && any_badge { badge_h + 6.0 * k } else { 0.0 };
    let head_top = if middle { av * 0.5 + 8.0 * k } else if banner { pad + 40.0 * k } else { pad };
    let head_h = if middle { text_h } else { text_h.max(av) };
    let rows = s.tiles.len().div_ceil(2) as f32;
    let tiles_h = if rows > 0.0 { rows * (TILE + 8.0) * k + 8.0 * k } else { 0.0 };
    let signs = signs_of(bio);
    let signs_h = signs_height(signs.len(), inner, k);
    let place = Some(bio.place.trim()).filter(|p| !p.is_empty());
    let status = Some(bio.status.trim()).filter(|p| !p.is_empty());
    let foot_h = if place.is_some() || status.is_some() { 22.0 * k } else { 0.0 };
    let card_h = head_top + head_h + 12.0 * k + tiles_h + signs_h + foot_h + pad * 0.6;
    let has_song = !bio.song.trim().is_empty() || !bio.music.trim().is_empty();
    let all = over + card_h + if has_song { (10.0 + SONG) * k } else { 0.0 };
    if !draw {
        return (all, None, Rect::NOTHING);
    }

    // ---- the card
    let card = Rect::from_min_size(pos2(left, area.top() + over), vec2(w, card_h));
    let p = ui.painter().clone();
    panel(ui, card, bio, k, s.frost);
    if banner {
        let r = bio.round * k;
        media(ui, card.with_max_y(card.top() + (head_top + av * 0.55).min(card_h)), Rounding { nw: r, ne: r, sw: 0.0, se: 0.0 }, &bio.banner, bio.banner_at, true);
    }
    p.rect_stroke(card, bio.round * k, Stroke::new(1.0 + 1.2 * k * bio.edge / 100.0, accent.gamma_multiply(bio.edge / 100.0)));

    // The picture, and the frame around it.
    let face = Rect::from_center_size(if middle { pos2(card.center().x, card.top()) } else { pos2(card.left() + pad + av / 2.0, card.top() + head_top + av / 2.0) }, Vec2::splat(av));
    if !media(ui, face, Rounding::same(av / 2.0), &bio.avatar, bio.avatar_at, false) {
        crate::ui::paint_avatar(ui, face, s.me.map(|u| u.avatar_or_default(160)), &s.name);
    }
    if !bio.effects.decoration.is_empty() {
        let with = User { avatar_decoration_data: Some(AvatarDecoration { asset: bio.effects.decoration.clone(), sku_id: None }), ..User::default() };
        if let Some(uri) = crate::ui::decoration_uri(&with, true) {
            quiet(ui, face.expand(av * 0.1), uri, Color32::WHITE);
        }
    }

    // The nameplate behind the name (Discord's "behind my name").
    if !bio.effects.plate.is_empty() {
        let user = User { collectibles: Some(Box::new(Collectibles { nameplate: Some(Nameplate { asset: bio.effects.plate.clone(), palette: Some(bio.effects.palette.clone()), label: None, sku_id: None }) })), ..User::default() };
        let top0 = card.top() + head_top + if middle { 0.0 } else { ((av - text_h) / 2.0).max(0.0) };
        let strip = if middle {
            Rect::from_center_size(pos2(card.center().x, top0 + name_h / 2.0), vec2(inner.min(260.0 * k), name_h + 8.0 * k))
        } else {
            Rect::from_min_max(pos2(face.right() + 8.0 * k, top0 - 3.0 * k), pos2(card.right() - pad, top0 + name_h + 3.0 * k))
        };
        crate::ui::paint_nameplate(ui, strip, 8.0 * k, &user, Plate::MemberList, false, false, None);
    }

    // The name in Discord's own name styles, the badges beside or under it.
    let styled = User { display_name_styles: Some(DisplayNameStyle { font_id: bio.font, effect_id: bio.name_effect, colors: name_colors(bio) }), ..User::default() };
    let mut y = card.top() + head_top + if middle { 0.0 } else { ((av - text_h) / 2.0).max(0.0) };
    let text_x = if middle { card.center().x } else { face.right() + 14.0 * k };
    let align = if middle { Align2::CENTER_CENTER } else { Align2::LEFT_CENTER };
    if bio.name_effect == 6 {
        // A wide halo under Discord's own, which is made for small names.
        let g = p.layout_no_wrap(s.name.clone(), crate::ui::name_font(&styled, bold_font(21.0 * k)), accent);
        let at = align.anchor_size(pos2(text_x, y + name_h / 2.0), g.size()).min;
        for i in 0..24 {
            let off = egui::Vec2::angled(i as f32 * 0.785) * (2.0 + (i / 8) as f32 * 2.2) * k;
            p.galley_with_override_text_color(at + off, g.clone(), accent.gamma_multiply(0.07 - (i / 8) as f32 * 0.018));
        }
    }
    let named = crate::ui::paint_styled_name(&p, pos2(text_x, y + name_h / 2.0), align, &s.name, bold_font(21.0 * k), &styled, Color32::WHITE);
    let pill = |p: &egui::Painter, ui: &Ui, from: Pos2, room: f32, centred: bool| {
        let (one, space) = (15.0 * k, 5.0 * k);
        let count = s.badges.len() + s.custom.len();
        let fit = (((room - 14.0 * k) / (one + space)) as usize).max(1);
        // (No room for all: how many more there are, in the last one's place.)
        let shown = if count > fit { fit.saturating_sub(1) } else { count };
        let cells = shown + usize::from(count > shown);
        let width = cells as f32 * (one + space) - space + 14.0 * k;
        let at = Rect::from_min_size(pos2(if centred { from.x - width / 2.0 } else { from.x }, from.y - badge_h / 2.0), vec2(width, badge_h));
        plain(ui, at, badge_h / 2.0, white(40));
        let cell = |i: usize| Rect::from_center_size(pos2(at.left() + 7.0 * k + one / 2.0 + i as f32 * (one + space), at.center().y), Vec2::splat(one));
        for i in 0..shown {
            match s.badges.get(i) {
                Some(icon) => _ = quiet(ui, cell(i), badge(ui, icon, one), Color32::WHITE),
                None => super::control::paint_custom_badge(ui, cell(i), s.custom[i - s.badges.len()]),
            }
        }
        if count > shown {
            p.text(cell(shown).center(), Align2::CENTER_CENTER, format!("+{}", count - shown), medium(10.0 * k), Color32::WHITE);
        }
    };
    if any_badge && !middle {
        let from = named.right() + 10.0 * k;
        pill(&p, ui, pos2(from, y + name_h / 2.0), card.right() - pad - from, false);
    }
    y += name_h;
    if any_badge && middle {
        pill(&p, ui, pos2(text_x, y + badge_h / 2.0 + 2.0 * k), inner, true);
        y += badge_h + 6.0 * k;
    }
    if !username.is_empty() {
        p.text(pos2(text_x, y + user_h / 2.0), align, format!("@{username}"), medium(13.0 * k), white(225));
        y += user_h;
    }
    if let Some(a) = about {
        let typed = if bio.typing && crate::ui::may_animate() { typed_so_far(ui, a) } else { a.to_owned() };
        let g = p.layout_job(wrapped(&typed));
        p.galley(pos2(text_x, y + 2.0 * k), g, Color32::WHITE);
    }

    // The small boxes, two in a row (one alone takes all of it).
    let mut y = card.top() + head_top + head_h + 12.0 * k;
    for (i, t) in s.tiles.iter().enumerate() {
        let alone = i + 1 == s.tiles.len() && i % 2 == 0;
        let wide = if alone { inner } else { (inner - 8.0 * k) / 2.0 };
        let r = Rect::from_min_size(pos2(card.left() + pad + (i % 2) as f32 * (wide + 8.0 * k), y + (i / 2) as f32 * (TILE + 8.0) * k), vec2(wide, TILE * k));
        if tile_ui(ui, r, t, bio, k, i) && t.url.starts_with("http") {
            act = Some(Act::Open(t.url.clone()));
        }
    }
    y += tiles_h;

    // The services, as white signs that shine.
    act = signs_ui(ui, pos2(card.center().x, y), inner, &signs, bio, k).or(act);
    y += signs_h;
    if foot_h > 0.0 {
        let mut x = card.left() + pad;
        for (glyph, text) in [(icon::PIN, place), (icon::EMOJI, status)] {
            let Some(text) = text else { continue };
            let r = p.text(pos2(x, y + foot_h / 2.0), Align2::LEFT_CENTER, glyph, icon_font(12.0 * k), white(200));
            let g = line(ui, text, FontId::proportional(12.0 * k), white(200), inner / 2.0 - 26.0 * k);
            p.galley(pos2(r.right() + 5.0 * k, y + (foot_h - g.size().y) / 2.0), g.clone(), Color32::WHITE);
            x = r.right() + g.size().x + 20.0 * k;
        }
    }
    if has_song {
        let r = Rect::from_min_size(pos2(left, card.bottom() + 10.0 * k), vec2(w, SONG * k));
        act = song_ui(ui, r, s, k).or(act);
    }
    (all, act, card)
}

/// The username written in the builder: a dot alone isn't one.
pub(in crate::ui) fn username(bio: &Bio) -> Option<&str> {
    Some(bio.username.trim()).filter(|u| u.chars().any(char::is_alphanumeric))
}

/// The services on the card, those that lead somewhere.
fn signs_of(bio: &Bio) -> Vec<(&Social, Option<&'static Service>)> {
    if !bio.shows(Section::Socials) {
        return Vec::new();
    }
    bio.socials.iter().filter(|x| leads_to(x).is_some() || !x.label.trim().is_empty()).map(|x| (x, service(&x.kind))).collect()
}

/// A sign and what is between two, and how many stand in a row `w` wide.
fn signs_row(w: f32, k: f32) -> (f32, f32, usize) {
    let (sign, gap) = (24.0 * k, 12.0 * k);
    (sign, gap, (((w + gap) / (sign + gap)) as usize).max(1))
}

fn signs_height(count: usize, w: f32, k: f32) -> f32 {
    let (sign, gap, in_row) = signs_row(w, k);
    count.div_ceil(in_row) as f32 * (sign + gap) + if count == 0 { 0.0 } else { 6.0 * k }
}

/// The signs in rows `w` wide, from `top` down.
fn signs_ui(ui: &Ui, top: Pos2, w: f32, signs: &[(&Social, Option<&Service>)], bio: &Bio, k: f32) -> Option<Act> {
    let (p, accent) = (ui.painter(), rgb(bio.accent));
    let (sign, gap, in_row) = signs_row(w, k);
    let mut act = None;
    for (i, (social, of)) in signs.iter().enumerate() {
        let row = i / in_row;
        let here = signs.len().saturating_sub(row * in_row).min(in_row);
        let start = top.x - (here as f32 * (sign + gap) - gap) / 2.0;
        let r = Rect::from_min_size(pos2(start + (i % in_row) as f32 * (sign + gap), top.y + row as f32 * (sign + gap)), Vec2::splat(sign));
        let hit = ui.interact(r.expand(gap / 2.0), ui.id().with(("bio_social", i, k.to_bits())), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        let r = if hit.hovered() { r.expand(2.0 * k) } else { r };
        match of {
            Some(of) => {
                let uri = self::sign(ui, of, 28.0 * k);
                for g in [3.0, 1.6] {
                    egui::Image::new(uri.clone()).tint(accent.gamma_multiply(0.14)).paint_at(ui, r.expand(g * k));
                }
                egui::Image::new(uri).tint(accent).paint_at(ui, r);
            }
            None => drop(p.text(r.center(), Align2::CENTER_CENTER, icon::LINK, icon_font(sign * 0.8), accent)),
        }
        let name = if social.label.trim().is_empty() { of.map_or_else(|| social.url.clone(), |o| o.name.clone()) } else { social.label.clone() };
        if hit.on_hover_text(name).clicked() {
            act = leads_to(social).map(Act::Open).or(act);
        }
    }
    act
}

/// The clock, the song and the services, on one of your Discord cards.
pub(in crate::ui) fn on_card(ui: &mut Ui, bio: &Bio, audio: &crate::audio::AudioPlayer) {
    // (Nobody asked for a clock who never opened the builder.)
    if *bio == Bio::default() {
        return;
    }
    let (w, k) = (ui.available_width(), 0.88);
    let song = audio.state(bio.music.trim());
    let s = Shown { bio, me: None, name: String::new(), badges: Vec::new(), custom: Vec::new(), tiles: Vec::new(), song, frost: false };
    let mut act = None;
    let place = |ui: &mut Ui, h: f32| {
        ui.add_space(10.0);
        ui.allocate_exact_size(vec2(w, h), Sense::hover()).0
    };
    if bio.clock && bio.card.shows(CardPart::Clock) {
        let r = place(ui, TILE * k);
        tile_ui(ui, r, &clock_tile(), bio, k, 90);
    }
    if (!bio.song.trim().is_empty() || !bio.music.trim().is_empty()) && bio.card.shows(CardPart::Song) {
        let r = place(ui, SONG * k);
        act = song_ui(ui, r, &s, k);
    }
    let signs = signs_of(bio);
    if !signs.is_empty() && bio.card.shows(CardPart::Socials) {
        let r = place(ui, signs_height(signs.len(), w, k) - 12.0 * k);
        act = signs_ui(ui, r.center_top(), w, &signs, bio, k).or(act);
    }
    if let Some(act) = act {
        ui.data_mut(|d| d.insert_temp(Id::new("bio_card_act"), Some(act)));
        ui.ctx().request_repaint();
    }
}

/// The two colours a name is drawn in.
fn name_colors(bio: &Bio) -> Vec<u32> {
    let of = |[r, g, b]: Rgb| u32::from_be_bytes([0, r, g, b]);
    // (A glow is of one colour; the others run into a darker one.)
    let second = if bio.name_effect == 6 { bio.accent } else { bio.accent.map(|c| (u16::from(c) * 3 / 5) as u8) };
    vec![of(bio.accent), of(second)]
}

/// As much of `text` as is typed by now: written, left standing, taken back.
fn typed_so_far(ui: &Ui, text: &str) -> String {
    let all = text.chars().count();
    let (write, stand, back) = (all as f64 * 0.07, 3.0, all as f64 * 0.03);
    let time = ui.input(|i| i.time);
    let t = time % (write + stand + back + 0.6);
    let n = if t < write { t / 0.07 } else if t < write + stand { all as f64 } else { all as f64 - (t - write - stand) / 0.03 };
    ui.ctx().request_repaint_after(Duration::from_millis(40));
    let caret = if time % 1.0 < 0.5 { "|" } else { "" };
    text.chars().take(n.max(0.0) as usize).chain(caret.chars()).collect()
}

/// A small box. True when pressed.
fn tile_ui(ui: &mut Ui, r: Rect, t: &Tile, bio: &Bio, k: f32, i: usize) -> bool {
    let leads = t.url.starts_with("http");
    let hit = ui.interact(r, ui.id().with(("bio_tile", i, k.to_bits())), if leads { Sense::click() } else { Sense::hover() });
    let p = ui.painter();
    let round = (bio.round * 0.7).min(TILE / 2.0) * k;
    plain(ui, r, round, white(if leads && hit.hovered() { 48 } else { 26 }));
    p.rect_stroke(r, round, Stroke::new(1.0_f32, white(34)));
    let pic = Rect::from_center_size(pos2(r.left() + r.height() / 2.0, r.center().y), Vec2::splat(r.height() - 16.0 * k));
    let circle = t.status.is_some() || t.clock;
    let rounding = Rounding::same(if circle { pic.width() / 2.0 } else { 8.0 * k });
    if t.clock {
        clock_face(ui, pic);
    } else if !media(ui, pic, rounding, &t.image, Bio::MIDDLE, false) {
        plain(ui, pic, rounding.nw, white(36));
        // (A link's sign may be an emoji; without either, its first letter.)
        let short = Some(t.image.trim()).filter(|i| !i.is_empty() && i.chars().count() <= 8);
        let emoji = short.and_then(|e| crate::ui::emoji_image(None, Some(e), false));
        if !emoji.is_some_and(|uri| quiet(ui, pic.shrink(8.0 * k), uri, Color32::WHITE)) {
            let first = || t.title.chars().next().map(|c| c.to_uppercase().collect::<String>()).unwrap_or_default();
            p.text(pic.center(), Align2::CENTER_CENTER, first(), bold_font(17.0 * k), Color32::WHITE);
        }
    }
    if let Some(status) = &t.status {
        crate::ui::paint_status_dot(ui, pic.right_bottom() - Vec2::splat(6.0 * k), 5.0 * k, status, Color32::from_rgb(22, 22, 26));
    }
    let mut right = r.right() - 10.0 * k;
    if !t.more.is_empty() {
        let at = Rect::from_center_size(pos2(right - pic.width() * 0.45, r.center().y), pic.size() * 0.9);
        if media(ui, at, Rounding::same(7.0 * k), &t.more, Bio::MIDDLE, false) {
            right = at.left() - 6.0 * k;
        }
    }
    let x = pic.right() + 10.0 * k;
    let title = line(ui, &t.title, bold_font(13.5 * k), Color32::WHITE, right - x);
    let sub = line(ui, &t.sub, FontId::proportional(11.5 * k), white(185), right - x);
    let h = title.size().y + if t.sub.is_empty() { 0.0 } else { sub.size().y + 1.0 };
    let top = r.center().y - h / 2.0;
    p.galley(pos2(x, top), title.clone(), Color32::WHITE);
    if !t.sub.is_empty() {
        p.galley(pos2(x, top + title.size().y + 1.0), sub, Color32::WHITE);
    }
    leads && hit.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// A clock with hands, as it is here.
fn clock_face(ui: &Ui, r: Rect) {
    use chrono::Timelike;
    let (p, c, half) = (ui.painter(), r.center(), r.width() / 2.0);
    let now = chrono::Local::now();
    // (Light: it stands on dark cards and on pictures.)
    let ink = Color32::from_rgb(20, 20, 24);
    plain(ui, r, half, Color32::from_rgb(244, 244, 248));
    p.circle_stroke(c, half, Stroke::new((half * 0.07).max(1.0), Color32::from_rgb(150, 150, 160)));
    let hand = |turn: f32, long: f32| c + egui::Vec2::angled(turn * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2) * half * long;
    for i in 0..12 {
        let turn = i as f32 / 12.0;
        p.line_segment([hand(turn, 0.82), hand(turn, 0.92)], Stroke::new(if i % 3 == 0 { 2.0_f32 } else { 1.0 }, ink.gamma_multiply(0.75)));
    }
    let (h, m, s) = (now.hour() as f32, now.minute() as f32, now.second() as f32);
    p.line_segment([c, hand((h % 12.0 + m / 60.0) / 12.0, 0.5)], Stroke::new((half * 0.13).max(2.0), ink));
    p.line_segment([c, hand((m + s / 60.0) / 60.0, 0.74)], Stroke::new((half * 0.09).max(1.5), ink));
    p.line_segment([c, hand(s / 60.0, 0.8)], Stroke::new(1.0_f32, Color32::from_rgb(225, 40, 40)));
    ui.ctx().request_repaint_after(Duration::from_secs(1));
}

/// Whether `url` is a song RustCord plays itself, rather than a page it is on.
pub(super) fn plays_here(url: &str) -> bool {
    SONGS.contains(&ending(url).as_str()) && (url.starts_with("https://") || url.starts_with(SCHEME))
}

/// The music player under the card.
fn song_ui(ui: &mut Ui, r: Rect, s: &Shown, k: f32) -> Option<Act> {
    let bio = s.bio;
    let accent = rgb(bio.accent);
    let p = ui.painter().clone();
    panel(ui, r, bio, k, s.frost);
    p.rect_stroke(r, bio.round * k, Stroke::new(1.0 + 1.2 * k * bio.edge / 100.0, accent.gamma_multiply(bio.edge / 100.0)));
    let pic = Rect::from_min_size(r.min + Vec2::splat(10.0 * k), Vec2::splat(r.height() - 20.0 * k));
    if !media(ui, pic, Rounding::same(8.0 * k), &bio.cover, Bio::MIDDLE, false) {
        plain(ui, pic, 8.0 * k, white(36));
        p.text(pic.center(), Align2::CENTER_CENTER, "\u{266a}", FontId::proportional(20.0 * k), Color32::WHITE);
    }
    let url = bio.music.trim();
    let own = plays_here(url);
    let button = Rect::from_center_size(pos2(pic.right() + 26.0 * k, r.center().y), Vec2::splat(28.0 * k));
    let mut act = None;
    if own || url.starts_with("http") {
        let hit = ui.interact(button, ui.id().with(("bio_play", k.to_bits())), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        plain(ui, button, button.width() / 2.0, if hit.hovered() { Color32::WHITE } else { white(225) });
        // (A page isn't played here: an arrow out, not a play button.)
        let glyph = if !own { icon::LINK } else if s.song.playing { icon::PAUSE } else { icon::PLAY };
        p.text(button.center(), Align2::CENTER_CENTER, glyph, icon_font(14.0 * k), Color32::from_rgb(16, 16, 18));
        let hint = if !own { "Opens in your browser" } else if s.song.playing { "Pause" } else { "Play" };
        if hit.on_hover_text(tr(hint)).clicked() {
            act = Some(if own { Act::Song } else { Act::Open(url.to_owned()) });
        }
    }
    let x = button.right() + 12.0 * k;
    let room = r.right() - 14.0 * k - x;
    let title = if bio.song.trim().is_empty() { tr("Music") } else { bio.song.trim() };
    let title = line(ui, title, bold_font(13.5 * k), Color32::WHITE, room);
    let artist = line(ui, bio.artist.trim(), FontId::proportional(11.5 * k), white(170), room - title.size().x - 10.0 * k);
    let top = r.top() + if own { 13.0 * k } else { (r.height() - title.size().y) / 2.0 };
    p.galley(pos2(x, top), title.clone(), Color32::WHITE);
    p.galley(pos2(x + title.size().x + 8.0 * k, top + title.size().y - artist.size().y - 1.0), artist, Color32::WHITE);
    if own {
        // Where it is, for real, and to go elsewhere in it.
        let (at, long) = (s.song.position, s.song.duration);
        let y = r.bottom() - 19.0 * k;
        let small = |x: f32, align: Align2, d: Option<Duration>| p.text(pos2(x, y), align, d.map_or("-:--".into(), crate::audio::fmt_time), FontId::proportional(10.5 * k), white(170));
        let a = small(x, Align2::LEFT_CENTER, Some(at));
        let b = small(r.right() - 14.0 * k, Align2::RIGHT_CENTER, long);
        let bar = Rect::from_min_max(pos2(a.left() + 32.0 * k, y - 2.0 * k), pos2(b.left() - 8.0 * k, y + 2.0 * k));
        let done = long.filter(|l| !l.is_zero()).map_or(0.0, |l| (at.as_secs_f32() / l.as_secs_f32()).min(1.0));
        p.rect_filled(bar, 2.0 * k, white(50));
        let upto = bar.with_max_x(bar.left() + bar.width() * done);
        p.rect_filled(upto, 2.0 * k, accent);
        p.circle_filled(upto.right_center(), 4.0 * k, Color32::WHITE);
        let hit = ui.interact(bar.expand2(vec2(0.0, 6.0)), ui.id().with(("bio_seek", k.to_bits())), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        if let Some(to) = hit.interact_pointer_pos().filter(|_| hit.clicked() && long.is_some()) {
            act = Some(Act::Seek((to.x - bar.left()) / bar.width()));
        }
        if s.song.playing {
            ui.ctx().request_repaint_after(Duration::from_millis(250));
        }
    }
    act
}

impl RustCord {
    fn glass_bio_draw(&mut self, ui: &mut Ui, rect: Rect, most: f32, frost: bool) {
        let me = self.store.me.as_ref();
        let look = &self.glass.look;
        let s = Shown { frost, ..shown(&look.bio, me, &look.profile.custom, &self.store, &self.audio) };
        let before = ui.clip_rect();
        ui.set_clip_rect(before.intersect(rect));
        let (act, card) = profile(ui, rect, &s, most);
        let sku = look.bio.effects.effect;
        ui.set_clip_rect(before);
        if sku != 0 && card != Rect::NOTHING {
            self.bio_effect(Sku(sku));
            self.paint_profile_effect(ui, card, Sku(sku), if frost { 2 } else { 1 }, if frost { 11 } else { 10 }, false);
        }
        if let Some(act) = act {
            self.glass_bio_act(ui.ctx(), act);
        }
    }

    /// What was pressed on one of your Discord cards, once it is drawn.
    pub(super) fn glass_card_act(&mut self, ctx: &egui::Context) {
        if let Some(act) = ctx.data_mut(|d| d.remove_temp::<Option<Act>>(Id::new("bio_card_act")).flatten()) {
            self.glass_bio_act(ctx, act);
        }
    }

    fn glass_bio_act(&mut self, ctx: &egui::Context, act: Act) {
        match act {
            Act::Open(url) => ctx.open_url(egui::OpenUrl::new_tab(url)),
            Act::Song => self.glass_bio_song(),
            Act::Seek(to) => {
                let url = self.glass.look.bio.music.trim().to_owned();
                self.audio.seek(&url, to);
            }
        }
    }

    /// Plays the profile's song, or pauses it.
    fn glass_bio_song(&mut self) {
        let url = self.glass.look.bio.music.trim().to_owned();
        // (One of this computer's isn't to be downloaded.)
        if let Some(file) = person_look::file_of(&url).filter(|_| !self.audio.cache.contains_key(&url)) {
            match std::fs::read(file) {
                Ok(bytes) => self.audio.remember(url.clone(), bytes.into()),
                Err(e) => return self.toast(e.to_string(), true),
            }
        }
        self.audio_toggle(&url);
    }

    /// The profile above the page that makes it.
    pub(super) fn glass_bio_stage(&mut self, ui: &mut Ui, t: &Theme) {
        let jobs = self.glass.bio.look_behind(&mut self.glass.look.bio, ui.ctx());
        self.studio_send(jobs);
        // (That page has the Discord card itself to look at.)
        if self.glass.bio.page != Page::Discord {
            // (Songs found need the room more.)
            let high = if self.glass.bio.page == Page::Music { 170.0 } else { 306.0 };
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), high), Sense::hover());
            behind(ui, rect, Rounding::same(12.0), &self.glass.look.bio);
            self.glass_bio_draw(ui, rect, 1.0, false);
            ui.painter().rect_stroke(rect, 12.0, Stroke::new(1.0_f32, white(28)));
            let corner = Rect::from_min_size(rect.right_top() + vec2(-122.0, 8.0), vec2(114.0, 32.0));
            // (A child of its own: what follows goes on under the profile.)
            let mut over = ui.new_child(egui::UiBuilder::new().max_rect(corner).layout(egui::Layout::right_to_left(egui::Align::Center)));
            if Button::secondary("Full screen").size(Size::Sm).show(&mut over, t).clicked() {
                self.glass.bio.full = true;
            }
            ui.add_space(8.0);
        }
        if let Some(page) = choice(ui, t, &PAGES, self.glass.bio.page) {
            let desk = &mut self.glass.bio;
            (desk.page, desk.gallery) = (page, None);
            desk.find.clear();
            // (What the card shows of your account, as opening it asks.)
            if let Some(me) = self.store.me_id().filter(|me| page == Page::Discord && !self.profiles.contains_key(&(*me, None))) {
                self.backend.send(Command::FetchProfile { user: me, guild: None });
            }
        }
        ui.add_space(6.0);
        let desc = "Your picture, banner, background, name, frame, effect, nameplate and badges go on your own cards everywhere in RustCord. Only you see them.";
        let mut shown = !self.glass.look.bio.apart;
        if switch(ui, t, "Show this on my Discord profile", desc, &mut shown) {
            self.glass.look.bio.apart = !shown;
            self.glass.touched();
        }
        ui.add_space(6.0);
    }

    /// The profile over the whole window, as a page of its own.
    pub(super) fn glass_bio_full(&mut self, ctx: &egui::Context) {
        let screen = ctx.screen_rect();
        let mut close = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape));
        let t = self.theme.clone();
        let language = if self.glass.language.is_empty() { crate::i18n::locale().to_owned() } else { self.glass.language.clone() };
        crate::i18n::within(&language, || {
            // (The background is a layer of its own: the card's glass blurs it.)
            egui::Area::new(Id::new("glass_bio_behind")).order(egui::Order::Middle).fixed_pos(screen.min).show(ctx, |ui| {
                // (Nothing under it is to be pressed.)
                ui.allocate_exact_size(screen.size(), Sense::click_and_drag());
                behind(ui, screen, Rounding::ZERO, &self.glass.look.bio);
            });
            ctx.move_to_top(egui::LayerId::new(egui::Order::Middle, Id::new("glass_bio_behind")));
            egui::Area::new(Id::new("glass_bio_full")).order(egui::Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
                self.glass_bio_draw(ui, screen, 1.6, true);
                let x = Rect::from_center_size(screen.right_top() + vec2(-34.0, 58.0), vec2(32.0, 32.0));
                ui.painter().circle_filled(x.center(), 18.0, Color32::from_black_alpha(130));
                close |= icon_button(&mut ui.new_child(egui::UiBuilder::new().max_rect(x)), &t, icon::CLOSE, Size::Sm, "Close").clicked();
            });
        });
        if close {
            self.glass.bio.full = false;
        }
    }

    /// The Profile Builder's settings, under the profile.
    pub(super) fn glass_bio_ui(&mut self, ui: &mut Ui, t: &Theme) {
        let before = self.glass.look.bio.clone();
        let custom = self.glass.look.profile.custom.clone();
        let mut asks = Vec::new();
        let page = self.glass.bio.page;
        if page == Page::Pictures && self.glass.bio.people.is_empty() {
            self.glass.bio.people = people_avatars(&self.store);
        }
        {
            let super::control::ControlCentre { look, bio: desk, .. } = &mut self.glass;
            let bio = &mut look.bio;
            match page {
                Page::Me => me_page(ui, t, bio),
                Page::Pictures => {
                    note(ui, t, "Search here, pick a face from your Discord, paste any link (a page's too), or take a file. GIFs and MP4 clips move.");
                    picture_field(ui, t, desk, bio, Slot::Avatar, "Avatar", &mut asks);
                    place_of(ui, t, &mut bio.avatar_at, !bio.avatar.trim().is_empty(), "avatar");
                    picture_field(ui, t, desk, bio, Slot::Banner, "Banner", &mut asks);
                    place_of(ui, t, &mut bio.banner_at, !bio.banner.trim().is_empty(), "banner");
                    picture_field(ui, t, desk, bio, Slot::Background, "Background", &mut asks);
                    place_of(ui, t, &mut bio.background_at, !bio.background.trim().is_empty(), "background");
                }
                Page::Card => card_page(ui, t, bio),
                Page::Frame | Page::Discord => {}
                Page::Badges => badges_page(ui, t, bio, custom.is_empty()),
                Page::Socials => socials_page(ui, t, desk, bio),
                Page::Games => games_page(ui, t, desk, bio, &mut asks),
                Page::Links => links_page(ui, t, desk, bio, &mut asks),
                Page::Music => {
                    music_search(ui, t, desk, bio, &mut asks);
                    field(ui, t, "Song", &mut bio.song, "Song title", 80);
                    field(ui, t, "Artist", &mut bio.artist, "Artist", 80);
                    picture_field(ui, t, desk, bio, Slot::Cover, "Cover", &mut asks);
                    picture_field(ui, t, desk, bio, Slot::Song, "Song file or link", &mut asks);
                    note(ui, t, "A sound file (MP3, OGG, WAV, FLAC, M4A) plays right here. A YouTube, Spotify or SoundCloud link opens in your browser.");
                }
                Page::Order => order_page(ui, t, bio),
            }
        }
        if page == Page::Frame {
            self.frame_page(ui, t);
        } else if page == Page::Discord {
            self.card_shape_page(ui, t);
        }
        for ask in asks {
            self.bio_ask(ui.ctx(), ask);
        }
        self.bio_file(ui.ctx());
        if self.glass.look.bio != before {
            self.glass.changed = true;
        }
    }

    fn bio_ask(&mut self, ctx: &egui::Context, ask: Ask) {
        match ask {
            Ask::File(slot) => {
                let used = format!("{}{}", self.glass.look.to_json(), self.glass.saved_presets);
                self.glass.bio.file = choose_file(ctx, slot == Slot::Song, used).map(|rx| (slot, rx));
            }
            Ask::Gifs(words) => self.backend.send(Command::FetchGifs(Some(words).filter(|w| !w.is_empty()))),
            Ask::Pictures(jobs) => self.studio_send(jobs),
            Ask::Songs(q) => self.studio_send(vec![Job::Songs(q)]),
        }
    }

    /// A file chosen, once it is here.
    fn bio_file(&mut self, _ctx: &egui::Context) {
        let Some(got) = self.glass.bio.file.as_ref().and_then(|(slot, rx)| Some((*slot, rx.try_recv().ok()?))) else { return };
        self.glass.bio.file = None;
        match got {
            (slot, Ok(at)) => {
                if let Some(v) = slot.of(&mut self.glass.look.bio) {
                    *v = at;
                }
            }
            (_, Err(e)) => self.toast(trf("Couldn't use this picture: {error}", &[("error", &e)]), true),
        }
    }

    /// Makes sure the effect `sku`'s layers are on their way (as the profile
    /// cards fetch theirs).
    fn bio_effect(&mut self, sku: Sku) {
        let key = format!("effect:{}", sku.0);
        if self.api_results.contains_key(&key) {
            return;
        }
        if let Some(product) = super::effects::bundled_product(sku) {
            self.api_results.insert(key, Ok(product));
        } else {
            let locale = discord::http::account_locale().unwrap_or_else(|| "en-US".into());
            self.api_get_once(&key, format!("/collectibles-products/{}?locale={}", sku.0, locale));
        }
    }

    /// Your account card as it is, and what makes its shape beside it.
    fn card_shape_page(&mut self, ui: &mut Ui, t: &Theme) {
        if self.glass.look.bio.apart {
            note(ui, t, "Turn on “Show this on my Discord profile” above to see your shape on it.");
            ui.add_space(6.0);
        }
        let width = self.glass.look.bio.card.width.min(ui.available_width() * 0.5);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 18.0;
            ui.vertical(|ui| {
                ui.set_width(width);
                self.account_card_shown(ui, width);
            });
            ui.vertical(|ui| {
                let look = &mut self.glass.look;
                card_shape(ui, t, &mut look.bio.card, &mut look.profile.corner);
            });
        });
    }

    /// Discord's avatar decoration, profile effect and nameplate: the same
    /// picker as "Profile and badges", worn on your bio card only.
    fn frame_page(&mut self, ui: &mut Ui, t: &Theme) {
        if !matches!(self.shop, Some(Ok(_))) && !std::mem::replace(&mut self.glass.asked_shop, true) {
            self.shop = None;
            self.backend.send(Command::FetchShop);
        }
        note(ui, t, "Around your picture, over your card, behind your name \u{2014} Discord's cosmetics. Only you see them.");
        ui.add_space(6.0);
        let me = self.store.me.clone();
        let (changed, _) = super::effects::page(ui, t, &mut self.glass.look.bio.effects, &self.shop, me.as_ref());
        if changed {
            self.glass.changed = true;
        }
    }
}

// ---- the pages -------------------------------------------------------------

/// What a page wants of the rest of RustCord.
enum Ask {
    File(Slot),
    Gifs(String),
    Pictures(Vec<Job>),
    Songs(String),
}

fn hint(text: &str) -> RichText {
    // (Faint: it isn't something typed.)
    RichText::new(tr(text)).color(white(70)).italics()
}

fn field(ui: &mut Ui, t: &Theme, label: &str, value: &mut String, says: &str, cap: usize) {
    ui.add_space(6.0);
    ui.label(RichText::new(tr(label)).size(12.5).color(t.header_secondary));
    ui.add_space(2.0);
    ui.add(TextEdit::singleline(value).hint_text(hint(says)).char_limit(cap).margin(vec2(10.0, 7.0)).desired_width(f32::INFINITY));
}

fn me_page(ui: &mut Ui, t: &Theme, bio: &mut Bio) {
    ui.columns(2, |c| {
        field(&mut c[0], t, "Display name", &mut bio.display, "Your name", 60);
        field(&mut c[1], t, "Username", &mut bio.username, "name (shown as @name)", 40);
        field(&mut c[0], t, "Status", &mut bio.status, "e.g. making things", 60);
        field(&mut c[1], t, "Place", &mut bio.place, "e.g. tokyo", 40);
    });
    ui.add_space(6.0);
    ui.label(RichText::new(tr("About")).size(12.5).color(t.header_secondary));
    ui.add_space(2.0);
    ui.add(TextEdit::multiline(&mut bio.about).hint_text(hint("A line or two about you")).char_limit(400).desired_rows(2).margin(vec2(10.0, 7.0)).desired_width(f32::INFINITY));
    ui.add_space(4.0);
    switch(ui, t, "Typed out", "The line about you writes itself, again and again.", &mut bio.typing);
    subheading(ui, t, "Font of the name");
    if let Some(font) = font_choice(ui, t, bio) {
        bio.font = font;
    }
    subheading(ui, t, "Effect on the name");
    if let Some(e) = choice(ui, t, &EFFECTS, bio.name_effect) {
        bio.name_effect = e;
    }
}

/// The fonts, each written in itself.
fn font_choice(ui: &mut Ui, t: &Theme, bio: &Bio) -> Option<u32> {
    let mut picked = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        for (id, name) in FONTS {
            let font = crate::style::dns_family(id).map_or_else(|| bold_font(17.0), |f| FontId::new(17.0, f));
            let typed = bio.display.trim();
            let g = line(ui, if typed.is_empty() { name } else { typed }, font, t.header_primary, 150.0);
            let (r, hit) = ui.allocate_exact_size(vec2(g.size().x.max(40.0) + 24.0, 38.0), Sense::click());
            let on = bio.font == id;
            ui.painter().rect(r, 8.0, if on || hit.hovered() { t.bg_selected } else { t.bg_hover }, Stroke::new(if on { 2.0_f32 } else { 0.0 }, t.accent));
            ui.painter().galley(r.center() - g.size() / 2.0, g, t.header_primary);
            if hit.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(name).clicked() {
                picked = Some(id);
            }
        }
    });
    picked
}

fn card_page(ui: &mut Ui, t: &Theme, bio: &mut Bio) {
    subheading(ui, t, "Theme");
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        for (name, main, back, solid, edge) in THEMES {
            if Button::secondary(name).size(Size::Sm).show(ui, t).clicked() {
                (bio.accent, bio.accent2, bio.solid, bio.edge) = (main, back, solid, edge);
            }
        }
    });
    ui.add_space(6.0);
    ui.columns(2, |c| {
        colour(&mut c[0], t, "Main colour", &mut bio.accent);
        colour(&mut c[1], t, "Colour behind", &mut bio.accent2);
    });
    subheading(ui, t, "Layout");
    if let Some(l) = choice(ui, t, &[(BioLayout::Side, "Picture at the side"), (BioLayout::Middle, "Picture in the middle")], bio.layout) {
        bio.layout = l;
    }
    subheading(ui, t, "Shape");
    amounts(ui, t, &mut [("How solid the card is", &mut bio.solid, 100.0, percent), ("Light of its edge", &mut bio.edge, 100.0, percent), ("Corners of the card", &mut bio.round, Bio::ROUND, pixels)]);
    subheading(ui, t, "Over the background");
    if let Some(e) = choice(ui, t, &[(BioEffect::None, "Nothing"), (BioEffect::Snow, "Snow"), (BioEffect::Rain, "Rain"), (BioEffect::Stars, "Stars")], bio.effect) {
        bio.effect = e;
    }
    subheading(ui, t, "On the card");
    switch(ui, t, "My Discord", "Your status, and what you are playing or listening to right now.", &mut bio.discord);
    switch(ui, t, "Clock", "The time where you are.", &mut bio.clock);
}

/// Shapes for your Discord cards to start from.
fn card_shapes() -> [(&'static str, Card); 6] {
    use CardPart::*;
    let hidden = |parts: &[CardPart]| parts.iter().copied().collect();
    let usual = Card::default();
    [
        ("Discord's", usual.clone()),
        ("Middle", Card { middle: true, picture: 104.0, banner: 120.0, icons: true, hidden: hidden(&[Status]), ..usual.clone() }),
        ("Poster", Card { width: 320.0, banner: 260.0, picture: 88.0, icons: true, ..usual.clone() }),
        ("Short", Card { banner: 70.0, picture: 64.0, icons: true, hidden: hidden(&[Nitro, Status, Look, CopyId]), ..usual.clone() }),
        ("Wide", Card { width: 420.0, banner: 140.0, picture: 96.0, icons: true, ..usual.clone() }),
        ("Only the background", Card { middle: true, picture: 110.0, banner: 90.0, dark: 35.0, icons: true, hidden: hidden(&[Banner, Nitro, Status]), ..usual }),
    ]
}

const CARD_PARTS: [(CardPart, &str); 15] = [
    (CardPart::Banner, "Banner"),
    (CardPart::Status, "Status"),
    (CardPart::Chips, "Server tag and badges"),
    (CardPart::About, "About"),
    (CardPart::Nitro, "Nitro countdown"),
    (CardPart::Clock, "Clock"),
    (CardPart::Song, "Song"),
    (CardPart::Socials, "Socials"),
    (CardPart::Edit, "Edit Profile"),
    (CardPart::Look, "My profile's look"),
    (CardPart::Presence, "Online status"),
    (CardPart::Badges, "Badges"),
    (CardPart::Orbs, "Orbs"),
    (CardPart::Switch, "Switch Accounts"),
    (CardPart::CopyId, "Copy User ID"),
];

fn card_shape(ui: &mut Ui, t: &Theme, card: &mut Card, corner: &mut f32) {
    subheading(ui, t, "Shape");
    let shapes = card_shapes();
    let names: Vec<(usize, &str)> = shapes.iter().enumerate().map(|(i, (name, _))| (i, *name)).collect();
    if let Some(i) = choice(ui, t, &names, shapes.iter().position(|(_, c)| c == card).unwrap_or(usize::MAX)) {
        *card = shapes[i].1.clone();
    }
    subheading(ui, t, "Size");
    // (Sliders start at nothing: each is what is more than its least.)
    let least = [Card::WIDTH, Card::BANNER, Card::PICTURE];
    let mut more = [card.width - least[0][0], card.banner - least[1][0], card.picture - least[2][0]];
    let [w, b, p] = &mut more;
    let most = |i: usize| least[i][1] - least[i][0];
    amounts(ui, t, &mut [
        ("Width", w, most(0), |v| pixels(v + Card::WIDTH[0])),
        ("Banner height", b, most(1), |v| pixels(v + Card::BANNER[0])),
        ("Picture size", p, most(2), |v| pixels(v + Card::PICTURE[0])),
        ("Corners", corner, model::ProfileLook::CORNER, pixels),
        ("Darkness", &mut card.dark, 100.0, percent),
    ]);
    (card.width, card.banner, card.picture) = (more[0] + least[0][0], more[1] + least[1][0], more[2] + least[2][0]);
    switch(ui, t, "Everything in the middle", "", &mut card.middle);
    switch(ui, t, "The menu as a row of icons", "Makes the long card short. Point at an icon for its name.", &mut card.icons);
    subheading(ui, t, "What it shows");
    note(ui, t, "Press one to hide it or bring it back.");
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        for (part, name) in CARD_PARTS {
            let on = card.shows(part);
            let button = if on { Button::primary(name) } else { Button::secondary(name) };
            if button.size(Size::Sm).show(ui, t).clicked() && !card.hidden.remove(&part) {
                card.hidden.insert(part);
            }
        }
    });
}

/// Where in its place a picture sits, and how near.
fn place_of(ui: &mut Ui, t: &Theme, at: &mut [f32; 3], there: bool, id: &str) {
    if !there {
        return;
    }
    ui.push_id(id, |ui| {
        let [x, y, near] = at;
        ui.add_space(4.0);
        // (Sliders start at nothing: nearness is what is more than all of it.)
        let mut more = *near - 100.0;
        amounts(ui, t, &mut [("Left to right", x, 100.0, percent), ("Top to bottom", y, 100.0, percent), ("Nearer", &mut more, Bio::NEAR - 100.0, percent)]);
        *near = more + 100.0;
    });
}

/// A picture's (or song's) link, with the gallery, a file of your own, and what
/// came of the link.
fn picture_field(ui: &mut Ui, t: &Theme, desk: &mut Desk, bio: &mut Bio, slot: Slot, label: &str, asks: &mut Vec<Ask>) {
    let song = slot == Slot::Song;
    let Some(value) = slot.of(bio) else { return };
    if value.starts_with(SCHEME) {
        ui.add_space(6.0);
        ui.label(RichText::new(tr(label)).size(12.5).color(t.header_secondary));
        ui.label(RichText::new(tr("A file of your own")).size(13.5).color(t.text_normal));
    } else {
        field(ui, t, label, value, if song { "https://…" } else { "Paste any link to a picture, a GIF or a page with one" }, 1000);
    }
    let url = value.trim().to_owned();
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        let open = desk.gallery.as_ref().is_some_and(|g| g.slot == slot);
        if !song {
            for (moving, name) in [(false, "Find pictures"), (true, "Find GIFs")] {
                let here = open && desk.gallery.as_ref().is_some_and(|g| g.moving == moving && !g.people);
                let b = if here { Button::primary(name) } else { Button::secondary(name) };
                if b.size(Size::Sm).show(ui, t).clicked() {
                    let typed = desk.gallery.take().map(|g| g.typed).unwrap_or_default();
                    desk.gallery = (!here).then(|| Gallery { slot, moving, people: false, typed, asked: None, edited: None, found: Vec::new(), waiting: 0, error: None });
                }
            }
            if slot == Slot::Avatar {
                let here = open && desk.gallery.as_ref().is_some_and(|g| g.people);
                let b = if here { Button::primary("From Discord") } else { Button::secondary("From Discord") };
                if b.size(Size::Sm).show(ui, t).clicked() {
                    desk.gallery = (!here).then(|| Gallery { slot, moving: false, people: true, typed: String::new(), asked: Some((false, String::new())), edited: None, found: desk.people.clone(), waiting: 0, error: None });
                }
            }
        }
        if Button::secondary("From my computer").size(Size::Sm).enabled(desk.file.is_none()).show(ui, t).clicked() {
            asks.push(Ask::File(slot));
        }
        if !url.is_empty() && Button::secondary("Remove").size(Size::Sm).show(ui, t).clicked() {
            value.clear();
        }
    });
    if !song {
        if let Some((text, bad)) = came_of(ui.ctx(), desk, &url) {
            ui.add_space(4.0);
            ui.label(RichText::new(text).size(12.5).color(if bad { t.danger } else { t.text_muted }));
        }
    }
    if let Some(found) = desk.gallery.as_mut().filter(|g| g.slot == slot).and_then(|g| gallery(ui, t, g, asks)) {
        *value = found;
    }
    ui.add_space(6.0);
}

/// What to say of a picture's link: (text, whether something is wrong).
fn came_of(ctx: &egui::Context, desk: &Desk, url: &str) -> Option<(String, bool)> {
    if url.is_empty() {
        return None;
    }
    if !url.starts_with("https://") && !url.starts_with(SCHEME) {
        return Some((tr("A link starts with https://").to_owned(), true));
    }
    let wrong = |e: &str| Some((trf("This link doesn't work: {error}. Save the picture and use “From my computer”.", &[("error", &tr(e))]), true));
    match desk.links.get(url) {
        Some(Some(e)) => return wrong(e),
        None if !direct(url) => return Some((tr("Looking for the picture behind this link…").to_owned(), false)),
        _ => {}
    }
    match ctx.try_load_bytes(url) {
        Ok(egui::load::BytesPoll::Pending { .. }) => Some((tr("Loading…").to_owned(), false)),
        Ok(_) if crate::video::failed(&crate::video::effect_key(url, 0.0)) => wrong("it isn't a picture"),
        Ok(_) => None,
        Err(egui::load::LoadError::Loading(_)) => wrong("it couldn't be loaded"),
        Err(_) => None,
    }
}

/// Popular banner searches, for the banner gallery.
const BANNER_WORDS: [&str; 10] = ["Anime", "Space", "Sunset", "City", "Nature", "Clouds", "Car", "Abstract", "Dark", "Waves"];

/// Avatars of people RustCord knows (shared servers), newest ids first, deduped.
fn people_avatars(store: &crate::store::Store) -> Vec<Found> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    let mut users: Vec<_> = store.users.values().filter(|u| !u.bot && u.avatar.is_some()).collect();
    users.sort_by_key(|u| std::cmp::Reverse(u.id.0));
    for u in users {
        let url = u.avatar_or_default(160);
        if seen.insert(url.clone()) {
            out.push(Found { thumb: u.avatar_or_default(80), full: url });
        }
        if out.len() >= 60 {
            break;
        }
    }
    out
}

/// A song search: type a name, pick the track; its cover, title, artist and a
/// 30-second clip fill the music fields.
fn music_search(ui: &mut Ui, t: &Theme, desk: &mut Desk, bio: &mut Bio, asks: &mut Vec<Ask>) {
    subheading(ui, t, "Find a song");
    note(ui, t, "Type its name and pick it. Not there? Paste its link here: YouTube, Spotify, SoundCloud, Apple Music or a sound file.");
    ui.add_space(4.0);
    if ui.add(TextEdit::singleline(&mut desk.tune).hint_text(hint("Song or artist, or a link")).char_limit(400).margin(vec2(10.0, 7.0)).desired_width(f32::INFINITY)).changed() {
        desk.tune_edited = Some(Instant::now());
    }
    if let Some(since) = desk.tune_edited {
        if since.elapsed() < Duration::from_millis(400) {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        } else {
            desk.tune_edited = None;
        }
    }
    let q = desk.tune.trim().to_owned();
    if !q.is_empty() && desk.tune_edited.is_none() && desk.tune_asked.as_deref() != Some(&q) {
        desk.tune_asked = Some(q.clone());
        (desk.songs, desk.tune_waiting) = (Vec::new(), true);
        asks.push(Ask::Songs(q));
    }
    if desk.songs.is_empty() {
        if desk.tune_waiting {
            note(ui, t, "Searching\u{2026}");
        } else if let Some(e) = &desk.tune_error {
            note(ui, t, &trf("This didn't work: {error}", &[("error", e)]));
        } else if desk.tune_asked.is_some() && !desk.tune.trim().is_empty() {
            note(ui, t, "Nothing found. Paste the song's link in the box above.");
        }
        return;
    }
    ui.add_space(6.0);
    let mut picked = None;
    egui::ScrollArea::vertical().id_salt("bio_songs").max_height(260.0).auto_shrink([false, true]).show(ui, |ui| {
        ui.set_width(ui.available_width() - 6.0);
        for song in &desk.songs {
            let (r, hit) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::click());
            if !ui.is_rect_visible(r) {
                continue;
            }
            ui.painter().rect_filled(r, 8.0, if hit.hovered() { t.bg_selected } else { t.bg_hover });
            let art = Rect::from_min_size(r.min + Vec2::splat(6.0), Vec2::splat(40.0));
            if !media(ui, art, Rounding::same(6.0), &song.art, Bio::MIDDLE, false) {
                plain(ui, art, 6.0, Color32::from_rgb(40, 40, 48));
                ui.painter().text(art.center(), Align2::CENTER_CENTER, "\u{266a}", FontId::proportional(16.0), white(180));
            }
            let x = art.right() + 10.0;
            // (A page's song can't be played here: only its site may.)
            let (glyph, says) = if plays_here(&song.preview) { (icon::PLAY, "Plays here") } else { (icon::LINK, "Opens in your browser") };
            let end = ui.painter().text(r.right_center() - vec2(12.0, 0.0), Align2::RIGHT_CENTER, tr(says), FontId::proportional(11.5), t.text_muted).left() - 16.0;
            ui.painter().text(pos2(end, r.center().y), Align2::LEFT_CENTER, glyph, icon_font(11.0), t.text_muted);
            let title = line(ui, &song.title, bold_font(13.5), t.header_primary, end - x - 10.0);
            let artist = line(ui, &song.artist, FontId::proportional(11.5), t.text_muted, end - x - 10.0);
            ui.painter().galley(pos2(x, r.center().y - title.size().y), title, t.header_primary);
            ui.painter().galley(pos2(x, r.center().y + 1.0), artist, t.text_muted);
            if hit.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                picked = Some(song.clone());
            }
        }
    });
    if let Some(song) = picked {
        bio.song = song.title;
        bio.artist = song.artist;
        bio.cover = song.art;
        bio.music = song.preview;
    }
    ui.add_space(4.0);
}

/// Words to begin a search with.
const WORDS: [&str; 10] = ["Anime", "Dark", "Aesthetic", "Sad", "Cars", "Space", "City", "Nature", "Gaming", "Black and white"];

/// The gallery: a search, and what it found. The picture picked.
fn gallery(ui: &mut Ui, t: &Theme, g: &mut Gallery, asks: &mut Vec<Ask>) -> Option<String> {
    let mut picked = None;
    ui.add_space(6.0);
    Frame::none().fill(t.bg_hover).rounding(12.0).inner_margin(Margin::same(12.0)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        if g.people {
            note(ui, t, "Faces of people on your Discord. Pick one for your avatar.");
        } else if ui.add(TextEdit::singleline(&mut g.typed).hint_text(hint("Search")).char_limit(60).margin(vec2(10.0, 7.0)).desired_width(f32::INFINITY)).changed() {
            g.edited = Some(Instant::now());
        }
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            let chips: &[&str] = if g.people { &[] } else if g.slot == Slot::Banner { &BANNER_WORDS } else { &WORDS };
            for w in chips {
                if Button::secondary(*w).size(Size::Sm).show(ui, t).clicked() {
                    g.typed = w.to_lowercase();
                    g.edited = None;
                }
            }
        });
        ui.add_space(8.0);
        if let Some(since) = g.edited {
            if since.elapsed() < Duration::from_millis(400) {
                ui.ctx().request_repaint_after(Duration::from_millis(100));
            } else {
                g.edited = None;
            }
        }
        // (Pictures need a word; GIFs without one are what is popular now.)
        let words = Some(g.typed.trim().to_lowercase()).filter(|w| !w.is_empty()).unwrap_or_else(|| if g.moving { String::new() } else { "aesthetic".into() });
        if !g.people && g.edited.is_none() && g.asked != Some((g.moving, words.clone())) {
            g.asked = Some((g.moving, words.clone()));
            (g.found, g.error) = (Vec::new(), None);
            if g.moving {
                g.waiting = 1;
                asks.push(Ask::Gifs(words));
            } else {
                let jobs = search(&words, g.slot.wide());
                g.waiting = jobs.len();
                asks.push(Ask::Pictures(jobs));
            }
        }
        if g.found.is_empty() {
            match &g.error {
                _ if g.waiting > 0 => note(ui, t, "Searching…"),
                Some(e) => drop(ui.label(RichText::new(tr(e)).size(12.5).color(t.danger))),
                None => note(ui, t, "Nothing found. Try another word."),
            }
            return;
        }
        let size = if g.slot.wide() || g.moving { vec2(154.0, 88.0) } else { vec2(96.0, 96.0) };
        egui::ScrollArea::vertical().id_salt(("bio_gallery", g.slot, g.moving)).max_height(300.0).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                for f in &g.found {
                    let (r, hit) = ui.allocate_exact_size(size, Sense::click());
                    if !ui.is_rect_visible(r) {
                        continue;
                    }
                    ui.painter().rect_filled(r, 8.0, white(14));
                    // (A GIF moves here as it will on the card.)
                    let shows = if g.moving { &f.full } else { &f.thumb };
                    if !media(ui, r, Rounding::same(8.0), shows, Bio::MIDDLE, false) && g.moving {
                        media(ui, r, Rounding::same(8.0), &f.thumb, Bio::MIDDLE, false);
                    }
                    if hit.hovered() {
                        ui.painter().rect_stroke(r, 8.0, Stroke::new(2.0_f32, t.accent));
                    }
                    if hit.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        picked = Some(f.full.clone());
                    }
                }
            });
        });
    });
    picked
}

/// The questions to the picture services: `wide` pictures, or ones for a face.
fn search(words: &str, wide: bool) -> Vec<Job> {
    let ask = |from: &str, url: Option<String>| url.map(|url| Job::Ask { tag: format!("{TAG}{from}|{words}"), url, body: Body::None });
    let wall = ask("wall", studio::wallhaven(words, wide, None, 1));
    let other = if wide { ask("open", studio::openverse(words, true)) } else { ask("anime", studio::safebooru(&words.replace(' ', "_"), 1)) };
    wall.into_iter().chain(other).collect()
}

fn badges_page(ui: &mut Ui, t: &Theme, bio: &mut Bio, no_own: bool) {
    note(ui, t, "Every badge Discord has or had, as many as you like. Only you see them here; they aren't on your Discord account.");
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        if Button::secondary("Wear All").size(Size::Sm).show(ui, t).clicked() {
            bio.badges = badges::ALL.iter().map(|b| b.id.to_owned()).collect();
        }
        if Button::secondary("Remove").size(Size::Sm).enabled(!bio.badges.is_empty()).show(ui, t).clicked() {
            bio.badges.clear();
        }
    });
    for (kind, title) in badges::Kind::ALL {
        subheading(ui, t, title);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for b in badges::ALL.iter().filter(|b| b.kind == kind) {
                let on = bio.badges.contains(b.id);
                let (r, hit) = ui.allocate_exact_size(vec2(46.0, 46.0), Sense::click());
                if !ui.is_rect_visible(r) {
                    continue;
                }
                ui.painter().rect(r, 10.0, if on || hit.hovered() { t.bg_selected } else { t.bg_hover }, Stroke::new(if on { 2.0_f32 } else { 0.0 }, t.accent));
                quiet(ui, r.shrink(10.0), badge(ui, b.icon, 26.0), Color32::WHITE);
                hit.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, on, tr(b.name)));
                if hit.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tr(b.name)).clicked() && !bio.badges.remove(b.id) {
                    bio.badges.insert(b.id.to_owned());
                }
            }
        });
    }
    ui.add_space(8.0);
    note(ui, t, if no_own { "Make badges of your own under “Profile and badges”: they show here too." } else { "The badges you made under “Profile and badges” show here too." });
}

enum Move {
    Up,
    Down,
    Del,
}

/// Up / down / delete for item `i` of `len`.
fn tools(ui: &mut Ui, t: &Theme, i: usize, len: usize) -> Option<Move> {
    let mut act = None;
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if icon_button(ui, t, icon::DELETE, Size::Sm, "Delete").clicked() {
            act = Some(Move::Del);
        }
        if i + 1 < len && icon_button(ui, t, icon::CHEVRON_DOWN, Size::Sm, "Move down").clicked() {
            act = Some(Move::Down);
        }
        if i > 0 && up_button(ui, t) {
            act = Some(Move::Up);
        }
    });
    act
}

/// "Move up". (Discord's icon font has no arrow for it: the one down, drawn over.)
pub(super) fn up_button(ui: &mut Ui, t: &Theme) -> bool {
    let r = icon_button(ui, t, "", Size::Sm, "Move up");
    let (c, line) = (r.rect.center(), Stroke::new(1.6_f32, t.text_normal));
    ui.painter().add(egui::Shape::line(vec![c + vec2(-4.5, 2.2), c + vec2(0.0, -2.3), c + vec2(4.5, 2.2)], line));
    r.clicked()
}

fn run<T>(list: &mut Vec<T>, i: usize, act: Move) {
    match act {
        Move::Up => list.swap(i, i - 1),
        Move::Down => list.swap(i, i + 1),
        Move::Del => drop(list.remove(i)),
    }
}

fn row<R>(ui: &mut Ui, t: &Theme, add: impl FnOnce(&mut Ui) -> R) -> R {
    let r = Frame::none().fill(t.bg_hover).rounding(10.0).inner_margin(Margin::same(10.0)).show(ui, add).inner;
    ui.add_space(6.0);
    r
}

fn short(ui: &mut Ui, value: &mut String, says: &str, cap: usize, w: f32) {
    ui.add(TextEdit::singleline(value).hint_text(hint(says)).char_limit(cap).margin(vec2(8.0, 6.0)).desired_width(w));
}

fn socials_page(ui: &mut Ui, t: &Theme, desk: &mut Desk, bio: &mut Bio) {
    let (len, mut act) = (bio.socials.len(), None);
    for (i, s) in bio.socials.iter_mut().enumerate() {
        row(ui, t, |ui| {
            ui.horizontal(|ui| {
                let of = service(&s.kind);
                let (r, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
                match of {
                    Some(of) => egui::Image::new(sign(ui, of, 24.0)).tint(t.header_primary).paint_at(ui, r),
                    None => drop(ui.painter().text(r.center(), Align2::CENTER_CENTER, icon::LINK, icon_font(18.0), t.header_primary)),
                }
                let named = of.is_some_and(|o| !o.url.is_empty());
                short(ui, &mut s.url, if named { "Your name there, or a link" } else { "https://…" }, 400, 260.0);
                short(ui, &mut s.label, "Shown on hover (optional)", 60, 170.0);
                act = tools(ui, t, i, len).map(|a| (i, a)).or(act.take());
            });
            if !s.url.trim().is_empty() && leads_to(s).is_none() {
                ui.label(RichText::new(tr("That isn't a name or a link.")).size(12.0).color(t.danger));
            }
        });
    }
    if let Some((i, a)) = act {
        run(&mut bio.socials, i, a);
    }
    if bio.socials.len() >= Bio::MOST {
        return;
    }
    subheading(ui, t, "Add a social");
    ui.add(TextEdit::singleline(&mut desk.find).hint_text(hint("Search")).desired_width(240.0).char_limit(40).margin(vec2(10.0, 7.0)));
    ui.add_space(6.0);
    let q = desk.find.trim().to_lowercase();
    let mut add = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for s in services().iter().filter(|s| s.name.to_lowercase().contains(&q)) {
            let (r, hit) = ui.allocate_exact_size(vec2(84.0, 62.0), Sense::click());
            ui.painter().rect_filled(r, 10.0, if hit.hovered() { t.bg_selected } else { t.bg_hover });
            egui::Image::new(sign(ui, s, 24.0)).tint(t.header_primary).paint_at(ui, Rect::from_center_size(r.center() - vec2(0.0, 9.0), vec2(22.0, 22.0)));
            ui.painter().text(pos2(r.center().x, r.bottom() - 12.0), Align2::CENTER_CENTER, &s.name, FontId::proportional(11.5), t.text_normal);
            if hit.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                add = Some(s.id.clone());
            }
        }
        if Button::secondary("Another link").size(Size::Sm).show(ui, t).clicked() {
            add = Some("custom".into());
        }
    });
    if let Some(kind) = add {
        bio.socials.push(Social { kind, ..Default::default() });
        desk.find.clear();
    }
}

fn games_page(ui: &mut Ui, t: &Theme, desk: &mut Desk, bio: &mut Bio, asks: &mut Vec<Ask>) {
    let (len, mut act) = (bio.games.len(), None);
    for i in 0..len {
        row(ui, t, |ui| {
            let g = &mut bio.games[i];
            ui.horizontal(|ui| {
                short(ui, &mut g.name, "Game", 60, 200.0);
                short(ui, &mut g.username, "Your name in it", 60, 200.0);
                act = tools(ui, t, i, len).map(|a| (i, a)).or(act.take());
            });
            ui.horizontal(|ui| {
                short(ui, &mut g.about, "Rank, level… (optional)", 120, 200.0);
                short(ui, &mut g.url, "Link (optional)", 400, 200.0);
            });
            picture_field(ui, t, desk, bio, Slot::Game(i), "Picture", asks);
        });
    }
    if let Some((i, a)) = act {
        run(&mut bio.games, i, a);
        desk.gallery = None;
    }
    if bio.games.len() >= Bio::MOST {
        return;
    }
    subheading(ui, t, "Add a game");
    ui.horizontal(|ui| {
        short(ui, &mut desk.find, "Search, or type any game", 60, 260.0);
        let typed = desk.find.trim().to_owned();
        if Button::primary("Add").size(Size::Sm).enabled(!typed.is_empty()).show(ui, t).clicked() {
            bio.games.push(Game { name: typed, ..Default::default() });
            desk.find.clear();
        }
    });
    ui.add_space(6.0);
    let q = desk.find.trim().to_lowercase();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for name in GAMES.into_iter().filter(|n| n.to_lowercase().contains(&q)) {
            if !bio.games.iter().any(|g| g.name == name) && Button::secondary(name).size(Size::Sm).show(ui, t).clicked() {
                bio.games.push(Game { name: name.to_owned(), ..Default::default() });
                desk.find.clear();
            }
        }
    });
}

fn links_page(ui: &mut Ui, t: &Theme, desk: &mut Desk, bio: &mut Bio, asks: &mut Vec<Ask>) {
    subheading(ui, t, "Link cards");
    let (len, mut act) = (bio.links.len(), None);
    for (i, l) in bio.links.iter_mut().enumerate() {
        row(ui, t, |ui| {
            ui.horizontal(|ui| {
                short(ui, &mut l.title, "Title", 60, 200.0);
                short(ui, &mut l.url, "https://…", 400, 220.0);
                act = tools(ui, t, i, len).map(|a| (i, a)).or(act.take());
            });
            ui.horizontal(|ui| {
                short(ui, &mut l.about, "A short line (optional)", 120, 200.0);
                short(ui, &mut l.icon, "An emoji or a picture link (optional)", 400, 220.0);
            });
        });
    }
    if let Some((i, a)) = act {
        run(&mut bio.links, i, a);
    }
    if bio.links.len() < Bio::MOST && Button::primary("Add a link").size(Size::Sm).show(ui, t).clicked() {
        bio.links.push(LinkCard::default());
    }
    subheading(ui, t, "Portfolio");
    let (len, mut act) = (bio.works.len(), None);
    for i in 0..len {
        row(ui, t, |ui| {
            let w = &mut bio.works[i];
            ui.horizontal(|ui| {
                short(ui, &mut w.title, "Project", 60, 200.0);
                short(ui, &mut w.url, "Link (optional)", 400, 220.0);
                act = tools(ui, t, i, len).map(|a| (i, a)).or(act.take());
            });
            short(ui, &mut w.about, "A short line (optional)", 120, 430.0);
            picture_field(ui, t, desk, bio, Slot::Work(i), "Picture", asks);
        });
    }
    if let Some((i, a)) = act {
        run(&mut bio.works, i, a);
        desk.gallery = None;
    }
    if bio.works.len() < Bio::MOST && Button::primary("Add a project").size(Size::Sm).show(ui, t).clicked() {
        bio.works.push(Work::default());
    }
}

fn order_page(ui: &mut Ui, t: &Theme, bio: &mut Bio) {
    note(ui, t, "Drag with the arrows to order them; hide one with its cross. Add a hidden one below.");
    ui.add_space(6.0);
    let (len, mut act) = (bio.sections.len(), None);
    for (i, s) in bio.sections.iter().enumerate() {
        row(ui, t, |ui| {
            ui.horizontal(|ui| {
                let name = Section::ALL.iter().find(|x| x.0 == *s).map_or("", |x| x.1);
                ui.label(RichText::new(tr(name)).size(14.0).color(t.text_normal));
                act = tools(ui, t, i, len).map(|a| (i, a)).or(act.take());
            });
        });
    }
    if let Some((i, a)) = act {
        run(&mut bio.sections, i, a);
    }
    ui.horizontal_wrapped(|ui| {
        for (s, name) in Section::ALL {
            if !bio.sections.contains(&s) && Button::secondary(name).size(Size::Sm).show(ui, t).clicked() {
                bio.sections.push(s);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_or_a_link_leads_to_the_service_and_nothing_else_does() {
        let at = |kind: &str, url: &str| leads_to(&Social { kind: kind.into(), url: url.into(), ..Default::default() });
        assert_eq!(at("tiktok", "@rez").as_deref(), Some("https://www.tiktok.com/@rez"));
        assert_eq!(at("github", "https://github.com/a/b").as_deref(), Some("https://github.com/a/b"));
        assert_eq!(at("custom", "https://x.org").as_deref(), Some("https://x.org"));
        for (kind, url) in [("custom", "rez"), ("github", ""), ("github", "javascript:alert(1)"), ("github", "a/../b"), ("bitcoin", "abc")] {
            assert_eq!(at(kind, url), None, "{kind} {url}");
        }
        assert!(services().len() >= 26 && services().iter().all(|s| s.path.starts_with(['M', 'm'])));
    }

    #[test]
    fn a_picture_fills_its_place_without_being_stretched() {
        // A tall picture in a square: all its width, a part of its height.
        assert_eq!(part(vec2(100.0, 100.0), vec2(100.0, 200.0), Bio::MIDDLE), Rect::from_min_size(pos2(0.0, 0.25), vec2(1.0, 0.5)));
        assert_eq!(part(vec2(100.0, 100.0), vec2(100.0, 200.0), [50.0, 0.0, 100.0]).top(), 0.0);
        assert_eq!(part(vec2(100.0, 100.0), vec2(100.0, 200.0), [50.0, 100.0, 100.0]).bottom(), 1.0);
        // Twice as near: half as much of it.
        assert_eq!(part(vec2(100.0, 100.0), vec2(100.0, 100.0), [0.0, 0.0, 200.0]), Rect::from_min_size(Pos2::ZERO, vec2(0.5, 0.5)));
    }

    #[test]
    fn the_shapes_to_start_from_are_within_limits() {
        for (name, card) in card_shapes() {
            let kept = model::Look { bio: Bio { card: card.clone(), ..Bio::default() }, ..model::Look::default() };
            assert_eq!(model::Look::from_json(&kept.to_json()).bio.card, card, "{name}");
        }
    }

    #[test]
    fn only_a_films_bars_are_cut_off() {
        let picture = |w: usize, h: usize, lit: &dyn Fn(usize, usize) -> bool| egui::ColorImage { size: [w, h], pixels: (0..w * h).map(|i| if lit(i % w, i / w) { Color32::from_gray(120) } else { Color32::from_gray(6) }).collect() };
        let bars = |lit: &dyn Fn(usize, usize) -> bool| black_bars(&picture(200, 100, lit));
        let film = bars(&|_, y| (13..87).contains(&y)).unwrap();
        assert!(film.x == 0.0 && (film.y - 0.14).abs() < 0.001, "{film:?}");
        let tall = bars(&|x, _| (60..140).contains(&x)).unwrap();
        assert!(tall.y == 0.0 && (tall.x - 0.305).abs() < 0.001, "{tall:?}");
        assert_eq!(bars(&|_, y| y >= 30), Some(Vec2::ZERO), "a night sky stays");
        assert_eq!(bars(&|_, _| true), Some(Vec2::ZERO));
        assert_eq!(bars(&|_, _| false), None, "a clip that starts black says nothing yet");
    }

    #[test]
    fn what_falls_stays_on_the_card() {
        let card = Rect::from_min_size(pos2(40.0, 30.0), vec2(300.0, 500.0));
        for effect in [BioEffect::Snow, BioEffect::Rain, BioEffect::Stars] {
            let shapes = weather(&egui::Context::default(), card, effect);
            assert!(shapes.len() > 10 && shapes.iter().all(|s| card.contains_rect(s.visual_bounding_rect())), "{effect:?}");
        }
        assert!(weather(&egui::Context::default(), card, BioEffect::None).is_empty());
    }

    #[test]
    fn a_page_link_becomes_the_picture_behind_it() {
        let page = "https://tenor.com/view/cat-gif-12";
        let mut bio = Bio { avatar: page.into(), banner: "https://x.org/a.png".into(), ..Default::default() };
        let mut desk = Desk::default();
        let ctx = egui::Context::default();
        assert!(desk.look_behind(&mut bio, &ctx).is_empty(), "it may still be being typed");
        desk.settled.get_mut(&Slot::Avatar).unwrap().1 -= Duration::from_secs(1);
        assert!(matches!(&desk.look_behind(&mut bio, &ctx)[..], [Job::Real(u)] if u == page), "only the page is asked for");
        assert!(desk.look_behind(&mut bio, &ctx).is_empty(), "once");
        assert!(desk.looked(page, Ok("https://media1.tenor.com/m/a/cat.gif".into()), &mut bio));
        assert!(bio.avatar == "https://media1.tenor.com/m/a/cat.gif" && bio.banner == "https://x.org/a.png");
        // What went wrong is said, and the link stays.
        bio.avatar = page.into();
        assert!(!desk.looked(page, Err("it doesn't allow this".into()), &mut bio));
        assert!(bio.avatar == page && came_of(&ctx, &desk, page).is_some_and(|c| c.1));
    }

    #[test]
    fn only_a_song_itself_is_played_here() {
        assert!(plays_here("https://x.org/a.mp3?b=1") && plays_here("look:bio-1.ogg"));
        for page in ["https://www.youtube.com/watch?v=a", "http://x.org/a.mp3", "a.mp3", ""] {
            assert!(!plays_here(page), "{page}");
        }
    }
}
