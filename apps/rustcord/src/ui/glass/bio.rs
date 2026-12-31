//! The Profile Builder: a profile page of your own in the style of one-link
//! profile sites, made and shown here in RustCord. It is kept on this device;
//! nobody else sees it.

use super::badges;
use super::eyes::Gist;
use super::control::{amounts, choice, percent, pixels, subheading, switch};
use super::model::{self, Bio, Bit, BitKind, Board, BoardItem, BioEffect, BioLayout, Card, CardPart, ClockFace, ClockLook, Game, LinkCard, Rgb, Section, Social, Work};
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

/// Tags of a channel's messages, asked for its pictures.
const PICS_TAG: &str = "bio-pics:";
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
    Bits,
    Live,
    Boards,
    Frame,
    Badges,
    Socials,
    Games,
    Links,
    Music,
    Order,
}

const PAGES: [(Page, &str); 14] = [
    (Page::Me, "Who you are"),
    (Page::Pictures, "Pictures"),
    (Page::Card, "Look of the card"),
    (Page::Discord, "My Discord card"),
    (Page::Bits, "Clock and boxes"),
    (Page::Live, "Activity everybody sees"),
    (Page::Boards, "Board everybody sees"),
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
pub(super) struct Found {
    pub thumb: String,
    pub full: String,
    /// How large it is, where that is known.
    pub size: [u32; 2],
}

/// The gallery under a picture's field.
struct Gallery {
    slot: Slot,
    moving: bool,
    /// Showing avatars of people on your Discord, not a web search.
    people: bool,
    /// Of this server only.
    guild: Option<Sku>,
    /// Pictures sent in this channel instead, and the last message looked at.
    channel: Option<Sku>,
    before: Option<Sku>,
    /// Which of the channels is shown first was seen to.
    chosen: bool,
    /// Those that go with the rest of the profile first.
    matching: bool,
    /// How often more was asked for, and the GIF searches on their way.
    page: u8,
    gifs: Vec<String>,
    /// How many of those found are in their order, and since when the rest wait for it.
    placed: usize,
    since: Instant,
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
    /// What people wear, as it was a moment ago, and the servers they are from.
    people_at: Option<Instant>,
    guilds: Vec<(Sku, String)>,
    /// Channels people send such pictures in.
    channels: Vec<(Sku, String)>,
    /// Pictures that were given to the model that sees what is in them.
    looked: std::collections::HashSet<String>,
    /// The colours of pictures looked at, and of your own on Discord.
    colours: HashMap<String, [Rgb; 4]>,
    mine: Option<[Rgb; 4]>,
    /// A widget's key, while it is needed: it is never kept.
    token: String,
    /// The song as it is and since when, and those a clip and words were asked for.
    song_now: Option<(String, Instant)>,
    clip_asked: Option<String>,
    /// The clip is to play once it is found; and those that didn't.
    play_next: bool,
    dead: std::collections::HashSet<String>,
    words_asked: Option<String>,
    sending: bool,
    live: Option<Live>,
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
        g.since = Instant::now();
        match result {
            Ok(v) => {
                let sizes: HashMap<&str, [u32; 2]> = v["data"].as_array().into_iter().flatten().filter_map(|p| Some((p["path"].as_str()?, [p["dimension_x"].as_u64()? as u32, p["dimension_y"].as_u64()? as u32]))).collect();
                let pics = match from {
                    "wall" => studio::from_wallhaven(&v),
                    "anime" => studio::from_safebooru(&v),
                    _ => studio::from_openverse(&v),
                };
                g.add(pics.into_iter().map(|p| Found { thumb: small(&p.thumb), size: sizes.get(p.full.as_str()).copied().unwrap_or_default(), full: p.full }));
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
        let Some(g) = self.gallery.as_mut().filter(|g| g.moving && query.as_ref().is_some_and(|q| g.gifs.contains(q))) else { return };
        g.waiting = g.waiting.saturating_sub(1);
        g.since = Instant::now();
        match result {
            Ok(list) => {
                // Those of the place's own shape, if there are enough of them.
                let all: Vec<&Gif> = list.iter().filter(|g| g.animated().starts_with("https://")).collect();
                let fits: Vec<&Gif> = all.iter().copied().filter(|gif| fits(gif.width, gif.height, g.slot.wide())).collect();
                let take = if fits.len() >= 6 { fits } else { all };
                g.add(take.into_iter().map(|g| Found { thumb: g.still().to_owned(), full: g.animated().to_owned(), size: [g.width as u32, g.height as u32] }));
            }
            Err(e) => g.error = Some(e.clone()),
        }
    }
}

impl super::control::ControlCentre {
    /// The page of the activity everybody sees, to write a stream's link.
    pub(in crate::ui) fn bio_live(&mut self) {
        self.bio.page = Page::Live;
        self.bio.live = Some(Live { kind: "streaming".into(), title: String::new(), line: String::new(), picture: String::new(), link: String::new(), hours: String::new() });
    }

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

/// The picture at `url` as it is now, its frame of now if it moves, and that one's address.
fn texture_of(ctx: &egui::Context, url: &str, size: Vec2) -> Option<(String, egui::load::SizedTexture)> {
    let kind = ending(url);
    let clip = kind == "mp4";
    let frame = matches!(kind.as_str(), "gif" | "mp4" | "webp").then(|| crate::video::frame_uri(&crate::video::effect_key(url, size.x * ctx.pixels_per_point()), crate::ui::animating())).flatten();
    let Some(uri) = frame.or_else(|| (!clip).then(|| url.to_owned())) else { return None };
    let Ok(egui::load::TexturePoll::Ready { texture }) = egui::Image::new(uri.clone()).load_for_size(ctx, size) else { return None };
    Some((uri, texture))
}

/// What [`media`] draws: nothing while there is nothing to show. `bars`: a
/// film's black bars that are part of the picture are left out.
fn media_shapes(ctx: &egui::Context, rect: Rect, rounding: Rounding, url: &str, at: [f32; 3], fade: bool, bars: bool) -> Vec<Shape> {
    let url = url.trim();
    if !url.starts_with("https://") && !url.starts_with(SCHEME) {
        return Vec::new();
    }
    let Some((uri, texture)) = texture_of(ctx, url, rect.size()) else { return Vec::new() };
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
    /// The site's own player, over the profile: the whole song.
    Player(String),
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
    clock: Option<ClockLook>,
    bit: Option<Bit>,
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
    places: Vec<Place>,
    song: crate::audio::TrackState,
    /// How loud its low, middle and high notes are.
    levels: [f32; 3],
    frost: bool,
}

/// A small box as it is now: what it says is looked up where it isn't typed.
fn bit_tile(bit: &Bit, store: &crate::store::Store) -> Tile {
    let typed = |or: &str| if bit.title.trim().is_empty() { tr(or).to_owned() } else { bit.title.trim().to_owned() };
    let (title, sub) = match bit.kind {
        BitKind::Rank => (if bit.text.trim().is_empty() { tr("No rank yet").to_owned() } else { bit.text.trim().to_owned() }, bit.title.trim().to_owned()),
        BitKind::Note => (typed("A note"), bit.text.trim().to_owned()),
        BitKind::Countdown => (typed("A day to wait for"), days_until(&bit.text, chrono::Local::now().date_naive())),
        BitKind::Playing => match store.me_id().and_then(|me| store.activities_of(me).iter().find(|a| a.kind != 4)) {
            Some(a) => (a.name.clone(), a.details.clone().unwrap_or_default()),
            None => (tr("Nothing right now").to_owned(), tr("Playing").to_owned()),
        },
        BitKind::Friends => {
            let friends = store.relationships.values().filter(|r| r.kind == 1);
            let (all, on) = friends.fold((0, 0), |(all, on), f| (all + 1, on + usize::from(store.status_of(f.id) != "offline")));
            (trf("{n} online", &[("n", &on)]), trf("of {n} friends", &[("n", &all)]))
        }
        BitKind::Servers => (trf("{n} servers", &[("n", &store.guild_order.len())]), tr("On Discord").to_owned()),
        BitKind::Since => {
            // (An account's number says when it was made.)
            let days = store.me_id().map_or(0, |me| (chrono::Utc::now().timestamp_millis() - (me.0 >> 22) as i64 - 1_420_070_400_000) / 86_400_000);
            (trf("{n} days", &[("n", &days)]), tr("On Discord").to_owned())
        }
    };
    Tile { image: bit.picture.clone(), title, sub, more: String::new(), url: String::new(), status: None, clock: None, bit: Some(bit.clone()) }
}

/// How far off `day` (2027-01-31) is.
fn days_until(day: &str, today: chrono::NaiveDate) -> String {
    let Ok(day) = chrono::NaiveDate::parse_from_str(day.trim(), "%Y-%m-%d") else { return tr("Write the day like 2027-01-31").to_owned() };
    match (day - today).num_days() {
        0 => tr("Today!").to_owned(),
        n if n > 0 => trf("in {n} days", &[("n", &n)]),
        n => trf("{n} days ago", &[("n", &-n)]),
    }
}

/// Games with ranks, and those ranks from the lowest up, each in a colour near its own.
const RANKS: [(&str, &[(&str, Rgb)]); 7] = [
    ("VALORANT", &[("Iron", [110, 110, 112]), ("Bronze", [165, 113, 62]), ("Silver", [190, 198, 204]), ("Gold", [226, 178, 60]), ("Platinum", [60, 166, 184]), ("Diamond", [188, 122, 230]), ("Ascendant", [52, 178, 112]), ("Immortal", [196, 52, 86]), ("Radiant", [255, 226, 140])]),
    ("League of Legends", &[("Iron", [98, 90, 88]), ("Bronze", [150, 98, 70]), ("Silver", [150, 166, 176]), ("Gold", [214, 166, 72]), ("Platinum", [64, 160, 160]), ("Emerald", [40, 170, 96]), ("Diamond", [104, 130, 226]), ("Master", [170, 82, 206]), ("Grandmaster", [214, 66, 66]), ("Challenger", [120, 206, 240])]),
    ("Overwatch 2", &[("Bronze", [160, 104, 66]), ("Silver", [178, 184, 190]), ("Gold", [230, 180, 66]), ("Platinum", [120, 190, 200]), ("Diamond", [110, 150, 230]), ("Master", [236, 160, 70]), ("Grandmaster", [240, 214, 130]), ("Champion", [196, 110, 240])]),
    ("Rocket League", &[("Bronze", [170, 106, 60]), ("Silver", [172, 178, 184]), ("Gold", [228, 182, 62]), ("Platinum", [92, 190, 220]), ("Diamond", [60, 116, 230]), ("Champion", [160, 90, 226]), ("Grand Champion", [220, 60, 70]), ("Supersonic Legend", [240, 160, 246])]),
    ("Fortnite", &[("Bronze", [166, 106, 66]), ("Silver", [176, 184, 190]), ("Gold", [230, 186, 70]), ("Platinum", [130, 200, 220]), ("Diamond", [70, 130, 236]), ("Elite", [90, 96, 106]), ("Champion", [230, 110, 60]), ("Unreal", [176, 80, 240])]),
    ("Apex Legends", &[("Rookie", [130, 130, 134]), ("Bronze", [164, 106, 64]), ("Silver", [176, 182, 188]), ("Gold", [226, 180, 70]), ("Platinum", [90, 190, 200]), ("Diamond", [80, 130, 230]), ("Master", [160, 80, 220]), ("Predator", [216, 50, 50])]),
    ("CS2", &[("0 - 4,999", [176, 186, 200]), ("5,000 - 9,999", [120, 176, 236]), ("10,000 - 14,999", [72, 104, 230]), ("15,000 - 19,999", [140, 80, 236]), ("20,000 - 24,999", [210, 70, 230]), ("25,000 - 29,999", [232, 74, 74]), ("30,000+", [240, 200, 70])]),
];

/// How high a rank is among its game's, from 0, and its colour.
fn rank_of(bit: &Bit) -> (usize, Rgb) {
    let of = |ranks: &[(&str, Rgb)]| ranks.iter().enumerate().rev().find(|(_, r)| bit.text.trim().starts_with(r.0)).map(|(i, r)| (i, r.1));
    let game = RANKS.iter().find(|g| g.0 == bit.title.trim()).and_then(|g| of(g.1));
    game.or_else(|| RANKS.iter().find_map(|g| of(g.1))).unwrap_or((0, [140, 150, 170]))
}

/// How many steps a rank of `game` has, the last ones none.
fn steps(game: usize, rank: usize) -> u8 {
    let (count, with) = [(3, 8), (4, 7), (5, 7), (3, 7), (3, 5), (4, 6), (0, 0)][game];
    if rank < with { count } else { 0 }
}

/// The step typed after a rank's name: "Immortal 2".
fn step_of(bit: &Bit) -> Option<u8> {
    bit.text.trim().rsplit(' ').next()?.parse().ok().filter(|s| (1..=5).contains(s))
}

/// The game's own picture of a rank, where one is given to everybody, and
/// which part of it to show.
fn rank_art(bit: &Bit) -> Option<(String, [f32; 3])> {
    let game = RANKS.iter().position(|g| g.0 == bit.title.trim())?;
    let (rank, name) = RANKS[game].1.iter().enumerate().rev().map(|(i, r)| (i, r.0)).find(|(_, n)| bit.text.trim().starts_with(n))?;
    let step = usize::from(step_of(bit).unwrap_or(1).min(steps(game, rank).max(1)));
    let small = name.to_lowercase();
    Some(match game {
        // (valorant-api.com: three steps each, from 3 on.)
        0 => (format!("https://media.valorant-api.com/competitivetiers/03621f52-342b-cf4e-4f86-9350a49c6d04/{}/largeicon.png", rank * 3 + 2 + step), Bio::MIDDLE),
        // (Drawn small in the middle of a wide picture.)
        1 => (format!("https://raw.communitydragon.org/latest/plugins/rcp-fe-lol-static-assets/global/default/images/ranked-emblem/emblem-{small}.png"), [50.0, 48.0, 165.0]),
        3 => (format!("https://trackercdn.com/cdn/tracker.gg/rocket-league/ranks/s4-{}.png", rank * 3 + step), Bio::MIDDLE),
        5 => (format!("https://api.mozambiquehe.re/assets/ranks/{}.png", match small.as_str() { "predator" => "apexpredator1".to_owned(), "master" => small, _ => format!("{small}{step}") }), Bio::MIDDLE),
        _ => return None,
    })
}

/// A rank's sign, of RustCord's own: a cut stone, with a wing for each step up.
fn rank_sign(ui: &Ui, r: Rect, height: usize, color: Color32) {
    let (p, c, half) = (ui.painter(), r.center(), r.width() / 2.0);
    let corner = |i: usize, radius: f32| c + Vec2::angled(i as f32 * std::f32::consts::FRAC_PI_3 - std::f32::consts::FRAC_PI_2) * radius;
    for i in (1..=4).rev() {
        p.circle_filled(c, half * (0.62 + i as f32 * 0.11), color.gamma_multiply(0.05));
    }
    for side in [-1.0, 1.0] {
        for i in 0..(height / 2 + 1).min(4) {
            let y = i as f32 * half * 0.24 - half * 0.1;
            let long = half * (0.36 - i as f32 * 0.05);
            let from = c + vec2(side * half * 0.62, y);
            p.line_segment([from, from + vec2(side * long, -long * 0.55)], Stroke::new(half * 0.12, color.gamma_multiply(0.85)));
        }
    }
    for i in 0..6 {
        // (Lit from above on the left.)
        let light = [0.35, 0.12, 0.0, 0.0, 0.1, 0.45][i];
        let face = color.lerp_to_gamma(Color32::WHITE, light).lerp_to_gamma(Color32::BLACK, if (1..4).contains(&i) { 0.25 } else { 0.0 });
        p.add(Shape::convex_polygon(vec![c, corner(i, half * 0.66), corner(i + 1, half * 0.66)], face, Stroke::new(0.8_f32, face)));
    }
    p.add(Shape::convex_polygon((0..6).map(|i| corner(i, half * 0.3)).collect(), color.lerp_to_gamma(Color32::WHITE, 0.5), Stroke::NONE));
}

/// A small box that isn't a clock.
fn bit_ui(ui: &Ui, r: Rect, t: &Tile, bit: &Bit, bio: &Bio, k: f32) {
    let p = ui.painter();
    let pic = Rect::from_center_size(pos2(r.left() + r.height() / 2.0, r.center().y), Vec2::splat(r.height() - 14.0 * k));
    let accent = rgb(bio.accent);
    let x = pic.right() + 9.0 * k;
    let room = r.right() - x - 6.0 * k;
    let title = line(ui, &t.title, bold_font(13.5 * k), Color32::WHITE, room);
    let sub = line(ui, &t.sub, FontId::proportional(11.0 * k), white(200), room);
    let has_bar = bit.kind == BitKind::Rank && bit.points > 0.0;
    let h = title.size().y + if t.sub.is_empty() { 0.0 } else { sub.size().y } + if has_bar { 6.0 * k } else { 0.0 };
    let top = r.center().y - h / 2.0;
    if bit.kind == BitKind::Rank {
        let (height, color) = rank_of(bit);
        // (Its own where the game's can't be had.)
        let own = !t.image.trim().is_empty() && media(ui, pic, Rounding::same(8.0 * k), &t.image, Bio::MIDDLE, false);
        if !own && !rank_art(bit).is_some_and(|(url, at)| media(ui, pic, Rounding::ZERO, &url, at, false)) {
            rank_sign(ui, pic, height, rgb(color));
        }
        if has_bar {
            let bar = Rect::from_min_size(pos2(x, top + h - 2.5 * k), vec2(room - 4.0 * k, 3.0 * k));
            p.rect_filled(bar, 1.5 * k, white(50));
            p.rect_filled(bar.with_max_x(bar.left() + bar.width() * bit.points / 100.0), 1.5 * k, rgb(color));
        }
    } else {
        let glyph = match bit.kind {
            BitKind::Countdown => icon::CALENDAR,
            BitKind::Playing => icon::GAME_CONTROLLER,
            BitKind::Friends => icon::FRIENDS,
            BitKind::Servers => icon::PEOPLE,
            BitKind::Since => icon::STAR,
            _ => icon::EDIT,
        };
        let emoji = Some(t.image.trim()).filter(|i| !i.is_empty() && i.chars().count() <= 8).and_then(|e| crate::ui::emoji_image(None, Some(e), false));
        if !media(ui, pic, Rounding::same(8.0 * k), &t.image, Bio::MIDDLE, false) && !emoji.is_some_and(|uri| quiet(ui, pic.shrink(5.0 * k), uri, Color32::WHITE)) {
            plain(ui, pic, 9.0 * k, accent.gamma_multiply(0.16));
            p.text(pic.center(), Align2::CENTER_CENTER, glyph, icon_font(18.0 * k), accent.lerp_to_gamma(Color32::WHITE, 0.4));
        }
    }
    p.galley(pos2(x, top + title.size().y), sub, Color32::WHITE);
    p.galley(pos2(x, top), title, Color32::WHITE);
}

fn clock_tile(look: &ClockLook) -> Tile {
    Tile { image: String::new(), title: String::new(), sub: String::new(), more: String::new(), url: String::new(), status: None, clock: Some(look.clone()), bit: None }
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
        tiles.push(Tile { image: u.avatar_or_default(80), title: crate::streamer::name(u).into_owned(), sub, more: image.unwrap_or_default(), url: String::new(), status: Some(store.status_of(u.id).to_owned()), clock: None, bit: None });
    }
    if bio.clock {
        tiles.extend(bio.clocks.iter().map(clock_tile));
    }
    tiles.extend(bio.bits.iter().map(|b| bit_tile(b, store)));
    let tile = |image: &str, title: &str, sub: String, url: &str| Tile { image: image.to_owned(), title: title.trim().to_owned(), sub, more: String::new(), url: url.trim().to_owned(), status: None, clock: None, bit: None };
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
        places: Vec::new(),
        song: audio.state(playable(bio)),
        levels: audio.levels(playable(bio)),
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
const SONG: f32 = 104.0;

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
    if bio.layout == BioLayout::Open {
        return laid_open(ui, area, s, k, draw);
    }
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
    let places_h = s.places.len() as f32 * (TILE + 8.0) * k;
    let foot_h = if place.is_some() || status.is_some() { 22.0 * k } else { 0.0 };
    let card_h = head_top + head_h + 12.0 * k + places_h + tiles_h + signs_h + foot_h + pad * 0.6;
    let has_song = !bio.song.trim().is_empty() || !bio.music.trim().is_empty();
    let words = if has_song { under_h(ui.ctx(), s, w, k) } else { 0.0 };
    let all = over + card_h + if has_song { (10.0 + SONG) * k + words } else { 0.0 };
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

    let mut y = card.top() + head_top + head_h + 12.0 * k;
    for of in &s.places {
        place_ui(ui, Rect::from_min_size(pos2(card.left() + pad, y), vec2(inner, TILE * k)), of, k);
        y += (TILE + 8.0) * k;
    }
    // The small boxes, two in a row (one alone takes all of it).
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
        under_ui(ui, Rect::from_min_size(r.left_bottom(), vec2(w, words)), s, k);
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
                // (Without a card each is in its own colour.)
                let accent = if bio.layout == BioLayout::Open { brand(&of.id) } else { accent };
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

/// A service's own colour, white where that is black or white.
fn brand(id: &str) -> Color32 {
    let [r, g, b] = match id {
        "youtube" => [255, 40, 50],
        "instagram" => [232, 62, 134],
        "spotify" => [30, 215, 96],
        "twitch" => [150, 84, 255],
        "discord" => [98, 112, 246],
        "snapchat" => [255, 246, 20],
        "reddit" => [255, 86, 20],
        "steam" => [102, 178, 230],
        "facebook" => [30, 130, 246],
        "telegram" => [42, 170, 232],
        "whatsapp" => [40, 210, 104],
        "soundcloud" => [255, 104, 20],
        "kick" => [84, 252, 24],
        "pinterest" => [230, 30, 50],
        "roblox" => [226, 228, 234],
        _ => [255, 255, 255],
    };
    Color32::from_rgb(r, g, b)
}

/// Your own widgets as your Board shows them.
pub(in crate::ui) fn boards_ui(ui: &mut Ui, bio: &Bio) {
    for b in bio.boards.iter().filter(|b| [&b.head, &b.title, &b.text, &b.picture].iter().any(|t| !t.trim().is_empty())) {
        let w = ui.available_width();
        let (pad, inner) = (16.0, w - 32.0);
        let face = if b.picture.trim().is_empty() { 0.0 } else { (inner * 0.36).min(150.0) };
        let mut job = egui::text::LayoutJob::simple(b.text.trim().to_owned(), FontId::proportional(13.0), white(215), inner - face - 14.0);
        job.wrap.max_rows = 5;
        let text = ui.painter().layout_job(job);
        let head = if b.head.trim().is_empty() { 0.0 } else { 30.0 };
        let words = 26.0 + if b.sub.trim().is_empty() { 0.0 } else { 19.0 } + if b.text.trim().is_empty() { 0.0 } else { text.size().y + 4.0 };
        let top = words.max(face);
        let items: Vec<_> = b.items.iter().filter(|i| !i.title.trim().is_empty() || !i.text.trim().is_empty()).collect();
        let columns = if items.len() == 3 { 3 } else { 2 };
        let foot = if items.is_empty() { 0.0 } else { items.len().div_ceil(columns) as f32 * 50.0 + 14.0 };
        let (r, _) = ui.allocate_exact_size(vec2(w, 12.0 + head + top + foot + 16.0), Sense::hover());
        let p = ui.painter();
        p.rect(r, 16.0, Color32::from_rgba_unmultiplied(16, 16, 19, 200), Stroke::new(1.0_f32, white(20)));
        if head > 0.0 {
            p.galley(r.min + vec2(pad, 11.0), line(ui, b.head.trim(), medium(14.0), Color32::WHITE, inner), Color32::WHITE);
        }
        let mut y = r.top() + 12.0 + head;
        if face > 0.0 {
            let at = Rect::from_min_size(pos2(r.right() - pad - face, y), Vec2::splat(face));
            media(ui, at, Rounding::same(12.0), &b.picture, Bio::MIDDLE, false);
        }
        let bottom = y + top;
        for (says, font, color, high) in [(&b.title, bold_font(17.0), Color32::WHITE, 26.0), (&b.sub, medium(13.0), white(190), 19.0)] {
            if !says.trim().is_empty() {
                p.galley(pos2(r.left() + pad, y), line(ui, says.trim(), font, color, inner - face - 14.0), color);
                y += high;
            }
        }
        p.galley(pos2(r.left() + pad, y + 2.0), text, Color32::WHITE);
        if foot > 0.0 {
            p.hline(r.x_range().shrink(pad), bottom + 9.0, Stroke::new(1.0_f32, white(22)));
        }
        let wide = inner / columns as f32;
        for (i, item) in items.into_iter().enumerate() {
            let at = pos2(r.left() + pad + (i % columns) as f32 * wide, bottom + 18.0 + (i / columns) as f32 * 50.0);
            let icon = Rect::from_min_size(at, Vec2::splat(38.0));
            let there = media(ui, icon, Rounding::same(9.0), &item.icon, Bio::MIDDLE, false);
            let x = if there { icon.right() + 9.0 } else { at.x };
            let room = at.x + wide - x - 8.0;
            p.galley(pos2(x, at.y + 1.0), line(ui, item.title.trim(), bold_font(13.0), Color32::WHITE, room), Color32::WHITE);
            p.galley(pos2(x, at.y + 19.0), line(ui, item.text.trim(), FontId::proportional(12.0), white(190), room), white(190));
        }
        ui.add_space(12.0);
    }
}

/// What Discord is sent for a widget: its fields by the names the widget's
/// editor is told.
fn board_data(b: &Board) -> Value {
    let mut fields = Vec::new();
    let mut text = |name: String, says: &str| {
        // (As long as a text of a widget may be.)
        let says: String = says.trim().chars().take(256).collect();
        fields.push(serde_json::json!({ "type": 1, "name": name, "value": if says.is_empty() { " ".to_owned() } else { says } }));
    };
    text("title".into(), &b.title);
    text("subtitle".into(), &b.sub);
    text("text".into(), &b.text);
    for (i, item) in b.items.iter().enumerate() {
        text(format!("item{}", i + 1), &item.title);
        text(format!("item{}_text", i + 1), &item.text);
    }
    let pictures = std::iter::once(("image".to_owned(), &b.picture)).chain(b.items.iter().enumerate().map(|(i, item)| (format!("item{}_icon", i + 1), &item.icon)));
    // (Discord fetches them itself: only what is on the web.)
    fields.extend(pictures.filter(|p| p.1.trim().starts_with("https://")).map(|(name, url)| serde_json::json!({ "type": 3, "name": name, "value": { "url": url.trim() } })));
    serde_json::json!({ "username": b.title.trim(), "data": { "dynamic": fields } })
}

/// The clock, the song and the services, on one of your Discord cards.
pub(in crate::ui) fn on_card(ui: &mut Ui, bio: &Bio, store: &crate::store::Store, audio: &crate::audio::AudioPlayer) {
    // (Nobody asked for a clock who never opened the builder.)
    if *bio == Bio::default() {
        return;
    }
    let (w, k) = (ui.available_width(), 0.88);
    let song = audio.state(playable(bio));
    let s = Shown { bio, me: None, name: String::new(), badges: Vec::new(), custom: Vec::new(), tiles: Vec::new(), places: places_of(ui.ctx(), bio, store), song, levels: audio.levels(playable(bio)), frost: false };
    let mut act = None;
    let place = |ui: &mut Ui, h: f32| {
        ui.add_space(10.0);
        ui.allocate_exact_size(vec2(w, h), Sense::hover()).0
    };
    // What is on it comes in one after another when the card opens.
    let (ctx, seen) = (ui.ctx().clone(), ui.id().with("bio_card_in"));
    let pass = ctx.cumulative_pass_nr();
    if ctx.data_mut(|d| std::mem::replace(d.get_temp_mut_or_default::<u64>(seen.with("pass")), pass)) + 1 < pass {
        crate::ui::motion::start(&ctx, seen);
    }
    let come = crate::ui::motion::progress(&ctx, seen, crate::ui::motion::Spring::new(90.0, 19.0));
    let step_in = |ui: &mut Ui, i: usize, r: Rect| {
        let e = (come * 2.2 - 0.2 * i.min(6) as f32).clamp(0.0, 1.0);
        let mut one = ui.new_child(egui::UiBuilder::new().max_rect(r).id_salt(("bio_card_part", i)));
        one.set_opacity(e);
        (one, r.translate(vec2(0.0, (1.0 - e) * 22.0)))
    };
    let clocks = bio.clocks.iter().filter(|_| bio.clock && bio.card.shows(CardPart::Clock)).map(clock_tile);
    let bits = bio.bits.iter().filter(|_| bio.card.shows(CardPart::Bits)).map(|b| bit_tile(b, store));
    for (i, pair) in clocks.chain(bits).collect::<Vec<_>>().chunks(2).enumerate() {
        let r = place(ui, TILE * k);
        let wide = (w - 8.0 * (pair.len() - 1) as f32) / pair.len() as f32;
        for (j, tile) in pair.iter().enumerate() {
            let r = Rect::from_min_size(r.min + vec2(j as f32 * (wide + 8.0), 0.0), vec2(wide, r.height()));
            let (mut one, r) = step_in(ui, i * 2 + j, r);
            tile_ui(&mut one, r, tile, bio, k, 90 + i * 2 + j);
        }
    }
    for (i, of) in s.places.iter().enumerate() {
        let r = place(ui, TILE * k);
        let (one, r) = step_in(ui, 20 + i, r);
        place_ui(&one, r, of, k);
    }
    if (!bio.song.trim().is_empty() || !bio.music.trim().is_empty()) && bio.card.shows(CardPart::Song) {
        let r = place(ui, SONG * k);
        act = song_ui(ui, r, &s, k);
        let words = under_h(ui.ctx(), &s, w, k);
        if words > 0.0 {
            let under = ui.allocate_exact_size(vec2(w, words), Sense::hover()).0;
            under_ui(ui, under, &s, k);
        }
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
    if let Some(look) = &t.clock {
        clock_ui(ui, r, look, bio, k);
        return false;
    }
    if let Some(bit) = &t.bit {
        bit_ui(ui, r, t, bit, bio, k);
        return false;
    }
    let circle = t.status.is_some();
    let rounding = Rounding::same(if circle { pic.width() / 2.0 } else { 8.0 * k });
    if !media(ui, pic, rounding, &t.image, Bio::MIDDLE, false) {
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

/// Cities a clock can be of: minutes from Greenwich in winter, and whose summer time they keep.
#[derive(Clone, Copy, PartialEq)]
enum Summer {
    None,
    Europe,
    America,
}
const PLACES: [(&str, i64, Summer); 12] = [
    ("Riyadh", 180, Summer::None),
    ("Dubai", 240, Summer::None),
    ("Kuwait City", 180, Summer::None),
    ("Baghdad", 180, Summer::None),
    ("Istanbul", 180, Summer::None),
    ("London", 0, Summer::Europe),
    ("Paris", 60, Summer::Europe),
    ("New York", -300, Summer::America),
    ("Los Angeles", -480, Summer::America),
    ("Mumbai", 330, Summer::None),
    ("Seoul", 540, Summer::None),
    ("Tokyo", 540, Summer::None),
];

/// The time in `place` (a name of [`PLACES`]) when it is `utc`; None for one it doesn't know.
fn time_in(place: &str, utc: chrono::NaiveDateTime) -> Option<chrono::NaiveDateTime> {
    use chrono::{Datelike, NaiveDate, TimeDelta, Weekday::Sun};
    let (_, minutes, summer) = PLACES.into_iter().find(|p| p.0 == place)?;
    let sunday = |month, n| NaiveDate::from_weekday_of_month_opt(utc.year(), month, Sun, n);
    let last = |month| sunday(month, 5).or_else(|| sunday(month, 4));
    // (Europe changes at 01:00 in Greenwich, America at 02:00 where it is.)
    let there = |day: Option<NaiveDate>, minute: i64| Some(day?.and_hms_opt(0, 0, 0)? + TimeDelta::minutes(minute));
    let (from, to) = match summer {
        Summer::None => (None, None),
        Summer::Europe => (there(last(3), 60), there(last(10), 60)),
        Summer::America => (there(sunday(3, 2), 120 - minutes), there(sunday(11, 1), 60 - minutes)),
    };
    let ahead = if from.is_some_and(|f| utc >= f) && to.is_some_and(|t| utc < t) { 60 } else { 0 };
    Some(utc + TimeDelta::minutes(minutes + ahead))
}

/// A clock in its small box.
fn clock_ui(ui: &Ui, r: Rect, look: &ClockLook, bio: &Bio, k: f32) {
    let now = time_in(&look.place, chrono::Utc::now().naive_utc()).unwrap_or_else(|| chrono::Local::now().naive_local());
    let (p, accent) = (ui.painter(), rgb(bio.accent));
    let name = if look.place.is_empty() { tr("Time") } else { tr(&look.place) };
    let half = if bio.clock_24 { String::new() } else { now.format("%p").to_string() };
    let digits = now.format(if bio.clock_24 { "%H:%M" } else { "%-I:%M" }).to_string();
    let date = if bio.clock_date { now.format("%-d/%-m").to_string() } else { String::new() };
    let both = |a: &str, b: &str| if a.is_empty() || b.is_empty() { format!("{a}{b}") } else { format!("{a}  \u{b7}  {b}") };
    if matches!(look.face, ClockFace::Hands | ClockFace::Ring) {
        let pic = Rect::from_center_size(pos2(r.left() + r.height() / 2.0, r.center().y), Vec2::splat(r.height() - 14.0 * k));
        if look.face == ClockFace::Hands { clock_face(ui, pic, now) } else { clock_ring(ui, pic, now, &digits, accent) }
        let x = pic.right() + 9.0 * k;
        let title = line(ui, &format!("{digits} {half}"), bold_font(15.0 * k), Color32::WHITE, r.right() - x - 4.0);
        let sub = line(ui, &both(name, &date), FontId::proportional(11.0 * k), white(195), r.right() - x - 4.0);
        let top = r.center().y - (title.size().y + sub.size().y) / 2.0;
        p.galley(pos2(x, top + title.size().y), sub, Color32::WHITE);
        p.galley(pos2(x, top), title, Color32::WHITE);
    } else {
        let sub = line(ui, &both(name, &date), FontId::proportional(10.5 * k), white(195), r.width() - 12.0);
        p.galley(pos2(r.center().x - sub.size().x / 2.0, r.bottom() - 7.0 * k - sub.size().y), sub, Color32::WHITE);
        let y = r.top() + 22.0 * k;
        if look.face == ClockFace::Digits {
            let time = p.layout_no_wrap(digits, bold_font(25.0 * k), Color32::WHITE);
            let half = p.layout_no_wrap(half, medium(11.0 * k), accent);
            let at = pos2(r.center().x - (time.size().x + half.size().x + 4.0 * k) / 2.0, y - time.size().y / 2.0);
            for i in 0..8 {
                p.galley_with_override_text_color(at + Vec2::angled(i as f32 * 0.785) * 2.2 * k, time.clone(), accent.gamma_multiply(0.09));
            }
            p.galley(pos2(at.x + time.size().x + 4.0 * k, y + time.size().y * 0.3 - half.size().y), half, accent);
            p.galley(at, time, Color32::WHITE);
        } else {
            flip_clock(ui, pos2(r.center().x, y), now.format(if bio.clock_24 { "%H%M" } else { "%I%M" }).to_string(), k);
        }
    }
    ui.ctx().request_repaint_after(Duration::from_secs(1));
}

/// Four cards with a digit each: a new one rolls in from below.
fn flip_clock(ui: &Ui, c: Pos2, digits: String, k: f32) {
    let one = vec2(21.0, 30.0) * k;
    let left = c.x - (one.x * 4.0 + 3.0 * k * 2.0 + 11.0 * k) / 2.0;
    for (i, digit) in digits.chars().enumerate() {
        let x = left + i as f32 * (one.x + 3.0 * k) + if i > 1 { 8.0 * k } else { 0.0 };
        let r = Rect::from_min_size(pos2(x, c.y - one.y / 2.0), one);
        plain(ui, r, 5.0 * k, Color32::from_rgb(24, 24, 30));
        let id = ui.id().with(("flip", x.to_bits(), i));
        // (The digit there now, and the one before it.)
        let (now, was) = ui.data(|d| d.get_temp(id)).unwrap_or((digit, digit));
        let (now, was) = if now == digit { (now, was) } else { (digit, now) };
        if ui.data_mut(|d| std::mem::replace(d.get_temp_mut_or(id, (now, was)), (now, was))) != (now, was) {
            crate::ui::motion::start(ui.ctx(), id.with("roll"));
        }
        let come = crate::ui::motion::progress(ui.ctx(), id.with("roll"), crate::ui::motion::Spring::JUMP);
        let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
        for (digit, y) in [(was, -come), (now, 1.0 - come)] {
            p.text(r.center() + vec2(0.0, y * one.y), Align2::CENTER_CENTER, digit, bold_font(21.0 * k), Color32::WHITE);
        }
        ui.painter().hline(r.x_range(), r.center().y, Stroke::new(1.0_f32, Color32::from_black_alpha(150)));
    }
    for y in [-5.0, 5.0] {
        ui.painter().circle_filled(pos2(left + 2.0 * one.x + 3.0 * k + 5.5 * k, c.y + y * k), 1.7 * k, white(210));
    }
}

/// A clock of two rings: the seconds around the minutes, the hour within.
fn clock_ring(ui: &Ui, r: Rect, now: chrono::NaiveDateTime, digits: &str, accent: Color32) {
    use chrono::Timelike;
    let p = ui.painter();
    let ring = |radius: f32, wide: f32, share: f32, color: Color32| {
        p.circle_stroke(r.center(), radius, Stroke::new(wide, white(40)));
        let points = (0..=(share * 60.0).ceil() as usize).map(|i| (i as f32 / 60.0).min(share)).map(|turn| r.center() + Vec2::angled(turn * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2) * radius).collect();
        p.add(Shape::line(points, Stroke::new(wide, color)));
    };
    let half = r.width() / 2.0;
    ring(half * 0.92, half * 0.13, now.second() as f32 / 60.0, accent);
    ring(half * 0.7, half * 0.13, now.minute() as f32 / 60.0, white(220));
    p.text(r.center(), Align2::CENTER_CENTER, digits.split(':').next().unwrap_or_default(), bold_font(half * 0.72), Color32::WHITE);
}

/// A clock with hands.
fn clock_face(ui: &Ui, r: Rect, now: chrono::NaiveDateTime) {
    use chrono::Timelike;
    let (p, c, half) = (ui.painter(), r.center(), r.width() / 2.0);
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

pub(super) fn is_picture(url: &str) -> bool {
    PICTURES.contains(&ending(url).as_str()) && ending(url) != "mp4"
}

/// What plays when the song is pressed: the song itself, or a clip of it where
/// only a page of it is known.
fn playable(bio: &Bio) -> &str {
    let music = bio.music.trim();
    if !plays_here(music) && !bio.clip.is_empty() && bio.clip_of == song_key(bio) { &bio.clip } else { music }
}

/// The player of the site a song's link is of, which plays all of it: its
/// address, and how high it stands (None: as a video does).
fn player_of(link: &str) -> Option<(String, Option<f32>)> {
    use crate::embed_view::{player_src, spotify_embed};
    if let Some(id) = crate::music_rich_presence::youtube_video_id(link).filter(|id| id.len() == 11) {
        return Some((player_src(Some("YouTube"), &format!("https://www.youtube.com/embed/{id}"))?, None));
    }
    if let Some((src, high)) = spotify_embed(link) {
        return Some((src, Some(high)));
    }
    let url = reqwest::Url::parse(link).ok().filter(|u| u.scheme() == "https" && matches!(u.host_str(), Some("soundcloud.com" | "www.soundcloud.com" | "m.soundcloud.com")) && u.path().len() > 1)?;
    let src = reqwest::Url::parse_with_params("https://w.soundcloud.com/player/", [("url", format!("https://soundcloud.com{}", url.path()))]).ok()?;
    Some((player_src(None, src.as_str())?, Some(166.0)))
}

/// That player, unless none can be shown on this computer.
fn player_here(ctx: &egui::Context, bio: &Bio) -> Option<(String, Option<f32>)> {
    player_of(bio.music.trim()).filter(|_| !ctx.data(|d| d.get_temp::<bool>(Id::new("bio_no_player")).unwrap_or(false)))
}

fn player_on(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(Id::new("bio_player_on")).unwrap_or(false))
}

/// How high that player stands, while it is open.
fn player_h(ctx: &egui::Context, bio: &Bio, w: f32, k: f32) -> f32 {
    match player_here(ctx, bio).filter(|_| player_on(ctx)) {
        Some((_, high)) => high.map_or((w * 9.0 / 16.0).max(200.0 * k), |h| h * k.max(0.6)) + 6.0 * k,
        None => 0.0,
    }
}

/// The song by its name and who sings it.
fn song_key(bio: &Bio) -> String {
    format!("{} {}", bio.song.trim(), bio.artist.trim()).trim().to_owned()
}

/// Letters and digits alone, to compare names.
fn bare(text: &str) -> String {
    super::net::plain_title(text).to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect()
}

/// How surely "`title` by `artist`" is the song whose key is `of`: 0 no, 1 its
/// title, 2 its artist too.
fn same_song(of: &str, title: &str, artist: &str) -> u8 {
    let (of, title, artist) = (bare(of), bare(title), bare(artist));
    match !title.is_empty() && of.contains(&title) {
        true => 1 + u8::from(!artist.is_empty() && of.contains(&artist)),
        false => 0,
    }
}

/// What to look for a song by: its name without "(Official Video)", and who
/// sings it unless the name says so ("Who - Song").
fn song_words(bio: &Bio) -> String {
    let title = super::net::plain_title(bio.song.trim());
    let artist = bio.artist.trim().trim_end_matches(" - Topic").trim_end_matches("VEVO");
    if bio.song.contains(" - ") || artist.is_empty() { title } else { format!("{title} {artist}") }
}

/// A song's words, and when each line is sung (0 for all where that isn't known).
pub(super) struct Words {
    of: String,
    lines: Vec<(f32, String)>,
    timed: bool,
}

const WORDS_TAG: &str = "bio-words:";
const WORDS_H: f32 = 116.0;

/// The lines of an LRC file: "[01:02.50] words", some with several times.
fn timed_lines(lrc: &str) -> Vec<(f32, String)> {
    let mut lines = Vec::new();
    for line in lrc.lines() {
        let (mut rest, mut times) = (line.trim(), Vec::new());
        while let Some((time, after)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
            let at = time.split_once(':').and_then(|(m, s)| Some(m.trim().parse::<f32>().ok()? * 60.0 + s.trim().parse::<f32>().ok()?));
            // (Else a note about the file: "[ar: …]".)
            let Some(at) = at else { break };
            times.push(at);
            rest = after.trim_start();
        }
        lines.extend(times.into_iter().map(|t| (t, rest.trim().to_owned())));
    }
    lines.sort_by(|a, b| a.0.total_cmp(&b.0));
    lines
}

/// The words LRCLIB found: timed ones for a whole song as long as theirs, else
/// as they are. (A clip is from somewhere within the song: no time fits it.)
fn words_in(found: &Value, of: &str, long: Option<Duration>) -> Option<Words> {
    let sure = |v: &Value| same_song(of, v["trackName"].as_str().unwrap_or_default(), v["artistName"].as_str().unwrap_or_default());
    let best = found.as_array()?.iter().map(sure).max().filter(|s| *s > 0)?;
    let all: Vec<&Value> = found.as_array()?.iter().filter(|v| sure(v) == best).collect();
    let timed = long.filter(|l| l.as_secs() > 45).and_then(|long| {
        let off = |v: &&Value| (v["duration"].as_f64().unwrap_or(1e6) - long.as_secs_f64()).abs();
        let best = all.iter().copied().filter(|v| v["syncedLyrics"].as_str().is_some_and(|s| !s.is_empty())).min_by(|a, b| off(a).total_cmp(&off(b)))?;
        (off(&best) < 4.0).then(|| timed_lines(best["syncedLyrics"].as_str().unwrap_or_default()))
    });
    if let Some(lines) = timed.filter(|l| !l.is_empty()) {
        return Some(Words { of: of.to_owned(), lines, timed: true });
    }
    let plain = all.iter().find_map(|v| v["plainLyrics"].as_str().filter(|s| !s.trim().is_empty()))?;
    Some(Words { of: of.to_owned(), lines: plain.lines().map(|l| (0.0, l.trim().to_owned())).collect(), timed: false })
}

fn words_of(ctx: &egui::Context, bio: &Bio) -> Option<std::sync::Arc<Words>> {
    let words = ctx.data(|d| d.get_temp::<std::sync::Arc<Words>>(Id::new("bio_words")))?;
    (bio.lyrics && words.of == song_key(bio) && !words.lines.is_empty()).then_some(words)
}

/// How high what is under the song stands: its player, and its words, which
/// open as it plays.
fn under_h(ctx: &egui::Context, s: &Shown, w: f32, k: f32) -> f32 {
    let open = words_of(ctx, s.bio).is_some() && (s.song.playing || !s.song.position.is_zero() || player_on(ctx));
    player_h(ctx, s.bio, w, k) + ctx.animate_bool_with_time_and_easing(Id::new("bio_words_open"), open, 0.35, crate::ui::motion::ease_out) * (WORDS_H + 6.0) * k
}

fn under_ui(ui: &mut Ui, r: Rect, s: &Shown, k: f32) {
    let high = player_h(ui.ctx(), s.bio, r.width(), k);
    if high > 0.0 {
        let place = Rect::from_min_max(r.min + vec2(0.0, 6.0 * k), pos2(r.right(), r.top() + high));
        plain(ui, place, 12.0 * k, Color32::BLACK);
        crate::ui::embeds::report_player(ui, crate::embed_view::SONG, place, 12.0 * k);
        // (Opened just now: into sight.)
        let shown = Id::new("bio_player_shown");
        if !ui.ctx().data(|d| d.get_temp::<bool>(shown).unwrap_or(false)) {
            ui.ctx().data_mut(|d| d.insert_temp(shown, true));
            ui.scroll_to_rect(place, None);
        }
    }
    words_ui(ui, r.with_min_y(r.top() + high), s, k);
}

/// The words, the line that is sung in the middle and alight; or all of them to
/// scroll through.
fn words_ui(ui: &mut Ui, r: Rect, s: &Shown, k: f32) {
    let ctx = ui.ctx().clone();
    let Some(words) = words_of(&ctx, s.bio) else { return };
    let id = Id::new("bio_words_place");
    let r = r.with_min_y(r.top() + 6.0 * k);
    if r.height() < 4.0 {
        return;
    }
    // (As they open, what is around makes room for them to be seen.)
    if s.song.playing && r.height() < WORDS_H * k - 1.0 {
        ui.scroll_to_rect(r.with_max_y(r.top() + WORDS_H * k), None);
    }
    let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    p.add(super::blend(r, Rounding::same(16.0 * k), [Color32::from_black_alpha(130), Color32::from_black_alpha(70)], vec2(0.0, 1.0)));
    let inside = r.shrink2(vec2(16.0 * k, 8.0 * k));
    if !words.timed {
        let mut one = ui.new_child(egui::UiBuilder::new().max_rect(inside).id_salt("bio_words"));
        one.set_clip_rect(inside.intersect(ui.clip_rect()));
        egui::ScrollArea::vertical().id_salt("bio_words_scroll").auto_shrink([false, false]).show(&mut one, |ui| {
            for (_, line) in &words.lines {
                ui.add(egui::Label::new(RichText::new(line).font(medium(13.5 * k)).color(white(220))).selectable(false));
            }
        });
        return;
    }
    let at = s.song.position.as_secs_f32() + 0.25;
    let now = words.lines.partition_point(|l| l.0 <= at);
    let place = ctx.animate_value_with_time(id, now as f32, 0.3);
    let step = 25.0 * k;
    for (i, (_, line)) in words.lines.iter().enumerate() {
        let off = i as f32 + 1.0 - place;
        if off.abs() > 3.5 {
            continue;
        }
        let near = (1.0 - off.abs()).max(0.0);
        let color = Color32::WHITE.gamma_multiply((0.32 + 0.68 * near) * (1.0 - (off.abs() - 1.5).max(0.0) / 2.0));
        let text = self::line(ui, if line.is_empty() { "\u{266a}" } else { line }, bold_font((13.5 + 3.0 * near) * k), color, inside.width());
        p.galley(pos2(inside.center().x - text.size().x / 2.0, r.center().y + off * step - text.size().y / 2.0), text, color);
    }
    if s.song.playing {
        ctx.request_repaint_after(Duration::from_millis(50));
    }
}

/// How loud a part of a song is, as a share of a bar: quiet notes show too.
fn heard(level: f32, gain: f32) -> f32 {
    (level * gain).sqrt().min(1.0)
}

/// The music player, a strip on the background itself: the cover with its shade
/// behind it, the name beside bars that move with what is heard, the keys, and
/// a line that is where the song is.
fn song_ui(ui: &mut Ui, r: Rect, s: &Shown, k: f32) -> Option<Act> {
    let bio = s.bio;
    let ctx = ui.ctx().clone();
    let id = ui.id().with("bio_song");
    // A song just put there jumps in.
    let song = Id::new((bio.music.trim(), bio.song.trim()));
    let before = ctx.data_mut(|d| std::mem::replace(d.get_temp_mut_or_default::<Option<Id>>(id), Some(song)));
    if before.is_some_and(|b| b != song) {
        crate::ui::motion::start(&ctx, id.with("in"));
    }
    let come = crate::ui::motion::progress(&ctx, id.with("in"), crate::ui::motion::Spring::JUMP);
    let r = r.translate(vec2(0.0, (1.0 - come) * 26.0 * k));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r).id_salt("bio_song"));
    let ui = &mut child;
    ui.set_opacity(come.clamp(0.0, 1.0));
    let p = ui.painter().clone();

    let (url, cover) = (playable(bio), bio.cover.trim());
    let player = player_here(&ctx, bio);
    let on = player.is_some() && player_on(&ctx);
    let own = plays_here(url) && player.is_none();
    let moves = crate::ui::may_animate();
    let going = ctx.animate_bool_with_time_and_easing(id.with("going"), (s.song.playing || on) && moves, 0.5, crate::ui::motion::ease_out);
    let level = |i: usize, gain: f32| ctx.animate_value_with_time(id.with(("level", i)), heard(s.levels[i], gain), 0.09) * going;
    let [low, middle, high] = [level(0, 2.6), level(1, 3.2), level(2, 6.0)];
    let time = ctx.input(|i| i.time) as f32;

    // (A soft dark under it, to be read on any picture.)
    p.add(super::blend(r, Rounding::same(16.0 * k), [Color32::from_black_alpha(38), Color32::from_black_alpha(130)], vec2(0.0, 1.0)));
    let side = 58.0 * k;
    let face = Rect::from_min_size(pos2(r.left() + 14.0 * k, r.top() + 12.0 * k), Vec2::splat(side));
    let beat = face.expand(low * 1.6 * k);
    // Its shade looks out behind it, a little further with every beat.
    let shade = Rect::from_center_size(face.center() + vec2((13.0 + 5.0 * going + 3.0 * low) * k, 0.0), Vec2::splat(side * 0.84));
    if media(ui, shade, Rounding::same(11.0 * k), cover, Bio::MIDDLE, false) {
        plain(ui, shade, 11.0 * k, Color32::from_black_alpha(140));
    }
    for i in 1..=4 {
        p.rect_filled(beat.translate(vec2(0.0, 2.0 * k)).expand(i as f32 * 1.5 * k), (13.0 + i as f32) * k, Color32::from_black_alpha(26));
    }
    if !media(ui, beat, Rounding::same(13.0 * k), cover, Bio::MIDDLE, false) {
        plain(ui, beat, 13.0 * k, Color32::from_rgb(44, 45, 54));
        p.text(beat.center(), Align2::CENTER_CENTER, "\u{266a}", FontId::proportional(28.0 * k), Color32::WHITE);
    }

    // The keys: from the start, play, ten seconds on.
    let mut act = None;
    let page = !own && player.is_none() && url.starts_with("http");
    let playable = own || player.is_some() || page || !bio.song.trim().is_empty();
    let middle_key = pos2(r.right() - if own { 62.0 } else { 34.0 } * k, face.center().y);
    let key = |ui: &mut Ui, name: &str, at: Pos2, size: f32, hint: &str| {
        let hit = ui.interact(Rect::from_center_size(at, Vec2::splat(size)), id.with(name.to_owned()), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        let over = ctx.animate_bool_with_time(id.with((name.to_owned(), "over")), hit.hovered(), 0.14);
        let press = if hit.is_pointer_button_down_on() { 0.9 } else { 1.0 };
        (hit.on_hover_text(tr(hint)).clicked(), over, press)
    };
    if own {
        for (name, way, hint) in [("back", -1.0, "From the start"), ("on", 1.0, "10 seconds on")] {
            let at = middle_key + vec2(way * 37.0 * k, 0.0);
            let (hit, over, press) = key(ui, name, at, 28.0 * k, hint);
            let (half, color) = (5.2 * k * press, white((150.0 + 105.0 * over) as u8));
            p.add(Shape::convex_polygon(vec![at + vec2(-way * half, -half), at + vec2(way * half * 0.7, 0.0), at + vec2(-way * half, half)], color, Stroke::NONE));
            p.line_segment([at + vec2(way * half, -half), at + vec2(way * half, half)], Stroke::new(1.8 * k, color));
            if let Some(long) = s.song.duration.filter(|l| hit && !l.is_zero()) {
                act = Some(Act::Seek(if way < 0.0 { 0.0 } else { ((s.song.position.as_secs_f32() + 10.0) / long.as_secs_f32()).min(0.995) }));
            }
        }
    }
    if playable {
        let hint = if page { "Opens in your browser" } else if on { "Stop" } else if s.song.playing { "Pause" } else { "Play" };
        let (hit, over, press) = key(ui, "play", middle_key, 38.0 * k, hint);
        let half = 18.0 * k * press * (1.0 + 0.08 * over);
        for i in 1..=5 {
            p.circle_filled(middle_key, half + i as f32 * (1.6 + 1.8 * low) * k, Color32::WHITE.gamma_multiply(0.05));
        }
        p.circle_filled(middle_key, half, Color32::from_rgb(244, 244, 247));
        // (A page isn't played here: an arrow out, not a play button.)
        let glyph = if page { icon::OPEN_EXTERNAL } else if s.song.playing || on { icon::PAUSE } else { icon::PLAY };
        if s.song.loading {
            // (On its way: a turning arc.)
            let turn = time * 5.0;
            let arc = (0..=14).map(|i| middle_key + Vec2::angled(turn + i as f32 * 0.3) * 8.0 * k).collect();
            p.add(Shape::line(arc, Stroke::new(2.2 * k, Color32::from_rgb(18, 18, 22))));
            ctx.request_repaint();
        } else {
            p.text(middle_key, Align2::CENTER_CENTER, glyph, icon_font(15.0 * k * press), Color32::from_rgb(18, 18, 22));
        }
        if hit {
            act = Some(match player {
                Some((src, _)) => Act::Player(src),
                None if page => Act::Open(url.to_owned()),
                None => Act::Song,
            });
        }
    }

    let x = shade.right().max(face.right() + 21.0 * k) + 13.0 * k;
    let end = middle_key.x - if own { 58.0 } else { 26.0 } * k;
    // Bars beside the name, as they stand on a player.
    let foot = face.top() + 27.0 * k;
    for (i, loud) in [low, middle, high, middle].into_iter().enumerate() {
        let rest = [0.45, 0.9, 0.6, 0.35][i];
        let dance = (0.25 + 0.75 * loud) * (0.55 + 0.45 * (time * (7.0 + i as f32) + i as f32 * 1.7).sin().abs());
        let tall = (rest * (1.0 - going) + dance * going).clamp(0.15, 1.0) * 13.0 * k;
        p.rect_filled(Rect::from_min_max(pos2(x + i as f32 * 3.8 * k, foot - tall), pos2(x + (i as f32 * 3.8 + 2.3) * k, foot)), 1.1 * k, Color32::WHITE);
    }
    let from = x + 21.0 * k;
    let title = if bio.song.trim().is_empty() { tr("Music") } else { bio.song.trim() };
    let whole = p.layout_no_wrap(title.to_owned(), bold_font(15.5 * k), Color32::WHITE);
    let top = foot + 3.5 * k - whole.size().y;
    // (A name longer than its place goes round while the song plays.)
    let lane = p.with_clip_rect(Rect::from_min_max(pos2(from, top - 2.0), pos2(end, top + whole.size().y + 2.0)).intersect(ui.clip_rect()));
    let round_by = whole.size().x + 28.0 * k;
    let along = if whole.size().x > end - from { (time * 26.0 * k * going) % round_by } else { 0.0 };
    if along > 0.0 {
        lane.galley(pos2(from - along, top), whole.clone(), Color32::WHITE);
        lane.galley(pos2(from - along + round_by, top), whole, Color32::WHITE);
    } else {
        lane.galley(pos2(from, top), line(ui, title, bold_font(15.5 * k), Color32::WHITE, end - from), Color32::WHITE);
    }
    p.galley(pos2(x, foot + 6.0 * k), line(ui, bio.artist.trim(), medium(12.0 * k), white(165), end - x), white(165));

    if own {
        let (at, long) = (s.song.position, s.song.duration);
        let done = long.filter(|l| !l.is_zero()).map_or(0.0, |l| (at.as_secs_f32() / l.as_secs_f32()).min(1.0));
        let y = r.bottom() - 13.0 * k;
        let bar = Rect::from_min_max(pos2(r.left() + 46.0 * k, y - 1.5 * k), pos2(r.right() - 46.0 * k, y + 1.5 * k));
        let hit = ui.interact(bar.expand2(vec2(4.0, 7.0)), id.with("seek"), Sense::click_and_drag()).on_hover_cursor(CursorIcon::PointingHand);
        let over = ctx.animate_bool_with_time(id.with("seek_over"), hit.hovered() || hit.dragged(), 0.14);
        let bar = bar.expand2(vec2(0.0, over * k));
        let to = hit.interact_pointer_pos().map(|to| ((to.x - bar.left()) / bar.width()).clamp(0.0, 1.0));
        let done = to.filter(|_| hit.dragged()).unwrap_or(done);
        p.rect_filled(bar, bar.height() / 2.0, white(58));
        let now = bar.left() + bar.width() * done;
        p.rect_filled(bar.with_max_x(now.max(bar.left() + bar.height())), bar.height() / 2.0, Color32::WHITE);
        for (size, alpha) in [(8.0, 0.14), (3.4 + over, 1.0)] {
            p.circle_filled(pos2(now, y), size * k * (1.0 + 0.3 * low), Color32::WHITE.gamma_multiply(alpha));
        }
        let small = |x: f32, align: Align2, d: Option<Duration>| p.text(pos2(x, y), align, d.map_or("-:--".into(), crate::audio::fmt_time), FontId::proportional(10.0 * k), white(180));
        small(r.left() + 14.0 * k, Align2::LEFT_CENTER, Some(at));
        small(r.right() - 14.0 * k, Align2::RIGHT_CENTER, long);
        if let Some(to) = to.filter(|_| (hit.clicked() || hit.drag_stopped()) && long.is_some()) {
            act = Some(Act::Seek(to));
        }
        if s.song.playing || going > 0.0 {
            ctx.request_repaint_after(Duration::from_millis(if moves { 16 } else { 250 }));
        }
    }
    act
}

/// A server you are in, as a strip of its own banner.
struct Place {
    name: String,
    icon: String,
    banner: String,
    /// How many are online, and how many there are.
    counts: Option<[u64; 2]>,
}

fn places_of(ctx: &egui::Context, bio: &Bio, store: &crate::store::Store) -> Vec<Place> {
    bio.servers.iter().filter_map(|id| {
        let g = &store.guilds.get(&Sku(*id))?.guild;
        Some(Place { name: g.name.clone(), icon: g.icon_animated_url(96).unwrap_or_default(), banner: g.banner_url(600).unwrap_or_default(), counts: ctx.data(|d| d.get_temp(counts_id(*id))).or_else(|| g.member_count.map(|n| [0, n])) })
    }).collect()
}

fn counts_id(guild: u64) -> Id {
    Id::new(("bio_guild_counts", guild))
}

fn place_ui(ui: &Ui, r: Rect, of: &Place, k: f32) {
    let (p, round) = (ui.painter(), r.height() * 0.42);
    let own = crate::style::color_for(&of.name);
    p.add(super::blend(r, Rounding::same(round), [own.lerp_to_gamma(Color32::BLACK, 0.75), own.lerp_to_gamma(Color32::BLACK, 0.2)], vec2(1.0, 0.3)));
    // (One without a banner has its icon there, near.)
    let _ = media(ui, r, Rounding::same(round), &of.banner, Bio::MIDDLE, false) || media(ui, r, Rounding::same(round), &of.icon, Bio::MIDDLE, false);
    p.add(super::blend(r, Rounding::same(round), [Color32::from_black_alpha(170), Color32::from_black_alpha(40)], vec2(1.0, 0.0)));
    p.rect_stroke(r, round, Stroke::new(1.0_f32, white(34)));
    let face = Rect::from_center_size(pos2(r.left() + r.height() * 0.56, r.center().y), Vec2::splat(r.height() * 0.7));
    if !media(ui, face, Rounding::same(12.0 * k), &of.icon, Bio::MIDDLE, false) {
        plain(ui, face, 12.0 * k, Color32::from_rgb(52, 54, 66));
        p.text(face.center(), Align2::CENTER_CENTER, crate::ui::acronym(&of.name), medium(13.0 * k), Color32::WHITE);
    }
    let x = face.right() + 10.0 * k;
    p.galley(pos2(x, r.center().y - if of.counts.is_some() { 18.0 } else { 9.0 } * k), line(ui, &of.name, bold_font(14.5 * k), Color32::WHITE, r.right() - x - 14.0 * k), Color32::WHITE);
    let Some([online, all]) = of.counts else { return };
    let mut x = x + 3.0 * k;
    let y = r.center().y + 11.0 * k;
    for (n, says, color) in [(online, "Online", Color32::from_rgb(52, 196, 118)), (all, "Members", Color32::from_rgb(150, 154, 166))] {
        if n == 0 {
            continue;
        }
        p.circle_filled(pos2(x, y), 3.4 * k, color);
        let g = p.text(pos2(x + 8.0 * k, y), Align2::LEFT_CENTER, crate::ui::popups::group_digits(n), bold_font(12.0 * k), Color32::WHITE);
        let g = p.text(pos2(g.right() + 4.0 * k, y), Align2::LEFT_CENTER, tr(says), FontId::proportional(12.0 * k), white(190));
        x = g.right() + 14.0 * k;
    }
}

/// The profile without a card, on its background: a large name at the left and
/// the picture at the right, then servers, boxes and the song under each other.
fn laid_open(ui: &mut Ui, area: Rect, s: &Shown, k: f32, draw: bool) -> (f32, Option<Act>, Rect) {
    let (bio, w) = (s.bio, 560.0 * k);
    let left = area.center().x - w / 2.0;
    let av = 122.0 * k;
    let text_w = w - av - 40.0 * k;
    let real = s.me.map(|u| crate::streamer::username(u).into_owned()).unwrap_or_default();
    let username = self::username(bio).unwrap_or(&real).trim_start_matches('@');
    let about = Some(bio.about.trim()).filter(|a| !a.is_empty() && bio.shows(Section::About));
    let wrapped = |text: &str| egui::text::LayoutJob::simple(text.to_owned(), FontId::proportional(14.0 * k), white(225), text_w);
    let about_h = about.map_or(0.0, |a| ui.painter().layout_job(wrapped(a)).size().y + 10.0 * k);
    let signs = signs_of(bio);
    let signs_w = signs.len() as f32 * 50.0 * k;
    let signs_h = signs_height(signs.len(), text_w / 1.4, 1.4 * k);
    let line_h = [bio.place.trim(), bio.status.trim()].iter().any(|t| !t.is_empty()) as u8 as f32 * 22.0 * k;
    let head_h = (42.0 * k + if username.is_empty() { 0.0 } else { 20.0 * k } + about_h + signs_h + 8.0 * k).max(av + 10.0 * k + line_h);
    let one = 62.0 * k;
    let servers_h = s.places.len() as f32 * (one + 10.0 * k);
    let tiles_h = s.tiles.len().div_ceil(2) as f32 * (TILE + 8.0) * k;
    let has_song = !bio.song.trim().is_empty() || !bio.music.trim().is_empty();
    let words = if has_song { under_h(ui.ctx(), s, w, k) } else { 0.0 };
    let all = head_h + 16.0 * k + servers_h + tiles_h + if has_song { (8.0 + SONG) * k + words } else { 0.0 };
    if !draw {
        return (all, None, Rect::NOTHING);
    }
    let whole = Rect::from_min_size(pos2(left, area.top()), vec2(w, all));
    let p = ui.painter().clone();
    let mut act = None;

    // The picture, alight in the accent, with what is worn around it.
    let face = Rect::from_center_size(pos2(whole.right() - av / 2.0 - 8.0 * k, whole.top() + av / 2.0), Vec2::splat(av * 0.86));
    let accent = rgb(bio.accent);
    let breath = if crate::ui::may_animate() { 0.8 + 0.2 * (ui.input(|i| i.time) as f32 * 1.5).sin() } else { 1.0 };
    for i in 1..=9 {
        p.circle_stroke(face.center(), face.width() / 2.0 + i as f32 * 1.5 * k, Stroke::new(1.8 * k, accent.gamma_multiply(bio.edge / 100.0 * 0.34 * breath / i as f32)));
    }
    if !media(ui, face, Rounding::same(face.width() / 2.0), &bio.avatar, bio.avatar_at, false) {
        crate::ui::paint_avatar(ui, face, s.me.map(|u| u.avatar_or_default(256)), &s.name);
    }
    if !bio.effects.decoration.is_empty() {
        let with = User { avatar_decoration_data: Some(AvatarDecoration { asset: bio.effects.decoration.clone(), sku_id: None }), ..User::default() };
        if let Some(uri) = crate::ui::decoration_uri(&with, true) {
            quiet(ui, face.expand(face.width() * 0.1), uri, Color32::WHITE);
        }
    }
    let mut y = whole.top() + av + 4.0 * k;
    for (glyph, text) in [(icon::PIN, bio.place.trim()), (icon::EMOJI, bio.status.trim())].into_iter().filter(|t| !t.1.is_empty()).take(1) {
        let g = line(ui, text, medium(12.5 * k), Color32::WHITE, av + 40.0 * k);
        let from = face.center().x - (g.size().x + 17.0 * k) / 2.0;
        p.text(pos2(from, y + line_h / 2.0), Align2::LEFT_CENTER, glyph, icon_font(12.0 * k), accent);
        p.galley(pos2(from + 17.0 * k, y + (line_h - g.size().y) / 2.0), g, Color32::WHITE);
    }

    // The name, large.
    let styled = User { display_name_styles: Some(DisplayNameStyle { font_id: bio.font, effect_id: bio.name_effect, colors: name_colors(bio) }), ..User::default() };
    y = whole.top();
    let named = crate::ui::paint_styled_name(&p, pos2(left + 6.0 * k, y + 21.0 * k), Align2::LEFT_CENTER, &s.name, bold_font(33.0 * k), &styled, Color32::WHITE);
    let size = 19.0 * k;
    let fit = ((whole.right() - av - 24.0 * k - named.right()) / (size + 5.0 * k)).max(0.0) as usize;
    for i in 0..(s.badges.len() + s.custom.len()).min(fit) {
        let cell = Rect::from_center_size(pos2(named.right() + 18.0 * k + i as f32 * (size + 5.0 * k), y + 22.0 * k), Vec2::splat(size));
        match s.badges.get(i) {
            Some(icon) => _ = quiet(ui, cell, badge(ui, icon, size), Color32::WHITE),
            None => super::control::paint_custom_badge(ui, cell, s.custom[i - s.badges.len()]),
        }
    }
    y += 42.0 * k;
    if !username.is_empty() {
        p.text(pos2(left + 7.0 * k, y + 8.0 * k), Align2::LEFT_CENTER, format!("@{username}"), medium(13.0 * k), white(150));
        y += 20.0 * k;
    }
    if let Some(a) = about {
        let typed = if bio.typing && crate::ui::may_animate() { typed_so_far(ui, a) } else { a.to_owned() };
        p.galley(pos2(left + 7.0 * k, y + 2.0 * k), p.layout_job(wrapped(&typed)), Color32::WHITE);
        y += about_h;
    }
    let wide = signs_w.min(text_w);
    act = signs_ui(ui, pos2(left + 4.0 * k + wide / 2.0, y + 6.0 * k), wide, &signs, bio, 1.4 * k).or(act);

    y = whole.top() + head_h + 16.0 * k;
    for of in &s.places {
        place_ui(ui, Rect::from_min_size(pos2(left, y), vec2(w, one)), of, k);
        y += one + 10.0 * k;
    }
    for (i, t) in s.tiles.iter().enumerate() {
        let alone = i + 1 == s.tiles.len() && i % 2 == 0;
        let wide = if alone { w } else { (w - 8.0 * k) / 2.0 };
        let r = Rect::from_min_size(pos2(left + (i % 2) as f32 * (wide + 8.0 * k), y + (i / 2) as f32 * (TILE + 8.0) * k), vec2(wide, TILE * k));
        plain(ui, r, 14.0 * k, Color32::from_black_alpha(80));
        if tile_ui(ui, r, t, bio, k, i) && t.url.starts_with("http") {
            act = Some(Act::Open(t.url.clone()));
        }
    }
    if has_song {
        let r = Rect::from_min_size(pos2(left, y + tiles_h + 8.0 * k), vec2(w, SONG * k));
        act = song_ui(ui, r, s, k).or(act);
        under_ui(ui, Rect::from_min_size(r.left_bottom(), vec2(w, words)), s, k);
    }
    (all, act, whole)
}

impl RustCord {
    fn glass_bio_draw(&mut self, ui: &mut Ui, rect: Rect, most: f32, frost: bool) {
        let me = self.store.me.as_ref();
        let look = &self.glass.look;
        let s = Shown { frost, places: places_of(ui.ctx(), &look.bio, &self.store), ..shown(&look.bio, me, &look.profile.custom, &self.store, &self.audio) };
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

    /// A clip for a song that is only a page, and the words of one that plays.
    fn song_tick(&mut self, ctx: &egui::Context) {
        let on = self.embed_playing(crate::embed_view::SONG);
        ctx.data_mut(|d| d.insert_temp(Id::new("bio_player_on"), on));
        let bio = &self.glass.look.bio;
        if self.audio.state(playable(bio)).playing {
            self.audio.set_apart(playable(bio), bio.volume / 100.0);
        }
        let key = song_key(bio);
        if bio.song.trim().is_empty() {
            return;
        }
        let desk = &mut self.glass.bio;
        // (Not at every letter that is typed.)
        if desk.song_now.as_ref().is_none_or(|n| n.0 != key) {
            desk.song_now = Some((key.clone(), Instant::now()));
        }
        if desk.song_now.as_ref().is_some_and(|n| n.1.elapsed() < Duration::from_millis(900)) {
            return ctx.request_repaint_after(Duration::from_millis(950));
        }
        let (mut jobs, looked) = (Vec::new(), song_words(bio));
        if !plays_here(bio.music.trim()) && bio.clip_of != key && desk.clip_asked.as_ref() != Some(&looked) {
            desk.clip_asked = Some(looked.clone());
            jobs.push(Job::Clip { words: looked.clone(), title: super::net::plain_title(bio.song.trim()) });
        }
        if bio.lyrics && desk.words_asked.as_ref() != Some(&key) && (on || self.audio.state(playable(bio)).playing) {
            desk.words_asked = Some(key.clone());
            if let Ok(url) = reqwest::Url::parse_with_params("https://lrclib.net/api/search", [("q", &looked)]) {
                jobs.push(Job::Ask { tag: format!("{WORDS_TAG}{key}"), url: url.into(), body: Body::None });
            }
        }
        if !jobs.is_empty() {
            self.studio_send(jobs);
        }
    }

    /// The clip that was looked for. (One of another song is none.)
    pub(super) fn clip_found(&mut self, query: &str, result: &Result<Vec<Song>, String>) {
        if self.glass.bio.clip_asked.as_deref() != Some(query) {
            return;
        }
        let play = std::mem::take(&mut self.glass.bio.play_next);
        if !self.clip_taken(query, result.as_deref().unwrap_or_default()) && play {
            self.toast(tr("This song wasn't found. Paste its YouTube link in Music: it plays whole."), true);
        } else if play {
            self.glass_bio_song();
        }
    }

    /// Whether one of `songs` is the song asked for: it is its clip then.
    fn clip_taken(&mut self, query: &str, songs: &[Song]) -> bool {
        let bio = &mut self.glass.look.bio;
        if song_words(bio) != query || plays_here(bio.music.trim()) {
            return false;
        }
        let key = song_key(bio);
        let dead = &self.glass.bio.dead;
        let sure = |s: &Song| if plays_here(&s.preview) && !dead.contains(&s.preview) { same_song(&key, &s.title, &s.artist) } else { 0 };
        // (Of equals, the first.)
        let Some(clip) = songs.iter().rev().max_by_key(|s| sure(s)).filter(|s| sure(s) > 0) else { return false };
        (bio.clip, bio.clip_of) = (clip.preview.clone(), key);
        self.glass.touched();
        true
    }

    /// The song isn't at `url` any more, or can't be played: another clip of it
    /// is looked for, and plays. False where there is none to look for.
    pub(crate) fn bio_song_gone(&mut self, url: &str) -> bool {
        let (bio, desk) = (&mut self.glass.look.bio, &mut self.glass.bio);
        let found = url == bio.clip || [".apple.com/", ".dzcdn.net/"].iter().any(|h| url.contains(h));
        if url != playable(bio) || !found || bio.song.trim().is_empty() {
            return false;
        }
        if url == bio.music.trim() {
            bio.music.clear();
        }
        bio.clip.clear();
        bio.clip_of.clear();
        desk.dead.insert(url.to_owned());
        (desk.play_next, desk.clip_asked) = (true, None);
        self.glass.touched();
        true
    }

    /// The words that were looked for. True if `tag` is theirs.
    pub(super) fn words_found(&mut self, ctx: &egui::Context, tag: &str, result: &Result<Value, String>) -> bool {
        let Some(key) = tag.strip_prefix(WORDS_TAG) else { return false };
        let long = self.audio.state(playable(&self.glass.look.bio)).duration;
        if let Some(words) = result.as_ref().ok().and_then(|v| words_in(v, key, long)) {
            ctx.data_mut(|d| d.insert_temp(Id::new("bio_words"), std::sync::Arc::new(words)));
            ctx.request_repaint();
        }
        true
    }

    /// What came of a widget that was sent.
    pub(super) fn board_sent(&mut self, result: Result<(), String>) {
        self.glass.bio.sending = false;
        match result {
            Ok(()) => self.toast(tr("It is on Discord now. The first time, add it on your profile: Add Widget."), false),
            Err(e) => self.toast(trf("Discord didn't take it: {error}", &[("error", &tr(&e))]), true),
        }
    }

    /// The activity on your profile, as you write it: everybody sees it. (It is
    /// the CustomRPC plugin's, which has more to set.)
    fn live_page(&mut self, ui: &mut Ui, t: &Theme) {
        use rencord::plugins::custom_rpc as rpc;
        use rencord::SettingValue::Text;
        let Some(i) = self.rencord.entries().iter().position(|e| e.meta.id == rpc::ID) else { return };
        let (on, kept) = (self.rencord.entries()[i].enabled, &self.rencord.entries()[i].settings);
        let now = chrono::Utc::now().timestamp_millis();
        let mut live = self.glass.bio.live.clone().unwrap_or_else(|| {
            let kind = kept.text(rpc::TYPE);
            let streams = kind == "streaming";
            let since = kept.text(rpc::START_TIME).trim().parse::<i64>().ok().filter(|_| kept.text(rpc::TIMESTAMP_MODE) == "custom");
            Live { title: kept.text(if streams { rpc::DETAILS } else { rpc::APP_NAME }), line: kept.text(if streams { rpc::STATE } else { rpc::DETAILS }), picture: kept.text(rpc::IMAGE_BIG), link: kept.text(rpc::STREAM_LINK), hours: since.map_or(String::new(), |s| format!("{:.1}", (now - s) as f64 / 3_600_000.0)), kind }
        });
        let streams = live.kind == "streaming";
        note(ui, t, "It is on your Discord profile for everybody, for as long as RustCord is open.");
        // As it looks there.
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width().min(440.0), 128.0), Sense::hover());
        let p = ui.painter();
        p.rect(r, 12.0, Color32::from_rgb(23, 23, 26), Stroke::new(1.0_f32, white(24)));
        let head = KINDS.iter().find(|k| k.0 == live.kind).map_or("Playing", |k| k.1);
        p.text(r.min + vec2(18.0, 24.0), Align2::LEFT_CENTER, tr(head), medium(14.0), Color32::WHITE);
        let face = Rect::from_min_size(r.min + vec2(18.0, 44.0), Vec2::splat(66.0));
        if !media(ui, face, Rounding::same(8.0), &live.picture, Bio::MIDDLE, false) {
            plain(ui, face, 8.0, Color32::from_rgb(44, 45, 52));
            p.text(face.center(), Align2::CENTER_CENTER, icon::GAME_CONTROLLER, icon_font(24.0), white(150));
        }
        let (x, room) = (face.right() + 14.0, r.right() - face.right() - 28.0);
        let title = if live.title.trim().is_empty() { tr("Your title") } else { live.title.trim() };
        p.galley(pos2(x, face.top() + 4.0), line(ui, title, bold_font(15.5), Color32::WHITE, room), Color32::WHITE);
        p.galley(pos2(x, face.top() + 25.0), line(ui, live.line.trim(), FontId::proportional(13.0), white(215), room), Color32::WHITE);
        let secs = (hours_of(&live.hours) * 3600.0) as u64;
        p.text(pos2(x, face.bottom() - 10.0), Align2::LEFT_CENTER, format!("{} {}:{:02}:{:02}", icon::GAME_CONTROLLER, secs / 3600, secs / 60 % 60, secs % 60), icon_font(12.0), Color32::from_rgb(70, 206, 128));
        ui.add_space(8.0);

        if let Some(k) = choice(ui, t, &KINDS, KINDS.iter().find(|k| k.0 == live.kind).map_or("playing", |k| k.0)) {
            live.kind = k.to_owned();
        }
        field(ui, t, "Title", &mut live.title, "e.g. made by me", 128);
        field(ui, t, "Second line", &mut live.line, "A short line", 128);
        field(ui, t, "Picture's link (https)", &mut live.picture, "https://i.imgur.com/….gif", 256);
        if ["discordapp.", "look:"].iter().any(|b| live.picture.contains(b)) {
            note(ui, t, "Discord takes no links of its own here, nor files of yours: put the picture on imgur or the like, and use its direct link.");
        }
        if streams {
            field(ui, t, "Your Twitch or YouTube link", &mut live.link, "https://twitch.tv/…", 512);
            note(ui, t, "Discord shows “Streaming” only with such a link.");
        }
        field(ui, t, "Hours it has gone on", &mut live.hours, "e.g. 5", 8);
        ui.add_space(8.0);
        let (mut go, mut stop) = (false, false);
        let linked = ["https://twitch.tv/", "https://www.twitch.tv/", "https://youtube.com/", "https://www.youtube.com/", "https://youtu.be/"].iter().any(|l| live.link.trim().starts_with(l));
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            go = Button::primary(if on { "Show the changes" } else { "Show it to everybody" }).enabled(!live.title.trim().is_empty() && (!streams || linked)).show(ui, t).clicked();
            stop = on && Button::secondary("Take it off").show(ui, t).clicked();
        });
        if self.do_not_track() {
            note(ui, t, "Nobody sees it: the DoNotTrack plugin is on.");
        }
        if go {
            let (title, second) = (live.title.trim().to_owned(), live.line.trim().to_owned());
            let start = now - (hours_of(&live.hours) * 3_600_000.0) as i64;
            let (name, details, state) = if streams { ("Twitch".to_owned(), title, second) } else { (title, second, String::new()) };
            let mut all = vec![(rpc::TYPE, live.kind.clone()), (rpc::APP_NAME, name), (rpc::DETAILS, details), (rpc::STATE, state), (rpc::IMAGE_BIG, live.picture.trim().to_owned()), (rpc::STREAM_LINK, live.link.trim().to_owned()), (rpc::TIMESTAMP_MODE, "custom".to_owned()), (rpc::START_TIME, start.to_string()), (rpc::END_TIME, String::new())];
            // (A picture is given through an application: Discord asks for one.)
            if self.rencord.entries()[i].settings.text(rpc::APP_ID).trim().is_empty() {
                all.push((rpc::APP_ID, crate::music_rich_presence::APP_ID.to_owned()));
            }
            for (key, value) in all {
                self.rencord.set_setting(i, key, Text(value));
            }
            self.rencord.set_setting(i, rpc::ENABLE_PRESENCE, rencord::SettingValue::Bool(true));
            if std::mem::take(&mut self.prefs.vr) {
                self.save_prefs();
            }
        }
        if go || stop {
            self.rencord.set_enabled(i, go);
            self.custom_rpc_refresh();
            if go {
                self.say_seen(KINDS.iter().find(|k| k.0 == live.kind).map_or("Playing", |k| k.1));
            }
        }
        self.glass.bio.live = Some(live);
    }

    /// What was pressed on one of your Discord cards, once it is drawn.
    pub(super) fn glass_card_act(&mut self, ctx: &egui::Context) {
        self.song_tick(ctx);
        // How many are in the servers shown: asked for every ten minutes.
        if self.conn == crate::app::ConnState::Online {
            for id in self.glass.look.bio.servers.clone() {
                let tag = format!("bio-guild:{id}");
                if let Some(Ok(v)) = self.api_take(&tag) {
                    if let (Some(on), Some(all)) = (v["approximate_presence_count"].as_u64(), v["approximate_member_count"].as_u64()) {
                        ctx.data_mut(|d| d.insert_temp(counts_id(id), [on, all]));
                    }
                }
                let asked = counts_id(id).with("asked");
                if !ctx.data(|d| d.get_temp::<Instant>(asked)).is_some_and(|at| at.elapsed() < Duration::from_secs(600)) {
                    ctx.data_mut(|d| d.insert_temp(asked, Instant::now()));
                    self.api(&tag, reqwest::Method::GET, format!("/guilds/{id}?with_counts=true"), None);
                }
            }
        }
        if let Some(act) = ctx.data_mut(|d| d.remove_temp::<Option<Act>>(Id::new("bio_card_act")).flatten()) {
            self.glass_bio_act(ctx, act);
        }
    }

    fn glass_bio_act(&mut self, ctx: &egui::Context, act: Act) {
        match act {
            Act::Open(url) => ctx.open_url(egui::OpenUrl::new_tab(url)),
            Act::Song => self.glass_bio_song(),
            Act::Player(src) => self.bio_player(src),
            Act::Seek(to) => {
                let url = playable(&self.glass.look.bio).to_owned();
                self.audio.seek(&url, to);
            }
        }
    }

    /// Plays the profile's song, or pauses it.
    fn glass_bio_song(&mut self) {
        let url = playable(&self.glass.look.bio).to_owned();
        if !plays_here(&url) {
            // (Only its name is known, or a page: a clip of it is looked for, and plays then.)
            let desk = &mut self.glass.bio;
            (desk.play_next, desk.clip_asked) = (true, None);
            self.glass.look.bio.clip_of.clear();
            return;
        }
        // (One of this computer's isn't to be downloaded.)
        if let Some(file) = person_look::file_of(&url).filter(|_| !self.audio.cache.contains_key(&url)) {
            match std::fs::read(file) {
                Ok(bytes) => self.audio.remember(url.clone(), bytes.into()),
                Err(e) => return self.toast(e.to_string(), true),
            }
        }
        self.audio.set_apart(&url, self.glass.look.bio.volume / 100.0);
        self.audio_toggle(&url);
    }

    /// Opens the player of the song's site under it, or closes it.
    fn bio_player(&mut self, src: String) {
        use crate::embed_view::SONG;
        let on = self.embed_playing(SONG);
        if let Some(v) = &mut self.embed_view {
            v.stop();
        }
        (self.video_player, self.embed_request) = (None, None);
        if !on {
            self.ctx.data_mut(|d| d.insert_temp(Id::new("bio_player_shown"), false));
            self.embed_request = Some(crate::app::EmbedRequest { key: SONG, channel: SONG.0, src, bg: Color32::BLACK, at: Instant::now() });
        }
    }

    /// No site's player can be shown here: half a minute of the song is played.
    pub(crate) fn bio_no_player(&mut self) {
        self.ctx.data_mut(|d| d.insert_temp(Id::new("bio_no_player"), true));
        self.glass_bio_song();
    }

    /// The profile above the page that makes it.
    pub(super) fn glass_bio_stage(&mut self, ui: &mut Ui, t: &Theme) {
        let jobs = self.glass.bio.look_behind(&mut self.glass.look.bio, ui.ctx());
        self.studio_send(jobs);
        // (That page has the Discord card itself to look at.)
        if !matches!(self.glass.bio.page, Page::Discord | Page::Live | Page::Boards) {
            // (What is found needs the room more.)
            let high = if matches!(self.glass.bio.page, Page::Music | Page::Pictures) { 170.0 } else { 306.0 };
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
        if matches!(self.glass.bio.page, Page::Me | Page::Discord) && switch(ui, t, "Show this on my Discord profile", desc, &mut shown) {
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
        if page == Page::Pictures {
            self.look_at_pictures();
            self.glass.bio.mine = self.store.me_id().and_then(|me| self.picture_colors(me));
            self.people_found();
        }
        {
            let super::control::ControlCentre { look, bio: desk, studio, .. } = &mut self.glass;
            let bio = &mut look.bio;
            let sight = Sight { senses: Some(&studio.senses), like: like_url(bio, desk.gallery.as_ref().map(|g| g.slot), self.store.me.as_ref()), model: studio.model_on_way(), here: super::eyes::here() };
            match page {
                Page::Me => me_page(ui, t, bio),
                Page::Pictures => {
                    note(ui, t, "Search here, pick a face from your Discord, paste any link (a page's too), or take a file. GIFs and MP4 clips move.");
                    picture_field(ui, t, desk, bio, &sight, Slot::Avatar, "Avatar", &mut asks);
                    place_of(ui, t, &mut bio.avatar_at, !bio.avatar.trim().is_empty(), "avatar");
                    picture_field(ui, t, desk, bio, &sight, Slot::Banner, "Banner", &mut asks);
                    place_of(ui, t, &mut bio.banner_at, !bio.banner.trim().is_empty(), "banner");
                    picture_field(ui, t, desk, bio, &sight, Slot::Background, "Background", &mut asks);
                    place_of(ui, t, &mut bio.background_at, !bio.background.trim().is_empty(), "background");
                }
                Page::Card => card_page(ui, t, bio),
                Page::Bits => bits_page(ui, t, bio, &self.store),
                Page::Boards => boards_page(ui, t, bio, &mut desk.token, desk.sending, &mut asks),
                Page::Frame | Page::Discord | Page::Live => {}
                Page::Badges => badges_page(ui, t, bio, custom.is_empty()),
                Page::Socials => socials_page(ui, t, desk, bio),
                Page::Games => games_page(ui, t, desk, bio, &mut asks),
                Page::Links => links_page(ui, t, desk, bio, &mut asks),
                Page::Music => {
                    music_search(ui, t, desk, bio, &self.audio, &mut asks);
                    field(ui, t, "Song", &mut bio.song, "Song title", 80);
                    field(ui, t, "Artist", &mut bio.artist, "Artist", 80);
                    picture_field(ui, t, desk, bio, &Sight::none(), Slot::Cover, "Cover", &mut asks);
                    picture_field(ui, t, desk, bio, &Sight::none(), Slot::Song, "Song file or link", &mut asks);
                    note(ui, t, "A YouTube or SoundCloud link, or a sound file of yours, plays whole. Of a song from the search half a minute plays; of a Spotify link too, unless you sign in on its player.");
                    amounts(ui, t, &mut [("Volume of the song", &mut bio.volume, 100.0, percent)]);
                    switch(ui, t, "Show the words", "The song's words under it while it plays, line by line with a whole song. From LRCLIB.", &mut bio.lyrics);
                }
                Page::Order => order_page(ui, t, bio),
            }
        }
        if page == Page::Frame {
            self.frame_page(ui, t);
        } else if page == Page::Discord {
            self.card_shape_page(ui, t);
        } else if page == Page::Live {
            self.live_page(ui, t);
        }
        for ask in asks {
            self.bio_ask(ui.ctx(), ask);
        }
        self.bio_file(ui.ctx());
        if self.glass.look.bio != before {
            self.glass.changed = true;
        }
    }

    /// Who is known by now, for a gallery of people that is open: it grows as
    /// servers' lists arrive.
    fn people_found(&mut self) {
        let channel = self.glass.bio.gallery.as_ref().and_then(|g| g.channel);
        let answer = channel.and_then(|c| self.api_take(&format!("{PICS_TAG}{c}")));
        let desk = &mut self.glass.bio;
        let Some(g) = desk.gallery.as_mut().filter(|g| g.people) else { return };
        if channel.is_some() {
            if let Some(answer) = answer {
                (g.waiting, g.since) = (0, Instant::now());
                match answer {
                    Ok(page) => {
                        let (found, oldest) = pictures_in(&page);
                        let suit: Vec<Found> = found.iter().filter(|f| fits(f.size[0] as f32, f.size[1] as f32, g.slot.wide())).cloned().collect();
                        g.add(if suit.len() >= 6 { suit } else { found }.into_iter());
                        g.before = oldest;
                    }
                    Err(e) => g.error = Some(e),
                }
            }
            return;
        }
        if desk.people_at.is_some_and(|at| at.elapsed() < Duration::from_millis(1200)) {
            return;
        }
        desk.people_at = Some(Instant::now());
        let name = g.typed.trim().to_lowercase();
        g.found = if g.slot == Slot::Banner {
            // (Of the profiles opened: a banner isn't told with anything less.)
            let mut seen = std::collections::HashSet::new();
            self.profiles.values().flatten().filter(|p| p.user.username.to_lowercase().contains(&name)).filter_map(|p| p.banner_url()).filter(|url| seen.insert(url.clone())).map(|url| Found { thumb: url.clone(), full: url, size: [0; 2] }).collect()
        } else {
            people_avatars(&self.store, g.guild, &name)
        };
        g.placed = g.found.len();
        desk.guilds = self.store.guild_order.iter().filter_map(|id| Some((*id, self.store.guilds.get(id)?.guild.name.clone()))).collect();
        desk.channels = picture_rooms(&self.store).into_iter().take(60).map(|(id, _, name)| (id, name)).collect();
        // What is sent in the channels goes before the faces of the members.
        let wide = g.slot.wide();
        let first = desk.channels.iter().find(|c| c.1.to_lowercase().contains("banner") == wide || (wide && c.1.contains("بنر"))).or(desk.channels.first()).map(|c| c.0);
        if let Some(id) = first.filter(|_| !std::mem::replace(&mut g.chosen, true)) {
            (g.channel, g.waiting, g.placed) = (Some(id), 1, 0);
            g.found.clear();
            self.bio_ask(&self.ctx.clone(), Ask::Channel(id, None));
        }
        self.ctx.request_repaint_after(Duration::from_millis(1300));
    }

    /// Gives the pictures found, and the one of yours they are to be like, to
    /// the model that sees what is in them.
    fn look_at_pictures(&mut self) {
        if !super::eyes::here() {
            return;
        }
        let Some(g) = self.glass.bio.gallery.as_ref().filter(|g| g.matching && (!g.people || g.channel.is_some())) else { return };
        let Some(like) = like_url(&self.glass.look.bio, Some(g.slot), self.store.me.as_ref()) else { return };
        let all: Vec<String> = std::iter::once(like).chain(g.found[g.placed..].iter().take(LOOKED).map(|f| f.thumb.clone())).collect();
        let desk = &mut self.glass.bio;
        let new: Vec<Job> = all.into_iter().filter(|u| desk.looked.insert(u.clone())).map(|url| Job::Thumb { url, full: String::new() }).collect();
        if !new.is_empty() {
            self.studio_send(new);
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
            Ask::Listen(url) => {
                self.audio.set_apart(&url, self.glass.look.bio.volume / 100.0);
                self.audio_toggle(&url);
            }
            Ask::Channel(channel, before) => {
                let before = before.map_or(String::new(), |b| format!("&before={b}"));
                self.api(&format!("{PICS_TAG}{channel}"), reqwest::Method::GET, format!("/channels/{channel}/messages?limit=100{before}"), None);
            }
            Ask::Keep(slot, url) => {
                let used = format!("{}{}", self.glass.look.to_json(), self.glass.saved_presets);
                self.glass.bio.file = keep_link(ctx, url, used).map(|rx| (slot, rx));
            }
            Ask::Model => {
                self.glass.studio.model_comes();
                self.studio_send(vec![Job::Model]);
            }
            Ask::Again => self.glass.bio.people_at = None,
            Ask::Board(i) => {
                let (Some(b), Some(me)) = (self.glass.look.bio.boards.get(i), self.store.me_id()) else { return };
                let (app, key) = (b.app.trim().to_owned(), self.glass.bio.token.trim().trim_start_matches("Bot ").to_owned());
                let data = board_data(b);
                self.glass.bio.sending = true;
                self.studio_send(vec![Job::Board { app, user: me.0, key, data }]);
            }
            Ask::Discover => {
                self.glass.open = false;
                self.open_discover_for("pfp");
            }
            Ask::Members(guild) => {
                // As when the server is opened: who is in its first channel's list.
                let first = self.store.channels.values().filter(|c| c.guild_id == Some(guild) && c.kind == 0 && !self.store.is_hidden(c)).min_by_key(|c| (c.position, c.id)).map(|c| c.id);
                if let Some(channel) = first {
                    self.backend.send(Command::SubscribeGuild(guild));
                    let windows = self.member_windows.entry(channel).or_insert(1);
                    *windows = (*windows).max(3);
                    self.subscribe_members(channel);
                }
            }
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
    Listen(String),
    Members(Sku),
    /// A channel's messages, before this one.
    Channel(Sku, Option<Sku>),
    /// A picture of a channel, to be this computer's.
    Keep(Slot, String),
    /// The model that sees what is in pictures.
    Model,
    Discover,
    /// One of the widgets, to Discord.
    Board(usize),
    /// People again, at once.
    Again,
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
    if let Some(l) = choice(ui, t, &[(BioLayout::Side, "Picture at the side"), (BioLayout::Middle, "Picture in the middle"), (BioLayout::Open, "No card, all on the background")], bio.layout) {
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
}

/// Your widgets for Discord's Board, and how each gets there.
fn boards_page(ui: &mut Ui, t: &Theme, bio: &mut Bio, token: &mut String, sending: bool, asks: &mut Vec<Ask>) {
    note(ui, t, "Boxes of your own on your profile's Board, as in Discord: a heading, a picture, a text and up to six small ones. Each is an application of yours, so everybody sees it (on a computer or in the browser).");
    boards_ui(ui, bio);
    if Button::primary("Add a box").size(Size::Sm).enabled(bio.boards.len() < Bio::BOARDS).show(ui, t).clicked() {
        bio.boards.push(Board { head: "In My Restless Dreams…".into(), items: vec![BoardItem::default(); 4], ..Board::default() });
    }
    let (mut act, len) = (None, bio.boards.len());
    for (i, b) in bio.boards.iter_mut().enumerate() {
        ui.add_space(8.0);
        ui.push_id(("board", i), |ui| {
            Frame::none().fill(t.bg_hover).rounding(12.0).inner_margin(Margin::same(12.0)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(RichText::new(trf("Box {n}", &[("n", &(i + 1))])).size(14.0).color(t.header_primary));
                    if let Some(m) = tools(ui, t, i, len) {
                        act = Some((i, m));
                    }
                });
                field(ui, t, "Heading (the application's name)", &mut b.head, "e.g. In My Restless Dreams…", 32);
                field(ui, t, "Title", &mut b.title, "e.g. Emberly", 100);
                field(ui, t, "Second line", &mut b.sub, "e.g. dookiegirl · spoopbunni", 100);
                field(ui, t, "Text", &mut b.text, "A few lines about you", 256);
                field(ui, t, "Picture's link (https)", &mut b.picture, "https://…", 500);
                let mut gone = None;
                for (n, item) in b.items.iter_mut().enumerate() {
                    ui.push_id(("item", n), |ui| ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let w = (ui.available_width() - 120.0) / 3.0;
                        short(ui, &mut item.title, "☆ Loves", 60, w);
                        short(ui, &mut item.text, "horror, fashion, anime", 256, w);
                        short(ui, &mut item.icon, "https://… (picture)", 500, w);
                        if icon_button(ui, t, icon::CLOSE, Size::Sm, "Remove").clicked() {
                            gone = Some(n);
                        }
                    }));
                    ui.add_space(6.0);
                }
                if let Some(n) = gone {
                    b.items.remove(n);
                }
                if b.items.len() < Board::ITEMS && Button::secondary("Add a small one").size(Size::Sm).show(ui, t).clicked() {
                    b.items.push(BoardItem::default());
                }
                board_steps(ui, t, i, b, token, sending, asks);
            });
        });
    }
    if let Some((i, m)) = act {
        run(&mut bio.boards, i, m);
    }
}

/// The way onto Discord: once in its Developer Portal, then a press here.
fn board_steps(ui: &mut Ui, t: &Theme, i: usize, b: &mut Board, token: &mut String, sending: bool, asks: &mut Vec<Ask>) {
    subheading(ui, t, "Put it on Discord");
    let app = b.app.trim().to_owned();
    let known = (16..=21).contains(&app.len()) && app.bytes().all(|c| c.is_ascii_digit());
    let step = |ui: &mut Ui, says: &str| {
        ui.add_space(4.0);
        ui.label(RichText::new(tr(says)).size(13.0).color(t.text_normal));
    };
    step(ui, "1. Make an application with the heading as its name, and copy its Application ID here.");
    if Button::secondary("Open the Developer Portal").size(Size::Sm).show(ui, t).clicked() {
        ui.ctx().open_url(egui::OpenUrl::new_tab("https://discord.com/developers/applications"));
    }
    field(ui, t, "Application ID", &mut b.app, "123456789012345678", 21);
    step(ui, "2. There, under Games > Social SDK, agree to the terms; then under Games > Widget choose a layout for the top, the bottom (Stats Grid) and the preview.");
    step(ui, "3. Give each field the type User Data and one of these names. Press one to copy it. Then press Publish.");
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        let small = (1..=b.items.len()).flat_map(|n| [format!("item{n}"), format!("item{n}_text"), format!("item{n}_icon")]);
        for name in ["title", "subtitle", "text", "image"].map(str::to_owned).into_iter().chain(small) {
            if Button::secondary(name.as_str()).size(Size::Sm).show(ui, t).clicked() {
                ui.ctx().copy_text(name);
            }
        }
    });
    step(ui, "4. Under OAuth2 add the redirect https://discord.com and save, then allow your application to write your widget.");
    if Button::secondary("Allow it").size(Size::Sm).enabled(known).show(ui, t).clicked() {
        ui.ctx().open_url(egui::OpenUrl::new_tab(format!("https://discord.com/oauth2/authorize?client_id={app}&response_type=token&redirect_uri=https%3A%2F%2Fdiscord.com&scope=application_identities.write")));
    }
    step(ui, "5. Under Bot press Reset Token and paste the token here. It is used for this alone, isn't kept, and goes nowhere but to Discord. Show it to nobody.");
    ui.add(TextEdit::singleline(token).password(true).hint_text(hint("Bot token")).char_limit(120).margin(vec2(10.0, 7.0)).desired_width(f32::INFINITY));
    ui.add_space(6.0);
    let ready = known && token.trim().len() > 40 && !sending;
    if Button::primary(if sending { "Sending…" } else { "Send it to Discord" }).size(Size::Sm).enabled(ready).show(ui, t).clicked() {
        asks.push(Ask::Board(i));
    }
    step(ui, "6. In Discord open your own profile, press Add Widget, and add it. After that, change what you like here and press Send again.");
    if [&b.picture].into_iter().chain(b.items.iter().map(|x| &x.icon)).any(|p| !p.trim().is_empty() && !p.trim().starts_with("https://")) {
        note(ui, t, "Pictures from your computer aren't seen by others: use a link that starts with https://");
    }
}

/// An activity as it is typed, before everybody sees it.
#[derive(Clone, PartialEq)]
struct Live {
    kind: String,
    title: String,
    line: String,
    picture: String,
    link: String,
    /// How long it has gone on, in hours, as typed.
    hours: String,
}

/// Typed hours as a number, Arabic digits too. (Discord shows no more than it can count.)
fn hours_of(typed: &str) -> f64 {
    let plain: String = typed.trim().chars().map(|c| match c { '٠'..='٩' => char::from(b'0' + (c as u32 - '٠' as u32) as u8), '٫' | ',' => '.', c => c }).collect();
    plain.parse::<f64>().ok().filter(|h| h.is_finite()).unwrap_or(0.0).clamp(0.0, 100_000.0)
}

const KINDS: [(&str, &str); 5] = [("streaming", "Streaming"), ("playing", "Playing"), ("listening", "Listening to"), ("watching", "Watching"), ("competing", "Competing in")];

/// The small boxes: ranks, notes, days… and the clocks.
fn bits_page(ui: &mut Ui, t: &Theme, bio: &mut Bio, store: &crate::store::Store) {
    const KINDS: [(BitKind, &str); 7] = [(BitKind::Rank, "Rank in a game"), (BitKind::Note, "A note"), (BitKind::Countdown, "Days until"), (BitKind::Playing, "What I play now"), (BitKind::Friends, "Friends online"), (BitKind::Servers, "My servers"), (BitKind::Since, "Days on Discord")];
    subheading(ui, t, "Add a box");
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        for (kind, name) in KINDS {
            if Button::secondary(name).size(Size::Sm).enabled(bio.bits.len() < Bio::BITS).show(ui, t).clicked() {
                let (title, text) = if kind == BitKind::Rank { (RANKS[0].0, RANKS[0].1[0].0) } else { ("", "") };
                bio.bits.push(Bit { kind, title: title.to_owned(), text: text.to_owned(), ..Bit::default() });
            }
        }
    });
    ui.add_space(8.0);
    let (mut act, len) = (None, bio.bits.len());
    for (i, bit) in bio.bits.iter_mut().enumerate() {
        ui.push_id(("bit", i), |ui| {
            Frame::none().fill(t.bg_hover).rounding(12.0).inner_margin(Margin::same(12.0)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr(KINDS.iter().find(|k| k.0 == bit.kind).map_or("", |k| k.1))).size(14.0).color(t.header_primary));
                    if let Some(m) = tools(ui, t, i, len) {
                        act = Some((i, m));
                    }
                });
                match bit.kind {
                    BitKind::Rank => rank_fields(ui, t, bit),
                    BitKind::Note => {
                        field(ui, t, "Title", &mut bit.title, "e.g. My mood", 40);
                        field(ui, t, "Text", &mut bit.text, "A short line", 80);
                        field(ui, t, "An emoji or a picture link (optional)", &mut bit.picture, "\u{1f319}", 500);
                    }
                    BitKind::Countdown => {
                        field(ui, t, "Title", &mut bit.title, "e.g. My birthday", 40);
                        field(ui, t, "The day", &mut bit.text, "2027-01-31", 10);
                        field(ui, t, "An emoji or a picture link (optional)", &mut bit.picture, "\u{1f382}", 500);
                    }
                    _ => {}
                }
            });
        });
        ui.add_space(8.0);
    }
    match act {
        Some((i, Move::Up)) => bio.bits.swap(i, i - 1),
        Some((i, Move::Down)) => bio.bits.swap(i, i + 1),
        Some((i, Move::Del)) => drop(bio.bits.remove(i)),
        None => {}
    }
    subheading(ui, t, "Servers");
    note(ui, t, "Up to five of your servers, each on its own banner with how many are online.");
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        for id in &store.guild_order {
            let Some(g) = store.guilds.get(id) else { continue };
            let on = bio.servers.contains(&id.0);
            let b = if on { Button::primary(g.guild.name.as_str()) } else { Button::secondary(g.guild.name.as_str()) };
            if b.size(Size::Sm).enabled(on || bio.servers.len() < Bio::SERVERS).show(ui, t).clicked() {
                if on {
                    bio.servers.retain(|s| *s != id.0);
                } else {
                    bio.servers.push(id.0);
                }
            }
        }
    });
    ui.add_space(8.0);
    switch(ui, t, "Clock", "The time where you are, and in other cities.", &mut bio.clock);
    if bio.clock {
        clocks_page(ui, t, bio);
    }
}

fn rank_fields(ui: &mut Ui, t: &Theme, bit: &mut Bit) {
    ui.add_space(6.0);
    let games: Vec<(usize, &str)> = RANKS.iter().enumerate().map(|(i, g)| (i, g.0)).collect();
    let game = RANKS.iter().position(|g| g.0 == bit.title.trim());
    if let Some(i) = choice(ui, t, &games, game.unwrap_or(usize::MAX)) {
        (bit.title, bit.text) = (RANKS[i].0.to_owned(), RANKS[i].1[0].0.to_owned());
    }
    ui.add_space(8.0);
    if let Some(game) = game {
        let ranks: Vec<(usize, &str)> = RANKS[game].1.iter().enumerate().map(|(i, r)| (i, r.0)).collect();
        let now = rank_of(bit).0;
        let step = step_of(bit);
        if let Some(i) = choice(ui, t, &ranks, now) {
            bit.text = match step.filter(|_| steps(game, i) > 0) {
                Some(s) => format!("{} {}", ranks[i].1, s.min(steps(game, i))),
                None => ranks[i].1.to_owned(),
            };
        }
        let count = steps(game, now);
        if count > 0 {
            ui.add_space(8.0);
            let names: Vec<(u8, String)> = (1..=count).map(|s| (s, s.to_string())).collect();
            let names: Vec<(u8, &str)> = names.iter().map(|(s, n)| (*s, n.as_str())).collect();
            if let Some(s) = choice(ui, t, &names, step.unwrap_or(0)) {
                bit.text = format!("{} {s}", ranks[now].1);
            }
        }
    }
    field(ui, t, "Game", &mut bit.title, "Any game", 40);
    field(ui, t, "Rank", &mut bit.text, "e.g. Diamond 2", 40);
    field(ui, t, "Picture link (optional)", &mut bit.picture, "https://…", 500);
    amounts(ui, t, &mut [("Points in this rank", &mut bit.points, 100.0, percent)]);
}

/// The clocks: their faces and cities.
fn clocks_page(ui: &mut Ui, t: &Theme, bio: &mut Bio) {
    const FACES: [(ClockFace, &str); 4] = [(ClockFace::Hands, "Hands"), (ClockFace::Digits, "Digits"), (ClockFace::Flip, "Flip cards"), (ClockFace::Ring, "Rings")];
    let mut gone = None;
    let several = bio.clocks.len() > 1;
    for (i, look) in bio.clocks.iter_mut().enumerate() {
        ui.push_id(("clock", i), |ui| {
            Frame::none().fill(t.bg_hover).rounding(12.0).inner_margin(Margin::same(12.0)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                if let Some(face) = choice(ui, t, &FACES, look.face) {
                    look.face = face;
                }
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                    for name in std::iter::once("").chain(PLACES.iter().map(|p| p.0)) {
                        let label = if name.is_empty() { "Where I am" } else { name };
                        let button = if look.place == name { Button::primary(label) } else { Button::secondary(label) };
                        if button.size(Size::Sm).show(ui, t).clicked() {
                            look.place = name.to_owned();
                        }
                    }
                    if several && icon_button(ui, t, icon::DELETE, Size::Sm, "Delete").clicked() {
                        gone = Some(i);
                    }
                });
            });
        });
        ui.add_space(8.0);
    }
    if let Some(i) = gone {
        bio.clocks.remove(i);
    }
    if bio.clocks.len() < Bio::CLOCKS && Button::secondary("Add a clock").size(Size::Sm).show(ui, t).clicked() {
        // (Another face and city each time.)
        let n = bio.clocks.len();
        bio.clocks.push(ClockLook { face: FACES[n % 4].0, place: PLACES[n - usize::from(n > 0)].0.to_owned() });
    }
    switch(ui, t, "24 hours", "", &mut bio.clock_24);
    switch(ui, t, "The date too", "", &mut bio.clock_date);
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

const CARD_PARTS: [(CardPart, &str); 16] = [
    (CardPart::Banner, "Banner"),
    (CardPart::Status, "Status"),
    (CardPart::Chips, "Server tag and badges"),
    (CardPart::About, "About"),
    (CardPart::Nitro, "Nitro countdown"),
    (CardPart::Clock, "Clock"),
    (CardPart::Bits, "Boxes"),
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
fn picture_field(ui: &mut Ui, t: &Theme, desk: &mut Desk, bio: &mut Bio, sight: &Sight, slot: Slot, label: &str, asks: &mut Vec<Ask>) {
    let song = slot == Slot::Song;
    // What it is to go with: the profile's other large picture, or your face.
    let near = desk.gallery.as_ref().is_some_and(|g| g.slot == slot).then(|| {
        let others = match slot {
            Slot::Background => [&bio.banner, &bio.avatar],
            Slot::Banner => [&bio.background, &bio.avatar],
            _ => [&bio.background, &bio.banner],
        };
        let url = others.into_iter().map(|u| u.trim()).find(|u| !u.is_empty())?;
        if !desk.colours.contains_key(url) {
            desk.colours.insert(url.to_owned(), colours_of(ui.ctx(), url)?);
        }
        desk.colours.get(url).copied()
    });
    let near = near.flatten().or(desk.mine);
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
                    desk.gallery = (!here).then(|| Gallery::new(slot, moving, false, typed));
                }
            }
            if matches!(slot, Slot::Avatar | Slot::Banner | Slot::Background) {
                let here = open && desk.gallery.as_ref().is_some_and(|g| g.people);
                let b = if here { Button::primary("From Discord") } else { Button::secondary("From Discord") };
                if b.size(Size::Sm).show(ui, t).clicked() {
                    desk.gallery = (!here).then(|| Gallery::new(slot, false, true, String::new()));
                    desk.people_at = None;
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
    let Desk { gallery: open, colours, guilds, channels, people_at, .. } = desk;
    if let Some(g) = open.as_mut().filter(|g| g.slot == slot) {
        let before = (g.guild, g.typed.clone());
        if let Some(found) = gallery(ui, t, g, near, sight, colours, (guilds, channels), asks) {
            if g.channel.is_some() {
                asks.push(Ask::Keep(slot, found));
            } else {
                *value = found;
            }
        }
        if g.people && before != (g.guild, g.typed.clone()) {
            *people_at = None;
        }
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

/// Avatars of people RustCord knows, in `guild` or in all your servers, whose
/// name has `name` in it: those that move first, then the newest.
fn people_avatars(store: &crate::store::Store, guild: Option<Sku>, name: &str) -> Vec<Found> {
    let within: Option<std::collections::HashSet<Sku>> = guild.map(|g| store.members.keys().filter(|k| k.0 == g).map(|k| k.1).collect());
    let named = |u: &User| name.is_empty() || u.username.to_lowercase().contains(name) || u.display_name().to_lowercase().contains(name);
    let mut users: Vec<&User> = store.users.values().filter(|u| !u.bot && u.avatar.is_some() && within.as_ref().is_none_or(|w| w.contains(&u.id)) && named(u)).collect();
    users.sort_by_key(|u| std::cmp::Reverse((u.avatar.as_deref().is_some_and(|a| a.starts_with("a_")), u.id.0)));
    users.truncate(400);
    users.into_iter().map(|u| Found { thumb: u.real_avatar(128), full: u.real_avatar_animated(512), size: [0; 2] }).collect()
}

/// Whether something `w` by `h` is of a wide place's shape, or of a face's.
fn fits(w: f32, h: f32, wide: bool) -> bool {
    let shape = w / h.max(1.0);
    if wide { shape >= 1.25 } else { (0.75..=1.34).contains(&shape) }
}

/// The searches one word becomes, two at a time: Discord's own answer to it is
/// a jumble, so it is asked for what suits the place too.
fn gif_words(words: &str, wide: bool, page: u8) -> Vec<String> {
    let more = if wide { ["aesthetic", "", "background", "scenery", "loop", "anime"] } else { ["pfp", "", "anime pfp", "icon", "aesthetic", "dark"] };
    more.iter().skip(usize::from(page) * 2).take(2).map(|m| format!("{words} {m}").trim().to_owned()).collect()
}

/// The colours of the picture at `url`, once it is here.
fn colours_of(ctx: &egui::Context, url: &str) -> Option<[Rgb; 4]> {
    if !url.starts_with("https://") && !url.starts_with(SCHEME) {
        return None;
    }
    let (uri, _) = texture_of(ctx, url, vec2(160.0, 90.0))?;
    let Ok(egui::load::ImagePoll::Ready { image }) = ctx.try_load_image(&uri, egui::SizeHint::default()) else { return None };
    let [w, h] = image.size;
    const SIDE: usize = 40;
    let few: Vec<u8> = (0..SIDE * SIDE).flat_map(|i| image.pixels[(i / SIDE) * h / SIDE * w + (i % SIDE) * w / SIDE].to_array()).collect();
    Some(crate::palette::scheme(&few, SIDE, SIDE))
}

/// What the model that sees what is in pictures knows of those here.
struct Sight<'a> {
    senses: Option<&'a HashMap<String, Option<Gist>>>,
    /// It is on this computer; or how much of it, while it comes.
    here: bool,
    model: Option<f32>,
    /// The picture of yours that others are to be like.
    like: Option<String>,
}

impl Sight<'_> {
    fn none() -> Self {
        Self { senses: None, here: false, model: None, like: None }
    }
    fn of(&self, url: &str) -> Option<&Gist> {
        self.senses?.get(url)?.as_ref()
    }
    fn mine(&self) -> Option<&Gist> {
        self.of(self.like.as_ref()?)
    }
    /// It is still being looked at.
    fn looking(&self) -> bool {
        self.here && self.like.as_ref().is_some_and(|l| !self.senses.is_some_and(|s| s.contains_key(l)))
    }
    /// Where your picture is, as two searches: an anime with a field under the
    /// sky asks for "anime field" and "anime sky".
    fn scenes(&self) -> Option<[String; 2]> {
        let mine = self.mine()?;
        let drawn = super::eyes::words(mine).iter().any(|w| w.starts_with("anime") || matches!(*w, "manga" | "cartoon" | "chibi" | "digital art"));
        let mut two = super::eyes::scenery(mine).into_iter().map(|w| if drawn { format!("anime {w}") } else { w.to_owned() });
        Some([two.next()?, two.next()?])
    }
}

/// The picture that those for `slot` are to be like: your face for the wide
/// ones, and one of those for your face.
fn like_url(bio: &Bio, slot: Option<Slot>, me: Option<&User>) -> Option<String> {
    let face = Some(bio.avatar.trim().to_owned()).filter(|a| !a.is_empty()).or_else(|| Some(me.filter(|m| m.avatar.is_some())?.real_avatar(256)));
    let url = match slot? {
        Slot::Banner | Slot::Background => face?,
        Slot::Avatar => [&bio.banner, &bio.background].into_iter().map(|u| u.trim().to_owned()).find(|u| !u.is_empty())?,
        _ => return None,
    };
    match person_look::file_of(&url) {
        Some(file) => Some(format!("{}{}", super::net::LOCAL, file.display())),
        None => Some(url),
    }
}

/// The pictures in a page of a channel's messages, and the oldest message of it.
fn pictures_in(page: &Value) -> (Vec<Found>, Option<Sku>) {
    let messages = page.as_array().map(Vec::as_slice).unwrap_or_default();
    (messages.iter().flat_map(pictures_of).collect(), oldest_of(messages))
}

pub(super) fn oldest_of(messages: &[Value]) -> Option<Sku> {
    messages.last().and_then(|m| m["id"].as_str()?.parse().ok()).map(Sku)
}

/// The pictures of a message: those sent in it, and those a bot put in a box.
pub(super) fn pictures_of(message: &Value) -> Vec<Found> {
    let of = |a: &Value, sent: bool| {
        let proxy = a["proxy_url"].as_str()?;
        let url = if sent { a["url"].as_str()? } else { proxy };
        let size = [a["width"].as_u64()? as u32, a["height"].as_u64()? as u32];
        let kind = ending(url);
        let discords = ["https://cdn.discordapp.com/", "https://media.discordapp.net/", "https://images-ext-1.discordapp.net/", "https://images-ext-2.discordapp.net/"].iter().any(|d| url.starts_with(d));
        if !PICTURES.contains(&kind.as_str()) || !discords || size.contains(&0) {
            return None;
        }
        // (One that moves is shown as it is; of the others a small one will do.)
        let k = (480.0 / size[0].max(size[1]) as f32).min(1.0);
        let thumb = if matches!(kind.as_str(), "gif" | "mp4") { proxy.to_owned() } else { format!("{}{}width={}&height={}", proxy.trim_end_matches('&'), if proxy.contains('?') { "&" } else { "?" }, (size[0] as f32 * k) as u32, (size[1] as f32 * k) as u32) };
        Some(Found { thumb, full: url.to_owned(), size })
    };
    let all = |v: &Value, key: &str| v[key].as_array().cloned().unwrap_or_default();
    let mut found: Vec<Found> = all(message, "attachments").iter().filter_map(|a| of(a, true)).collect();
    // (A link straight to a picture has it as its thumbnail.)
    found.extend(all(message, "embeds").iter().filter_map(|e| of(&e["image"], false).or_else(|| of(&e["thumbnail"], false).filter(|_| e["type"] == "image"))));
    // What bots lay out themselves: galleries and pictures, within boxes.
    let mut boxes = all(message, "components");
    while let Some(c) = boxes.pop() {
        found.extend(all(&c, "items").iter().filter_map(|i| of(&i["media"], false)));
        found.extend(of(&c["media"], false));
        boxes.extend(all(&c, "components").into_iter().rev());
        boxes.extend(Some(c["accessory"].clone()).filter(Value::is_object));
    }
    // And what was sent on from elsewhere.
    found.extend(all(message, "message_snapshots").iter().flat_map(|m| pictures_of(&m["message"])));
    found
}

/// A channel's name in plain letters: servers write "\u{1d5fd}\u{1d5f3}\u{1d5fd}", "\u{1d18}\u{a730}\u{1d18}s" or "افتــارات".
fn plain_letters(name: &str) -> String {
    const SMALL: &str = "ᴀʙᴄᴅᴇꜰɢʜɪᴊᴋʟᴍɴᴏᴘǫʀꜱᴛᴜᴠᴡxʏᴢ";
    let letter = |n: u32| char::from(b'a' + (n % 26) as u8);
    name.chars().filter(|c| !matches!(*c, '\u{640}' | '\u{64b}'..='\u{652}' | '\u{300}'..='\u{36f}' | '\u{fe0f}')).flat_map(|c| {
        let n = c as u32;
        let c = match n {
            // (Bold, italic, script… : 13 alphabets, capitals then small ones.)
            0x1d400..=0x1d6a3 => letter((n - 0x1d400) % 52 % 26),
            0x24b6..=0x24e9 => letter((n - 0x24b6) % 26),
            0xff21..=0xff3a => letter(n - 0xff21),
            0xff41..=0xff5a => letter(n - 0xff41),
            0x1f130..=0x1f149 => letter(n - 0x1f130),
            0x1f150..=0x1f169 => letter(n - 0x1f150),
            0x1f170..=0x1f189 => letter(n - 0x1f170),
            _ => match c {
                'أ' | 'إ' | 'آ' => 'ا',
                'ة' => 'ه',
                'ى' => 'ي',
                'ꟻ' => 'f',
                _ => SMALL.chars().position(|s| s == c).map_or(c, |i| letter(i as u32)),
            },
        };
        c.to_lowercase()
    }).collect()
}

/// Whether a channel's name says that people send profile pictures in it.
pub(super) fn is_for_pictures(name: &str) -> bool {
    let name = plain_letters(name);
    ["pfp", "avatar", "icon", "banner", "gif", "wallpaper", "matching", "aesthetic", "anime-pic", "profile", "header", "couple", "افتار", "افاتار", "بنر", "صور", "خلفيات", "رمزيات", "بروفايل", "هيدر", "ثيم", "تطقيم", "طقم", "اطقم"].iter().any(|w| name.contains(w))
        || name.split(|c: char| !c.is_alphanumeric()).any(|w| matches!(w, "pp" | "pps" | "pdp" | "pics" | "icns"))
}

/// Whether a channel's name says that people talk in it, or read.
fn is_for_talk(name: &str) -> bool {
    let name = plain_letters(name);
    ["chat", "rule", "request", "talk", "general", "info", "news", "announce", "bot", "command", "partner", "شات", "قوانين", "طلب", "اعلان", "اوامر", "سوالف", "عام"].iter().any(|w| name.contains(w))
}

/// The channels of your servers that you can see and people send profile
/// pictures in (or posts of such a forum): each with its server, and as
/// "pfp · Server".
pub(super) fn picture_rooms(store: &crate::store::Store) -> Vec<(Sku, Sku, String)> {
    let mut rooms: Vec<_> = store.channels.values().filter(|c| matches!(c.kind, 0 | 5 | 11) && !c.nsfw && !store.is_hidden(c)).filter_map(|c| {
        let (name, guild) = (c.name.as_ref()?, c.guild_id?);
        // (In a category called "Avatars" a channel is just called "Anime".)
        let over = c.parent_id.and_then(|p| store.channels.get(&p));
        let within = over.is_some_and(|p| matches!(p.kind, 4 | 15 | 16) && !p.nsfw && p.name.as_ref().is_some_and(|n| is_for_pictures(n)));
        if !(within && !is_for_talk(name) || is_for_pictures(name) && c.kind != 11) {
            return None;
        }
        Some((c.id, guild, format!("{name} · {}", store.guilds.get(&guild)?.guild.name)))
    }).collect();
    // (Those of whole profiles and faces first, then banners, GIFs and the rest.)
    let kind = |name: &str| {
        let name = plain_letters(name);
        ["profile", "بروفايل", "طقم", "تطقيم", "pfp", "افتار", "avatar", "matching", "icon", "banner", "بنر"].iter().position(|w| name.contains(w)).unwrap_or(20)
    };
    rooms.sort_by(|a, b| kind(&a.2).cmp(&kind(&b.2)).then_with(|| a.2.cmp(&b.2)).then(a.0.cmp(&b.0)));
    rooms
}

/// Takes the picture at `url` to this computer, on a thread: Discord's links
/// to what was sent in a channel end after a day.
fn keep_link(ctx: &egui::Context, url: String, used: String) -> Option<Receiver<Result<String, String>>> {
    let (tx, rx) = std::sync::mpsc::channel();
    let ctx = ctx.clone();
    std::thread::Builder::new()
        .name("rustcord-bio-link".into())
        .spawn(move || {
            let kept = || {
                let bytes = crate::net_images::fetch_uncached(&url, Instant::now() + Duration::from_secs(60), &|| false).ok_or("it couldn't be loaded")?;
                let file = std::env::temp_dir().join(format!("rustcord-bio-{}.{}", std::process::id(), ending(&url)));
                std::fs::write(&file, &bytes).map_err(|e| e.to_string())?;
                let kept = keep_file(&file, &used);
                let _ = std::fs::remove_file(&file);
                kept
            };
            let _ = tx.send(kept());
            ctx.request_repaint();
        })
        .ok()?;
    Some(rx)
}

/// So many pictures at a time are looked at: each takes a core a quarter of a second.
const LOOKED: usize = 48;

impl Gallery {
    fn new(slot: Slot, moving: bool, people: bool, typed: String) -> Self {
        Self { slot, moving, people, guild: None, channel: None, before: None, chosen: false, matching: true, page: 0, gifs: Vec::new(), placed: 0, since: Instant::now(), typed, asked: None, edited: None, found: Vec::new(), waiting: 0, error: None }
    }

    /// More that was found, each picture once.
    fn add(&mut self, more: impl Iterator<Item = Found>) {
        let mut seen: std::collections::HashSet<String> = self.found.iter().map(|f| f.full.clone()).collect();
        self.found.extend(more.filter(|f| seen.insert(f.full.clone())));
    }

    /// `also`: another search that belongs to the same.
    fn ask(&mut self, words: &str, also: Option<&str>, near: Option<[Rgb; 4]>, asks: &mut Vec<Ask>) {
        if self.moving {
            self.gifs = gif_words(words, self.slot.wide(), self.page);
            self.gifs.extend(also.map(|a| gif_words(a, self.slot.wide(), self.page).swap_remove(0)));
            self.waiting = self.gifs.len();
            asks.extend(self.gifs.iter().cloned().map(Ask::Gifs));
        } else {
            let mut jobs = search(words, self.slot.wide(), near.filter(|_| self.matching).map(|c| c[1]), self.page + 1);
            if let Some(url) = also.and_then(|a| studio::wallhaven(a, self.slot.wide(), None, self.page + 1)) {
                jobs.push(Job::Ask { tag: format!("{TAG}wall|{words}"), url, body: Body::None });
            }
            self.waiting = jobs.len();
            asks.push(Ask::Pictures(jobs));
        }
        self.since = Instant::now();
    }

    /// Puts what came last in its order: what is in it like your picture and
    /// its colours near the profile's, or the sharpest first. False while they
    /// are still being looked at.
    fn place(&mut self, ctx: &egui::Context, colours: &mut HashMap<String, [Rgb; 4]>, near: Option<[Rgb; 4]>, sight: &Sight) -> bool {
        if self.placed == self.found.len() {
            return true;
        }
        let new = &mut self.found[self.placed..];
        let mine = sight.mine();
        if self.matching && (near.is_some() || mine.is_some()) {
            let mut left = 0;
            for f in new.iter().filter(|_| near.is_some()) {
                if !colours.contains_key(&f.thumb) {
                    match colours_of(ctx, &f.thumb) {
                        Some(c) => drop(colours.insert(f.thumb.clone(), c)),
                        None => left += 1,
                    }
                }
            }
            let unseen = if mine.is_some() { new.iter().take(LOOKED).filter(|f| !sight.senses.is_some_and(|s| s.contains_key(&f.thumb))).count() } else { 0 };
            // (Not for ever: one that never comes goes last.)
            if (left > 0 && self.since.elapsed() < Duration::from_secs(4)) || (unseen > 0 && self.since.elapsed() < Duration::from_secs(15)) {
                ctx.request_repaint_after(Duration::from_millis(60));
                return false;
            }
            let far = |f: &Found| {
                let colour = near.map_or(0.0, |near| colours.get(&f.thumb).map_or(1e3, |c| crate::palette::apart(near, *c)));
                // (What is in it goes before its colours.)
                let sense = mine.map_or(0.0, |mine| sight.of(&f.thumb).map_or(1e3, |s| 4.0 * f64::from(1.0 - super::eyes::alike(mine, s))));
                colour + sense
            };
            new.sort_by(|a, b| far(a).total_cmp(&far(b)));
        } else {
            new.sort_by_key(|f| std::cmp::Reverse(f.size[1] / 700));
        }
        self.placed = self.found.len();
        true
    }
}

fn r_id(ui: &Ui, url: &str) -> Id {
    ui.id().with(("hear", url))
}

/// A song search: type a name, pick the track; its cover, title, artist and a
/// 30-second clip fill the music fields.
fn music_search(ui: &mut Ui, t: &Theme, desk: &mut Desk, bio: &mut Bio, audio: &crate::audio::AudioPlayer, asks: &mut Vec<Ask>) {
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
            if plays_here(&song.preview) {
                let hear = ui.interact(art, r_id(ui, &song.preview), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                let playing = audio.state(&song.preview).playing;
                plain(ui, art, 6.0, Color32::from_black_alpha(if hear.hovered() || playing { 150 } else { 80 }));
                ui.painter().text(art.center(), Align2::CENTER_CENTER, if playing { icon::PAUSE } else { icon::PLAY }, icon_font(16.0), Color32::WHITE);
                if hear.on_hover_text(tr("Listen")).clicked() {
                    asks.push(Ask::Listen(song.preview.clone()));
                }
            }
            let x = art.right() + 10.0;
            // (A page's song can't be played here: only its site may.)
            let (glyph, says) = if plays_here(&song.preview) { (icon::PLAY, "Plays here") } else if player_of(&song.preview).is_some() { (icon::PLAY, "Plays whole") } else { (icon::LINK, "Opens in your browser") };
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
#[allow(clippy::too_many_arguments)]
fn gallery(ui: &mut Ui, t: &Theme, g: &mut Gallery, near: Option<[Rgb; 4]>, sight: &Sight, colours: &mut HashMap<String, [Rgb; 4]>, (guilds, channels): (&[(Sku, String)], &[(Sku, String)]), asks: &mut Vec<Ask>) -> Option<String> {
    let mut picked = None;
    let first = g.placed == 0 && (!g.people || g.channel.is_some());
    ui.add_space(6.0);
    let shown = Frame::none().fill(t.bg_hover).rounding(12.0).inner_margin(Margin::same(12.0)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        if g.people {
            note(ui, t, match g.slot {
                _ if g.channel.is_some() => "Pictures sent in this channel.",
                Slot::Avatar => "Faces of people in your servers. Press a server for more of its members, or a channel where people send pictures.",
                _ => "Banners of the profiles you have opened, or press a channel where people send pictures.",
            });
            ui.add_space(4.0);
        }
        let says = if g.people { "Search a name" } else { "Search" };
        if g.channel.is_none() && ui.add(TextEdit::singleline(&mut g.typed).hint_text(hint(says)).char_limit(60).margin(vec2(10.0, 7.0)).desired_width(f32::INFINITY)).changed() {
            g.edited = Some(Instant::now());
        }
        ui.add_space(6.0);
        let chips: &[&str] = if g.people { &[] } else if g.slot == Slot::Banner { &BANNER_WORDS } else { &WORDS };
        egui::ScrollArea::vertical().id_salt("bio_chips").max_height(if g.people { 116.0 } else { 76.0 }).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                for w in chips {
                    if Button::secondary(*w).size(Size::Sm).show(ui, t).clicked() {
                        g.typed = w.to_lowercase();
                        g.edited = None;
                    }
                }
                if !g.people {
                    return;
                }
                let servers = guilds.iter().filter(|_| g.slot == Slot::Avatar).map(|(id, name)| (Some(*id), name.as_str()));
                for (id, name) in std::iter::once((None, tr(if g.slot == Slot::Avatar { "Members of my servers" } else { "Profiles I opened" }))).chain(servers) {
                    let on = g.channel.is_none() && g.guild == id;
                    if if on { Button::primary(name) } else { Button::secondary(name) }.size(Size::Sm).show(ui, t).clicked() {
                        (g.guild, g.channel, g.edited, g.error) = (id, None, None, None);
                        asks.extend(id.map(Ask::Members));
                        asks.push(Ask::Again);
                    }
                }
                for (id, name) in channels {
                    let name = format!("# {name}");
                    if if g.channel == Some(*id) { Button::primary(&name) } else { Button::secondary(&name) }.size(Size::Sm).show(ui, t).clicked() && g.channel != Some(*id) {
                        (g.channel, g.before, g.error, g.waiting, g.placed) = (Some(*id), None, None, 1, 0);
                        g.found.clear();
                        asks.push(Ask::Channel(*id, None));
                    }
                }
                if Button::secondary("Find picture servers").size(Size::Sm).show(ui, t).clicked() {
                    asks.push(Ask::Discover);
                }
            });
        });
        ui.add_space(6.0);
        let web = !g.people;
        let sorted = web || g.channel.is_some();
        if sorted && (near.is_some() || sight.like.is_some()) && switch(ui, t, "Match my profile", "What is in your picture and its colours decide what comes first: a field under the sky brings fields and skies.", &mut g.matching) {
            (g.asked, g.placed) = (None, 0);
        }
        if sorted && g.matching && !sight.here && sight.like.is_some() {
            if let Some(part) = sight.model {
                ui.add(egui::ProgressBar::new(part).desired_width(ui.available_width().min(420.0)).fill(t.accent));
                note(ui, t, "Downloading the picture model…");
            } else if Button::primary("Understand what is in my picture (89 MB, once)").size(Size::Sm).show(ui, t).clicked() {
                asks.push(Ask::Model);
            }
        }
        let scenes = sight.scenes().filter(|_| web && g.matching && g.slot.wide() && g.typed.trim().is_empty());
        if let Some([a, b]) = &scenes {
            note(ui, t, &trf("In your picture: {words}", &[("words", &format!("{a}, {b}"))]));
        }
        ui.add_space(6.0);
        if let Some(since) = g.edited {
            if since.elapsed() < Duration::from_millis(400) {
                ui.ctx().request_repaint_after(Duration::from_millis(100));
            } else {
                g.edited = None;
            }
        }
        let words = Some(g.typed.trim().to_lowercase()).filter(|w| !w.is_empty()).or_else(|| Some(scenes.as_ref()?[0].clone())).unwrap_or_else(|| "aesthetic".into());
        let also = scenes.as_ref().map(|s| s[1].as_str());
        // (The profile's own colours are known a moment after it opens: they are asked for too.)
        let wait = web && g.asked.is_none() && g.matching && ((near.is_none() && g.since.elapsed() < Duration::from_millis(1500)) || (sight.looking() && g.since.elapsed() < Duration::from_secs(8)));
        if wait {
            ui.ctx().request_repaint_after(Duration::from_millis(60));
        }
        if web && !wait && g.edited.is_none() && g.asked != Some((g.moving, words.clone())) {
            g.asked = Some((g.moving, words.clone()));
            (g.found, g.error, g.page, g.placed) = (Vec::new(), None, 0, 0);
            g.ask(&words, also, near, asks);
        }
        if g.found.is_empty() {
            match &g.error {
                _ if wait || g.waiting > 0 => note(ui, t, "Searching…"),
                Some(e) => drop(ui.label(RichText::new(tr(e)).size(12.5).color(t.danger))),
                None if g.channel.is_some() => note(ui, t, "No pictures in its last messages."),
                None if g.people => note(ui, t, "Nobody known yet. Press a server, or open one."),
                None => note(ui, t, "Nothing found. Try another word."),
            }
            return;
        }
        let ready = g.waiting == 0 && g.place(ui.ctx(), colours, near, sight);
        if !ready && g.placed == 0 {
            note(ui, t, "Looking at the pictures…");
            return;
        }
        let wide = g.slot.wide();
        egui::ScrollArea::vertical().id_salt(("bio_gallery", g.slot, g.moving)).max_height(340.0).min_scrolled_height(340.0).show(ui, |ui| {
            ui.set_width(ui.available_width() - 8.0);
            let in_row = (ui.available_width() / if wide { 215.0 } else { 104.0 }).floor().max(1.0);
            let across = (ui.available_width() - 8.0 * (in_row - 1.0)) / in_row - 0.5;
            let size = vec2(across, if wide { across * 9.0 / 16.0 } else { across });
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                for f in &g.found[..g.placed] {
                    let (r, hit) = ui.allocate_exact_size(size, Sense::click());
                    if !ui.is_rect_visible(r) {
                        continue;
                    }
                    let over = ui.ctx().animate_bool_with_time(hit.id, hit.hovered(), 0.12);
                    let at = r.expand(2.0 * over);
                    ui.painter().rect_filled(at, 10.0, white(14));
                    // (A GIF moves here as it will on the card; a face under the pointer.)
                    let shows = if g.moving || (g.people && hit.hovered()) { &f.full } else { &f.thumb };
                    if !media(ui, at, Rounding::same(10.0), shows, Bio::MIDDLE, false) && shows != &f.thumb {
                        media(ui, at, Rounding::same(10.0), &f.thumb, Bio::MIDDLE, false);
                    }
                    if !g.moving && f.size[1] >= 1080 {
                        let tag = Rect::from_min_size(at.min + vec2(6.0, 6.0), vec2(24.0, 15.0));
                        plain(ui, tag, 4.0, Color32::from_black_alpha(170));
                        ui.painter().text(tag.center(), Align2::CENTER_CENTER, if f.size[1] >= 2000 { "4K" } else { "HD" }, bold_font(9.5), Color32::WHITE);
                    }
                    ui.painter().rect_stroke(at, 10.0, Stroke::new(2.0 * over, t.accent));
                    if hit.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        picked = Some(f.full.clone());
                    }
                }
            });
            // (GIF searches run out of what to add to the word.)
            let more = if web { !g.moving || g.page < 2 } else { g.channel.is_some() && g.before.is_some() };
            if more {
                ui.add_space(8.0);
                if Button::secondary(if ready { "More" } else { "Searching…" }).size(Size::Sm).enabled(ready).show(ui, t).clicked() {
                    if let Some(channel) = g.channel {
                        g.waiting = 1;
                        asks.push(Ask::Channel(channel, g.before));
                    } else {
                        g.page += 1;
                        g.ask(&words, also, near, asks);
                    }
                }
            }
        });
    });
    if first && g.placed > 0 {
        // (What was found is under the page's foot.)
        ui.scroll_to_rect(shown.response.rect, Some(egui::Align::Min));
    }
    picked
}

/// The questions to the picture services: `wide` pictures, or ones for a face,
/// those of `colour` first where they can be asked for by it.
fn search(words: &str, wide: bool, colour: Option<Rgb>, page: u8) -> Vec<Job> {
    let ask = |from: &str, url: Option<String>| url.map(|url| Job::Ask { tag: format!("{TAG}{from}|{words}"), url, body: Body::None });
    let near = colour.and_then(|c| ask("wall", studio::wallhaven(words, wide, Some(c), page)));
    let wall = ask("wall", studio::wallhaven(words, wide, None, page));
    let other = if !wide { ask("anime", studio::safebooru(&words.replace(' ', "_"), page)) } else if page == 1 { ask("open", studio::openverse(words, true)) } else { None };
    near.into_iter().chain(wall).chain(other).collect()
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
            picture_field(ui, t, desk, bio, &Sight::none(), Slot::Game(i), "Picture", asks);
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
            picture_field(ui, t, desk, bio, &Sight::none(), Slot::Work(i), "Picture", asks);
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
    fn a_channels_pictures_are_those_sent_in_it() {
        let sent = |name: &str, w: u32| serde_json::json!({ "url": format!("https://cdn.discordapp.com/attachments/1/2/{name}?ex=1&hm=2&"), "proxy_url": format!("https://media.discordapp.net/attachments/1/2/{name}?ex=1&hm=2&"), "width": w, "height": 500 });
        let page = serde_json::json!([{ "id": "30", "attachments": [sent("a.png", 1000), sent("b.zip", 0)] }, { "id": "20", "attachments": [] }, { "id": "10", "attachments": [sent("c.gif", 500), { "url": "https://elsewhere.example/x.png", "proxy_url": "", "width": 5, "height": 5 }] }]);
        let (found, oldest) = pictures_in(&page);
        assert_eq!(oldest, Some(Sku(10)));
        assert_eq!(found.iter().map(|f| f.thumb.as_str()).collect::<Vec<_>>(), ["https://media.discordapp.net/attachments/1/2/a.png?ex=1&hm=2&width=480&height=240", "https://media.discordapp.net/attachments/1/2/c.gif?ex=1&hm=2&"]);
        for name in ["\u{1d5fd}\u{1d5f3}\u{1d5fd}s", "\u{1d18}\u{a730}\u{1d18}", "افتــارات", "أفتارات-بنات", "pp", "Ⓟⓕⓟ", "🅑🅐🅝🅝🅔🅡"] {
            assert!(is_for_pictures(name), "{name}: {}", plain_letters(name));
        }
        assert!(!is_for_pictures("happy-hour") && is_for_talk("𝗰𝗵𝗮𝘁"));
        assert!(is_for_pictures("🖼・matching-PFPs") && is_for_pictures("افتارات-انمي") && !is_for_pictures("general"));
    }

    #[test]
    fn a_widget_is_sent_by_the_names_its_editor_was_told() {
        let b = Board { title: " Emberly ".into(), text: "x".repeat(400), picture: "look:mine.png".into(), items: vec![BoardItem { title: "Loves".into(), text: String::new(), icon: "https://i.imgur.com/a.png".into() }], ..Board::default() };
        let v = board_data(&b);
        let of = |name: &str| v["data"]["dynamic"].as_array().unwrap().iter().find(|f| f["name"] == name).cloned();
        assert_eq!(of("title").unwrap()["value"], "Emberly");
        assert_eq!(of("text").unwrap()["value"].as_str().unwrap().len(), 256);
        assert_eq!(of("item1_icon").unwrap(), serde_json::json!({ "type": 3, "name": "item1_icon", "value": { "url": "https://i.imgur.com/a.png" } }));
        assert!(of("image").is_none() && of("item1_text").unwrap()["value"] == " ");
        // (No more than Discord takes.)
        let full = board_data(&Board { items: vec![BoardItem { icon: "https://a.b/c.png".into(), ..BoardItem::default() }; Board::ITEMS], picture: "https://a.b/c.png".into(), ..b });
        assert!(full["data"]["dynamic"].as_array().unwrap().len() <= 30);
    }

    #[test]
    fn hours_are_read_as_people_type_them() {
        assert_eq!(["5", " 2.5 ", "٢٤", "١٫٥", "", "-3", "NaN", "many"].map(hours_of), [5.0, 2.5, 24.0, 1.5, 0.0, 0.0, 0.0, 0.0]);
    }

    #[test]
    fn a_rank_has_the_games_own_picture() {
        let art = |title: &str, text: &str| rank_art(&Bit { title: title.into(), text: text.into(), ..Bit::default() }).map(|a| a.0.rsplit('/').take(2).collect::<Vec<_>>().join(" "));
        let some = |s: &str| Some(s.to_owned());
        assert_eq!(art("VALORANT", "Iron 1"), some("largeicon.png 3"));
        assert_eq!(art("VALORANT", "Immortal 2"), some("largeicon.png 25"));
        assert_eq!(art("VALORANT", "Radiant"), some("largeicon.png 27"));
        assert_eq!(art("Rocket League", "Grand Champion 3"), some("s4-21.png ranks"));
        assert_eq!(art("Rocket League", "Supersonic Legend"), some("s4-22.png ranks"));
        assert_eq!(art("League of Legends", "Grandmaster"), some("emblem-grandmaster.png ranked-emblem"));
        assert_eq!((art("Apex Legends", "Predator"), art("Apex Legends", "Gold 4")), (some("apexpredator1.png ranks"), some("gold4.png ranks")));
        assert_eq!((art("CS2", "5,000 - 9,999"), art("Any", "Gold 1")), (None, None));
    }

    #[test]
    fn pictures_in_a_bots_boxes_and_forwards_are_found() {
        let pic = |n: &str| serde_json::json!({ "url": format!("https://x.org/{n}.png"), "proxy_url": format!("https://images-ext-1.discordapp.net/external/{n}.png"), "width": 400, "height": 400 });
        let m = serde_json::json!({
            "components": [{ "type": 17, "components": [{ "type": 12, "items": [{ "media": pic("a") }, { "media": pic("b") }] }, { "type": 9, "components": [{ "type": 10, "content": "x" }], "accessory": { "type": 11, "media": pic("c") } }] }],
            "message_snapshots": [{ "message": { "embeds": [{ "type": "rich", "image": pic("d"), "thumbnail": pic("no") }, { "type": "image", "thumbnail": pic("e") }, { "type": "rich", "thumbnail": pic("no") }] } }],
        });
        let names: Vec<String> = pictures_of(&m).iter().map(|f| f.full.rsplit('/').next().unwrap().to_owned()).collect();
        assert_eq!(names, ["a.png", "b.png", "c.png", "d.png", "e.png"]);
    }

    #[test]
    fn a_link_opens_its_sites_own_player() {
        let src = |link: &str| player_of(link).map(|p| p.0);
        for link in ["https://www.youtube.com/watch?v=abcdefghijk&list=x", "https://youtu.be/abcdefghijk?si=1", "https://music.youtube.com/watch?v=abcdefghijk", "https://www.youtube.com/shorts/abcdefghijk"] {
            assert_eq!(src(link).as_deref(), Some("https://www.youtube.com/embed/abcdefghijk?autoplay=1&auto_play=1"), "{link}");
        }
        assert!(src("https://open.spotify.com/intl-ar/track/abc123?si=1").unwrap().starts_with("https://open.spotify.com/embed/track/abc123"));
        assert!(src("https://soundcloud.com/who/song").unwrap().starts_with("https://w.soundcloud.com/player/?url=https%3A%2F%2Fsoundcloud.com%2Fwho%2Fsong"));
        for link in ["https://www.youtube.com/playlist?list=x", "https://youtube.com.evil.example/watch?v=abcdefghijk", "https://a.b/c.mp3", "look:x.mp3", ""] {
            assert_eq!(src(link), None, "{link}");
        }
        // A video's channel is not who sings: the name says that itself.
        let bio = Bio { song: "Who - Name (Official Video)".into(), artist: "Some Label".into(), ..Bio::default() };
        assert_eq!(song_words(&bio), "Who Name");
    }

    #[test]
    fn a_songs_words_are_timed_only_for_the_whole_song() {
        let found = serde_json::json!([{ "trackName": "Other", "duration": 91.0, "plainLyrics": "no" }, { "trackName": "Name (feat. X)", "artistName": "Who", "duration": 90.0, "syncedLyrics": "[ar: x]\n[00:10.50] two\n[00:01.00][00:20.00] one\n", "plainLyrics": "one\ntwo" }]);
        let of = |secs: u64| words_in(&found, "Name Who", Some(Duration::from_secs(secs))).unwrap();
        assert_eq!(of(91).lines, [(1.0, "one".to_owned()), (10.5, "two".to_owned()), (20.0, "one".to_owned())]);
        assert!(of(91).timed && !of(30).timed && !of(200).timed);
        assert_eq!(of(30).lines.len(), 2);
        assert!(words_in(&serde_json::json!([]), "k", None).is_none());
        assert!(words_in(&found, "Something else", None).is_none());
        assert_eq!((same_song("Who - Name (Official Video) WhoVEVO", "Name", "Who"), same_song("Name Me", "Name", "Who"), same_song("Name", "Names", "")), (2, 1, 0));
        // Only a clip of this very song is played for a page of it.
        let mut bio = Bio { song: "Name".into(), artist: "Who".into(), music: "https://youtu.be/x".into(), clip: "https://a.b/c.m4a".into(), clip_of: "Name Who".into(), ..Bio::default() };
        assert_eq!(playable(&bio), "https://a.b/c.m4a");
        assert_eq!(song_words(&bio), "Name Who");
        bio.song = "Other".into();
        assert_eq!(playable(&bio), "https://youtu.be/x");
    }

    #[test]
    fn boxes_say_what_they_are_of() {
        let day = |s: &str| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap();
        assert_eq!((days_until("2027-01-31", day("2027-01-01")), days_until("2027-01-01", day("2027-01-01")), days_until("2026-12-30", day("2027-01-01"))), ("in 30 days".into(), "Today!".into(), "2 days ago".into()));
        assert!(days_until("soon", day("2027-01-01")).contains("2027-01-31"));
        let rank = |title: &str, text: &str| rank_of(&Bit { title: title.into(), text: text.into(), ..Bit::default() }).0;
        assert_eq!((rank("VALORANT", "Immortal 2"), rank("Rocket League", "Grand Champion 1"), rank("League of Legends", "Grandmaster"), rank("Any", "Plastic")), (7, 6, 8, 0));
    }

    #[test]
    fn a_city_keeps_its_summer_time() {
        let utc = |s: &str| chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap();
        let is = |place: &str, at: &str| time_in(place, utc(at)).unwrap().format("%m-%d %H:%M").to_string();
        assert_eq!((is("Riyadh", "2026-07-01 22:30"), is("Riyadh", "2026-12-30 12:00")), ("07-02 01:30".into(), "12-30 15:00".into()));
        // (29 March and 25 October 2026; 8 March and 1 November 2026.)
        assert_eq!((is("London", "2026-03-29 00:59"), is("London", "2026-03-29 01:00"), is("Paris", "2026-10-25 01:00")), ("03-29 00:59".into(), "03-29 02:00".into(), "10-25 02:00".into()));
        assert_eq!((is("New York", "2026-03-08 06:59"), is("New York", "2026-03-08 07:00")), ("03-08 01:59".into(), "03-08 03:00".into()));
        assert_eq!((is("New York", "2026-11-01 05:59"), is("New York", "2026-11-01 06:00")), ("11-01 01:59".into(), "11-01 01:00".into()));
        assert!(time_in("", utc("2026-01-01 00:00")).is_none(), "here");
    }

    #[test]
    fn gifs_that_are_found_suit_their_place() {
        assert_eq!(gif_words("kaneki", true, 0), ["kaneki aesthetic", "kaneki"]);
        assert_eq!(gif_words("kaneki", false, 1), ["kaneki anime pfp", "kaneki icon"]);
        let mut desk = Desk { gallery: Some(Gallery::new(Slot::Background, true, false, String::new())), ..Desk::default() };
        desk.gallery.as_mut().unwrap().ask("rain", None, None, &mut Vec::new());
        let gif = |i: usize, w: f32, h: f32| Gif { src: format!("https://g/{i}.mp4"), width: w, height: h, ..Gif::default() };
        let list: Vec<Gif> = (0..8).map(|i| gif(i, 498.0, 280.0)).chain((8..12).map(|i| gif(i, 200.0, 400.0))).collect();
        for q in ["rain aesthetic", "rain", "something else"] {
            desk.gifs(&Some(q.into()), &Ok(list.clone()));
        }
        let g = desk.gallery.as_mut().unwrap();
        assert_eq!((g.found.len(), g.waiting), (8, 0), "the wide ones, each once");
        g.matching = false;
        assert!(g.place(&egui::Context::default(), &mut HashMap::new(), None, &Sight::none()) && g.placed == 8);
        // Matched to the profile: the ones nearest to its colours come first.
        let (blue, red) = ([[20, 40, 160]; 4], [[170, 20, 20]; 4]);
        let mut colours: HashMap<String, [Rgb; 4]> = g.found.iter().enumerate().map(|(i, f)| (f.thumb.clone(), if i % 2 == 0 { red } else { blue })).collect();
        (g.matching, g.placed) = (true, 0);
        assert!(g.place(&egui::Context::default(), &mut colours, Some(blue), &Sight::none()));
        // What is in them counts too: the one like the picture of yours is before others as blue.
        let mut senses: HashMap<String, Option<Gist>> = g.found.iter().map(|f| (f.thumb.clone(), Some(vec![0.0, 1.0].into()))).collect();
        let like = g.found.iter().filter(|f| colours[&f.thumb] == blue).last().unwrap().thumb.clone();
        senses.insert(like.clone(), Some(vec![1.0, 0.0].into()));
        senses.insert("mine".into(), Some(vec![1.0, 0.0].into()));
        g.placed = 0;
        assert!(g.place(&egui::Context::default(), &mut colours, Some(blue), &Sight { senses: Some(&senses), here: true, model: None, like: Some("mine".into()) }));
        assert_eq!(g.found[0].thumb, like);
        assert!(g.found[..4].iter().all(|f| colours[&f.thumb] == blue) && g.found[4..].iter().all(|f| colours[&f.thumb] == red));
    }

    #[test]
    fn the_shapes_to_start_from_are_within_limits() {
        for (name, card) in card_shapes() {
            let kept = model::Look { bio: Bio { card: card.clone(), ..Bio::default() }, ..model::Look::default() };
            assert_eq!(model::Look::from_json(&kept.to_json()).bio.card, card, "{name}");
        }
    }

    #[test]
    fn a_silent_song_shows_no_bars_and_a_loud_one_full_ones() {
        assert_eq!((heard(0.0, 6.0), heard(0.9, 6.0)), (0.0, 1.0));
        assert!(heard(0.02, 2.6) > 0.2, "quiet notes are still seen");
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
