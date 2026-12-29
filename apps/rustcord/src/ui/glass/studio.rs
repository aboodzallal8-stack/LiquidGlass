//! Smart Profile Studio: finds pictures for a profile, by name or by a picture
//! of yours, and makes sets of them that belong together: an avatar, a banner,
//! and colours for all of RustCord.
//!
//! A set is never put together by chance. The banner is the show's the character
//! is from, where its colours go with the picture's; else it is made of the
//! picture itself, which always does. The pictures stay where they are: a set
//! keeps their addresses and where they come from. The sources are public ones
//! that need no account (AniList for characters and shows, Openverse for
//! photographs, trace.moe for "which anime is this"), and Pinterest's own
//! website in a page (`pins.rs`).

use super::model::{self, hsl, Rgb};
use super::net::{self, Answer, Body, Job, Thumb};
use super::pins::{self, Pins};
use super::control::dress;
use super::picker::Ask;
use super::{rgb, shelf};
use crate::app::RustCord;
use crate::backend::Command;
use crate::i18n::{tr, trf};
use crate::style::{bold_font, icon, icon_font, medium, Theme};
use crate::ui::button::{Button, Size};
use super::control::subheading;
use crate::ui::settings::note;
use eframe::egui::{self, pos2, vec2, Align2, Color32, CursorIcon, FontId, Frame, Id, Key, Margin, Rect, RichText, Sense, Stroke, TextEdit, Ui};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

/// A picture on the web.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pic {
    /// A small one to show, and the picture itself.
    pub thumb: String,
    pub full: String,
    /// The page it is from, and whose it is.
    pub page: String,
    pub credit: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Set {
    pub name: String,
    pub avatar: Option<Pic>,
    pub banner: Option<Pic>,
    /// What it is like, for "Recommended for you".
    pub tags: Vec<String>,
    /// The banner was picked by hand: it stays, whatever its colours.
    pub chosen: bool,
    /// Other banners of the same shows.
    #[serde(skip)]
    pub(super) options: Vec<Pic>,
}

impl Set {
    pub fn same(&self, other: &Set) -> bool {
        let of = |p: &Option<Pic>| p.as_ref().map(|p| p.full.clone());
        of(&self.avatar) == of(&other.avatar) && of(&self.banner) == of(&other.banner)
    }

    fn pics(&self) -> impl Iterator<Item = &Pic> {
        self.avatar.iter().chain(&self.banner)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum View {
    #[default]
    Found,
    Favourites,
    Seen,
}

/// A picture's own colours (see [`crate::palette::scheme`]).
type Scheme = [Rgb; 4];

/// Two pictures with colours nearer than this look made for each other (see
/// [`crate::palette::apart`]).
const FITS: f64 = 0.45;

/// A picture of yours to search with.
struct Mine {
    texture: egui::TextureHandle,
    size: [u32; 2],
    colours: Scheme,
    /// A banner made of it.
    made: egui::TextureHandle,
    /// What it is like, as words to search for.
    words: Vec<&'static str>,
    /// As it is sent, if "Which anime is this?" is asked: a small JPEG.
    jpeg: std::sync::Arc<[u8]>,
    file: Vec<u8>,
}

/// What a card's picture has come to.
enum Shown {
    Coming,
    Here { texture: egui::TextureHandle, size: [u32; 2], colours: Scheme, made: egui::TextureHandle },
    Gone(String),
}

#[derive(Default)]
pub struct Studio {
    typed: String,
    /// What the list is of.
    title: String,
    view: View,
    found: Vec<Set>,
    /// The list is to be in the order of how near its colours are to these.
    near: Option<Scheme>,
    /// The search the answers belong to, and what it still waits for.
    turn: u64,
    waiting: HashSet<String>,
    errors: Vec<String>,
    /// The list was put in the order of `near`.
    settled: bool,
    /// Photographs were asked for too, because nobody is called that.
    photos: bool,
    /// Pinterest, in a page.
    pub(super) pins: Pins,
    pictures: HashMap<String, Shown>,
    /// Answers of the last minutes: the same search isn't sent twice.
    answers: HashMap<String, (Instant, Value)>,
    open: Option<Set>,
    mine: Option<Mine>,
    /// The address of a picture that is to become `mine`.
    link: Option<String>,
    /// Pictures on their way to the profile editor: which, and those here.
    using: Option<(Set, HashMap<String, Result<Vec<u8>, String>>)>,
    started: bool,
}

const KEEP_ANSWERS: Duration = Duration::from_secs(600);
/// Pictures kept in memory: a few pages of results.
const MOST_PICTURES: usize = 160;

/// What AniList is asked for.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Want<'a> {
    Named(&'a str),
    /// What is watched most now.
    Trending,
    /// The best liked characters, 50 at a time.
    Loved(u8),
    /// Shows about something, by AniList's genres or tags.
    Genre(&'a str),
    Tag(&'a str),
    /// The best known shows, for their banners.
    Banners(u8),
}

/// Ready searches. A colour: the best liked characters in it.
enum Shelf {
    Ask(Want<'static>),
    Colour(Rgb),
}

const SHELVES: [(&str, Shelf); 16] = [
    ("Trending", Shelf::Ask(Want::Trending)),
    ("Most loved", Shelf::Ask(Want::Loved(1))),
    ("Dark", Shelf::Ask(Want::Genre("Horror"))),
    ("Gaming", Shelf::Ask(Want::Tag("Video Games"))),
    ("Romance", Shelf::Ask(Want::Genre("Romance"))),
    ("Swords", Shelf::Ask(Want::Tag("Swordplay"))),
    ("Space", Shelf::Ask(Want::Tag("Space"))),
    ("Demons", Shelf::Ask(Want::Tag("Demons"))),
    ("Cars", Shelf::Ask(Want::Tag("Cars"))),
    ("Football", Shelf::Ask(Want::Tag("Football"))),
    ("Red", Shelf::Colour([215, 35, 45])),
    ("Blue", Shelf::Colour([50, 100, 225])),
    ("Purple", Shelf::Colour([140, 70, 215])),
    ("Green", Shelf::Colour([50, 165, 85])),
    ("Pink", Shelf::Colour([240, 130, 180])),
    ("Black and white", Shelf::Colour([128, 128, 130])),
];

/// The words [`words`] has.
#[cfg(test)]
const WORDS: [&str; 14] = ["dark", "light", "aesthetic", "black and white", "red", "orange", "yellow", "green", "teal", "blue", "purple", "pink", "neon", "illustration"];

#[cfg(test)]
pub fn names() -> impl Iterator<Item = &'static str> {
    SHELVES.into_iter().map(|s| s.0).chain(WORDS)
}

// ---- what the services say -------------------------------------------------

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_owned()
}

fn https(v: &Value) -> Option<String> {
    v.as_str().filter(|s| s.starts_with("https://")).map(str::to_owned)
}

const MEDIA: &str = "title{romaji english} bannerImage coverImage{extraLarge large} siteUrl isAdult";
const LEAD: &str = "characters(perPage:1,sort:[ROLE,FAVOURITES_DESC]){nodes{name{full} image{large} siteUrl}}";

fn anilist(want: Want) -> Value {
    let characters = |page: u8, most: u8, media: u8, how: &str| format!("Page(page:{page},perPage:{most}){{characters({how}){{name{{full}} image{{large}} siteUrl media(perPage:{media},sort:[POPULARITY_DESC]){{nodes{{{MEDIA}}}}}}}}}");
    let shows = |page: u8, most: u8, how: &str| format!("Page(page:{page},perPage:{most}){{media({how},isAdult:false){{{MEDIA} {LEAD}}}}}");
    match want {
        Want::Trending => json!({ "query": format!("{{shows:{}}}", shows(1, 24, "type:ANIME,sort:[TRENDING_DESC]")) }),
        Want::Loved(page) => json!({ "query": format!("{{people:{}}}", characters(page, 50, 3, "sort:[FAVOURITES_DESC]")) }),
        Want::Genre(g) => json!({ "query": format!("query($q:String){{shows:{}}}", shows(1, 30, "type:ANIME,genre:$q,sort:[POPULARITY_DESC]")), "variables": { "q": g } }),
        Want::Tag(t) => json!({ "query": format!("query($q:String){{shows:{}}}", shows(1, 30, "type:ANIME,tag:$q,sort:[POPULARITY_DESC]")), "variables": { "q": t } }),
        Want::Banners(page) => json!({ "query": format!("{{shows:{}}}", shows(page, 40, "type:ANIME,sort:[POPULARITY_DESC]")) }),
        Want::Named(name) => json!({
            "query": format!("query($q:String){{people:{} shows:{}}}", characters(1, 20, 6, "search:$q,sort:[SEARCH_MATCH,FAVOURITES_DESC]"), shows(1, 6, "search:$q")),
            "variables": { "q": name },
        }),
    }
}

/// The sets in AniList's answer: a character and the wide picture of their show.
fn from_anilist(v: &Value) -> Vec<Set> {
    let show = |m: &Value| m["title"]["english"].as_str().or(m["title"]["romaji"].as_str()).unwrap_or_default().to_owned();
    let person = |c: &Value, of: &str| {
        // (Those without a picture have a grey one called default.jpg.)
        let image = https(&c["image"]["large"]).filter(|i| !i.ends_with("default.jpg"))?;
        Some(Pic { thumb: image.clone(), full: image, page: text(&c["siteUrl"]), credit: format!("AniList · {of}") })
    };
    let banner = |m: &Value| https(&m["bannerImage"]).map(|b| Pic { thumb: b.clone(), full: b, page: text(&m["siteUrl"]), credit: format!("AniList · {}", show(m)) });
    let mut sets = Vec::new();
    for c in v["data"]["people"]["characters"].as_array().into_iter().flatten() {
        let shows: Vec<&Value> = c["media"]["nodes"].as_array().into_iter().flatten().collect();
        // (A character only of adult shows isn't for here.)
        if !shows.is_empty() && shows.iter().all(|m| m["isAdult"] == true) {
            continue;
        }
        let of = shows.iter().find(|m| m["isAdult"] != true);
        let name = text(&c["name"]["full"]);
        let from = of.map(|m| show(m)).unwrap_or_default();
        let Some(avatar) = person(c, if from.is_empty() { &name } else { &from }) else { continue };
        let options: Vec<Pic> = shows.iter().filter(|m| m["isAdult"] != true).filter_map(|m| banner(m)).collect();
        let banner = options.first().cloned();
        sets.push(Set { chosen: false, options, tags: [name.clone(), from, "anime".into()].into_iter().filter(|t| !t.is_empty()).collect(), name, avatar: Some(avatar), banner });
    }
    for m in v["data"]["shows"]["media"].as_array().into_iter().flatten().filter(|m| m["isAdult"] != true) {
        let who = &m["characters"]["nodes"][0];
        let cover = || https(&m["coverImage"]["extraLarge"]).or(https(&m["coverImage"]["large"])).map(|c| Pic { thumb: https(&m["coverImage"]["large"]).unwrap_or_else(|| c.clone()), full: c, page: text(&m["siteUrl"]), credit: format!("AniList · {}", show(m)) });
        let Some(avatar) = person(who, &show(m)).or_else(cover) else { continue };
        sets.push(Set { name: show(m), avatar: Some(avatar), banner: banner(m), tags: vec![show(m), "anime".into()], ..Set::default() });
    }
    let mut seen: Vec<Set> = Vec::new();
    for s in sets {
        if !seen.iter().any(|o| o.avatar == s.avatar) {
            seen.push(s);
        }
    }
    seen
}

fn openverse(words: &str, wide: bool) -> Option<String> {
    let shape = if wide { "wide" } else { "square" };
    reqwest::Url::parse_with_params("https://api.openverse.org/v1/images/", [("q", words), ("page_size", "20"), ("aspect_ratio", shape), ("size", "large"), ("mature", "false")]).ok().map(Into::into)
}

/// The pictures in Openverse's answer, the sharpest first.
fn from_openverse(v: &Value) -> Vec<Pic> {
    let mut pics: Vec<(u64, Pic)> = v["results"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| r["mature"] != true)
        .filter_map(|r| {
            let full = https(&r["url"])?;
            let least = r["width"].as_u64().unwrap_or(0).min(r["height"].as_u64().unwrap_or(0));
            let license = format!("CC {} {}", text(&r["license"]).to_uppercase(), text(&r["license_version"]));
            let by = r["creator"].as_str().filter(|c| !c.is_empty()).unwrap_or("Openverse");
            Some((least.min(1200), Pic { thumb: https(&r["thumbnail"]).unwrap_or_else(|| full.clone()), full, page: https(&r["foreign_landing_url"]).unwrap_or_default(), credit: format!("{by} · {}", license.trim()) }))
        })
        .collect();
    // (Stable: the service's own order among those that are as sharp.)
    pics.sort_by_key(|p| std::cmp::Reverse(p.0 / 400));
    pics.into_iter().map(|p| p.1).collect()
}

/// The show trace.moe is sure enough of.
fn from_trace(v: &Value) -> Option<(u64, f64)> {
    let best = v["result"].as_array()?.first()?;
    let id = best["anilist"].as_u64().or(best["anilist"]["id"].as_u64())?;
    Some((id, best["similarity"].as_f64()?)).filter(|b| b.1 >= 0.86)
}

fn anilist_show(id: u64) -> Value {
    json!({ "query": format!("{{shows:Page(perPage:1){{media(id:{id}){{{MEDIA} characters(perPage:12,sort:[ROLE,FAVOURITES_DESC]){{nodes{{name{{full}} image{{large}} siteUrl}}}}}}}}}}") })
}

/// A set for each character of the one show asked for.
fn cast(v: &Value) -> Vec<Set> {
    let m = &v["data"]["shows"]["media"][0];
    if m["isAdult"] == true {
        return Vec::new();
    }
    let people = m["characters"]["nodes"].as_array().cloned().unwrap_or_default();
    people
        .into_iter()
        .flat_map(|c| {
            let mut one = m.clone();
            one["characters"]["nodes"] = json!([c.clone()]);
            let name = text(&c["name"]["full"]);
            from_anilist(&json!({ "data": { "shows": { "media": [one] } } })).into_iter().map(move |s| Set { name: name.clone(), ..s })
        })
        .collect()
}

// ---- colours ----------------------------------------------------------------

/// What a picture is like by its colours and its light, in words that people
/// use for pictures.
fn words(colours: Scheme, pixels: &egui::ColorImage) -> Vec<&'static str> {
    let n = pixels.pixels.len().max(1) as f32;
    let (mut light, mut lively) = (0.0, 0.0);
    // How much of it is flat, as in a drawing.
    let mut flat = 0.0;
    let w = pixels.size[0].max(1);
    for (i, p) in pixels.pixels.iter().enumerate() {
        let (_, s, l) = hsl([p.r(), p.g(), p.b()]);
        light += l;
        lively += s * (1.0 - (2.0 * l - 1.0).abs());
        if i % w > 0 {
            let q = pixels.pixels[i - 1];
            let step = p.r().abs_diff(q.r()).max(p.g().abs_diff(q.g())).max(p.b().abs_diff(q.b()));
            flat += f32::from(u8::from(step <= 2));
        }
    }
    let (light, lively, flat) = (light / n, lively / n, flat / n);
    let mut out = Vec::new();
    out.push(if light < 0.30 { "dark" } else if light > 0.68 { "light" } else { "aesthetic" });
    let (h, s, _) = hsl(colours[1]);
    if s < 0.12 || lively < 0.06 {
        out.push("black and white");
    } else {
        let names = [(0.045, "red"), (0.11, "orange"), (0.18, "yellow"), (0.44, "green"), (0.54, "teal"), (0.70, "blue"), (0.80, "purple"), (0.94, "pink"), (1.01, "red")];
        out.push(names.iter().find(|n| h < n.0).map_or("red", |n| n.1));
        if lively > 0.42 {
            out.push("neon");
        }
    }
    if flat > 0.62 {
        out.push("illustration");
    }
    out
}

/// The part of a `w` by `h` picture an avatar (`wide`: a banner) shows: from
/// the middle, and of a tall one from near the top, where the face is.
fn crop([w, h]: [u32; 2], wide: bool) -> [u32; 4] {
    let shape = if wide { 17.0 / 6.0 } else { 1.0 };
    let (fw, fh) = (w as f32, h as f32);
    if fw / fh > shape {
        let cw = (fh * shape) as u32;
        [(w - cw) / 2, 0, cw.max(1), h]
    } else {
        let ch = (fw / shape) as u32;
        let from = if wide { 0.5 } else { 0.12 };
        [0, ((h - ch) as f32 * from) as u32, w, ch.max(1)]
    }
}

/// A picture cut to size for Discord, as a PNG or a JPEG.
fn fitted(bytes: &[u8], wide: bool) -> Result<Vec<u8>, String> {
    let picture = crate::net_images::decode_limited(bytes).map_err(|_| "it isn't a picture".to_owned())?;
    let [x, y, w, h] = crop([picture.width(), picture.height()], wide);
    let part = picture.crop_imm(x, y, w, h);
    let most = if wide { 1360 } else { 1024 };
    let part = if w > most { part.resize(most, most, image::imageops::FilterType::Lanczos3) } else { part };
    let mut out = std::io::Cursor::new(Vec::new());
    // (A see-through one stays so.)
    if part.color().has_alpha() && part.to_rgba8().pixels().any(|p| p.0[3] < 250) {
        part.write_to(&mut out, image::ImageFormat::Png)
    } else {
        image::DynamicImage::ImageRgb8(part.to_rgb8()).write_with_encoder(image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 93))
    }
    .map_err(|e| e.to_string())?;
    Ok(out.into_inner())
}

/// The banner made of a picture, at the size Discord shows, as a JPEG.
fn banner_of(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let picture = crate::net_images::decode_limited(bytes).map_err(|_| "it isn't a picture".to_owned())?;
    let small = picture.thumbnail(420, 420).to_rgba8();
    let colours = crate::palette::scheme(small.as_raw(), small.width() as usize, small.height() as usize);
    let mut out = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(net::made_banner(&picture, colours, 1360)).write_with_encoder(image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 93)).map_err(|e| e.to_string())?;
    Ok(out.into_inner())
}

// ---- searching ---------------------------------------------------------------

impl Studio {
    fn start(&mut self, title: String) {
        self.turn += 1;
        self.title = title;
        self.view = View::Found;
        (self.found, self.errors) = (Vec::new(), Vec::new());
        self.waiting.clear();
        self.near = None;
        self.settled = false;
        self.photos = false;
        self.open = None;
        self.started = true;
        if self.pictures.len() > MOST_PICTURES {
            self.pictures.clear();
        }
    }

    /// Asks a service, or takes what it said a moment ago.
    fn question(&mut self, jobs: &mut Vec<Job>, what: &str, url: String, body: Body) {
        let tag = format!("{}|{what}|{url}|{}", self.turn, if let Body::Json(j) = &body { j.to_string() } else { String::new() });
        let key = tag.split_once('|').map_or("", |t| t.1).to_owned();
        self.answers.retain(|_, a| a.0.elapsed() < KEEP_ANSWERS);
        self.waiting.insert(tag.clone());
        match self.answers.get(&key).map(|a| a.1.clone()) {
            Some(v) => self.answered(&tag, Ok(v), jobs),
            None => jobs.push(Job::Ask { tag, url, body }),
        }
    }

    fn ask_anilist(&mut self, jobs: &mut Vec<Job>, want: Want) {
        let what = match want {
            Want::Named(_) => "named",
            Want::Banners(_) => "banners",
            _ => "anilist",
        };
        self.question(jobs, what, "https://graphql.anilist.co".into(), Body::Json(anilist(want)));
    }

    /// By name: characters and shows; photographs only if nobody is called that.
    fn by_name(&mut self, name: &str) -> Vec<Job> {
        let name = name.trim().to_owned();
        self.start(name.clone());
        let mut jobs = Vec::new();
        self.ask_anilist(&mut jobs, Want::Named(&name));
        jobs
    }

    fn shelf(&mut self, name: &str, shelf: &Shelf) -> Vec<Job> {
        self.start(name.to_owned());
        let mut jobs = Vec::new();
        match shelf {
            Shelf::Ask(want) => self.ask_anilist(&mut jobs, *want),
            Shelf::Colour(c) => {
                self.near = Some(crate::palette::scheme(&[c[0], c[1], c[2], 255], 1, 1));
                self.loved(&mut jobs);
            }
        }
        jobs
    }

    /// Enough characters that some are in any colours.
    fn loved(&mut self, jobs: &mut Vec<Job>) {
        for page in 1..=3 {
            self.ask_anilist(jobs, Want::Loved(page));
        }
    }

    /// After what you like most: two of it, or what everybody does.
    fn recommended(&mut self) -> Vec<Job> {
        let likes = shelf::get(|s| if s.personal { s.favourites(4) } else { Vec::new() });
        self.start("Recommended for you".to_owned());
        let mut jobs = Vec::new();
        for like in likes.iter().filter(|l| *l != "anime").take(2) {
            self.question(&mut jobs, "anilist", "https://graphql.anilist.co".into(), Body::Json(anilist(Want::Named(like))));
        }
        let want = if jobs.is_empty() { Want::Trending } else { Want::Loved(1) };
        self.ask_anilist(&mut jobs, want);
        jobs
    }

    /// Like your picture, the nearest colours first: characters for a drawn one,
    /// photographs for a photograph; or banners for it.
    fn like_mine(&mut self, banners: bool) -> Vec<Job> {
        let Some(mine) = &self.mine else { return Vec::new() };
        let (words, colours) = (mine.words.clone(), mine.colours);
        self.start(if banners { "Matching banners" } else { "Like your picture" }.to_owned());
        self.near = Some(colours);
        let mut jobs = Vec::new();
        if banners {
            self.ask_anilist(&mut jobs, Want::Banners(1));
            self.ask_anilist(&mut jobs, Want::Banners(2));
        } else {
            if !words.contains(&"illustration") {
                let words: Vec<_> = words.into_iter().filter(|w| *w != "aesthetic").collect();
                if let Some(url) = openverse(&format!("{} portrait", words.join(" ")), false) {
                    self.question(&mut jobs, "photos", url, Body::None);
                }
            }
            self.loved(&mut jobs);
        }
        jobs
    }

    fn answered(&mut self, tag: &str, result: Result<Value, String>, jobs: &mut Vec<Job>) {
        let mut parts = tag.splitn(3, '|');
        let (turn, what) = (parts.next().and_then(|t| t.parse().ok()), parts.next().unwrap_or_default());
        self.waiting.remove(tag);
        let v = match result {
            Ok(v) => v,
            Err(e) => {
                if turn == Some(self.turn) {
                    let who = match what {
                        "trace" => "trace.moe",
                        "photos" => "Openverse",
                        _ => "AniList",
                    };
                    let e = format!("{who}: {}", tr(&e));
                    if !self.errors.contains(&e) {
                        self.errors.push(e);
                    }
                }
                return;
            }
        };
        if let Some((_, key)) = tag.split_once('|') {
            self.answers.insert(key.to_owned(), (Instant::now(), v.clone()));
        }
        // (An older search's.)
        if turn != Some(self.turn) {
            return;
        }
        let new: Vec<Set> = match what {
            "show" => cast(&v),
            "trace" => {
                match from_trace(&v) {
                    Some((id, _)) => self.question(jobs, "show", "https://graphql.anilist.co".into(), Body::Json(anilist_show(id))),
                    None => self.errors.push(tr("trace.moe knows no scene like this. It finds screenshots of anime, not drawings by fans.").to_owned()),
                }
                Vec::new()
            }
            "banners" => from_anilist(&v).into_iter().filter(|s| s.banner.is_some()).map(|s| Set { avatar: None, ..s }).collect(),
            "photos" => {
                let tags = vec![self.title.clone()];
                from_openverse(&v).into_iter().map(|p| Set { name: p.credit.split(" · ").next().unwrap_or_default().to_owned(), tags: tags.clone(), avatar: Some(p), ..Set::default() }).collect()
            }
            _ => from_anilist(&v),
        };
        if what == "named" && new.is_empty() && !self.photos {
            self.photos = true;
            if let Some(url) = openverse(&self.title.clone(), false) {
                self.question(jobs, "photos", url, Body::None);
            }
        }
        for s in new {
            if !self.found.iter().any(|o| o.same(&s)) {
                self.found.push(s);
            }
        }
    }

    fn colours(&self, pic: &Pic) -> Option<Scheme> {
        match self.pictures.get(&pic.thumb) {
            Some(Shown::Here { colours, .. }) => Some(*colours),
            _ => None,
        }
    }

    /// The picture a set is about: its avatar, or its banner where that is all.
    fn main<'a>(&self, set: &'a Set) -> Option<&'a Pic> {
        set.avatar.as_ref().or(set.banner.as_ref())
    }

    /// The colours a set is in: its avatar's (yours, where it has none).
    fn set_colours(&self, set: &Set) -> Option<Scheme> {
        match &set.avatar {
            Some(a) => self.colours(a),
            None => self.mine.as_ref().map(|m| m.colours).or_else(|| set.banner.as_ref().and_then(|b| self.colours(b))),
        }
    }

    /// The set's banner is worn: picked by hand, or its colours go with the
    /// avatar's. Else one made of the avatar is.
    fn banner_fits(&self, set: &Set) -> bool {
        match &set.banner {
            None => false,
            Some(_) if set.chosen => true,
            Some(_) if set.avatar.is_none() => true,
            Some(b) => self.set_colours(set).zip(self.colours(b)).is_some_and(|(a, b)| crate::palette::apart(a, b) < FITS),
        }
    }

    /// The pictures the list needs now. In the order of colours the banners can
    /// wait until it is known whose they are.
    fn wanted(&self, list: &[Set]) -> Vec<String> {
        let ranked = self.near.is_none() || self.settled || self.view != View::Found;
        let mains = list.iter().filter_map(|s| self.main(s));
        let banners = list.iter().filter(|s| ranked && s.avatar.is_some()).filter_map(|s| s.banner.as_ref());
        mains.chain(banners).map(|p| p.thumb.clone()).collect()
    }

    /// Once every picture is here (or won't be), the nearest in colour come
    /// first and those that aren't near at all go.
    fn settle(&mut self) {
        let done = |s: &Set| self.main(s).is_none_or(|p| matches!(self.pictures.get(&p.thumb), Some(Shown::Here { .. } | Shown::Gone(_))));
        let Some(near) = self.near.filter(|_| !self.settled && self.waiting.is_empty() && !self.found.is_empty() && self.found.iter().all(done)) else { return };
        self.settled = true;
        let mut all: Vec<(f64, Set)> = std::mem::take(&mut self.found).into_iter().filter_map(|s| Some((crate::palette::apart(near, self.colours(self.main(&s)?)?), s))).collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        let keep = all.iter().take_while(|s| s.0 < 0.9).count().clamp(6, 24);
        self.found = all.into_iter().take(keep).map(|s| s.1).collect();
    }

    /// Your picture as the avatar, with a banner made of it.
    fn complete(&self) -> Option<Set> {
        let mine = self.mine.as_ref()?;
        Some(Set { name: "Your picture".to_owned(), tags: mine.words.iter().map(|w| (*w).to_owned()).collect(), ..Set::default() })
    }

    fn take_mine(&mut self, ctx: &egui::Context, bytes: Vec<u8>) -> Result<(), String> {
        let small = net::thumb(&bytes)?;
        let picture = image::RgbaImage::from_raw(small.pixels.size[0] as u32, small.pixels.size[1] as u32, small.pixels.pixels.iter().flat_map(|p| p.to_srgba_unmultiplied()).collect()).ok_or("it isn't a picture")?;
        let mut jpeg = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(picture).to_rgb8().write_to(&mut jpeg, image::ImageFormat::Jpeg).map_err(|e| e.to_string())?;
        self.mine = Some(Mine {
            words: words(small.colours, &small.pixels),
            colours: small.colours,
            size: small.size,
            made: ctx.load_texture("glass-made", small.made, egui::TextureOptions::LINEAR),
            texture: ctx.load_texture("glass-mine", small.pixels, egui::TextureOptions::LINEAR),
            jpeg: jpeg.into_inner().into(),
            file: bytes,
        });
        self.open = self.complete();
        Ok(())
    }
}

// ---- the page -----------------------------------------------------------------

/// `texture` over all of `rect`, cut where it is too long. `top`: from near the
/// top rather than the middle.
fn cover(ui: &Ui, rect: Rect, rounding: impl Into<egui::Rounding>, texture: egui::TextureId, [w, h]: [u32; 2], top: bool) {
    let (w, h) = (w.max(1) as f32, h.max(1) as f32);
    let k = (rect.width() / rect.height()) / (w / h);
    let part = if k < 1.0 { vec2(k, 1.0) } else { vec2(1.0, 1.0 / k) };
    let y = if top { (1.0 - part.y) * 0.12 } else { (1.0 - part.y) / 2.0 };
    let uv = Rect::from_min_size(pos2((1.0 - part.x) / 2.0, y), part);
    ui.painter().add(egui::epaint::RectShape { fill_texture_id: texture, uv, ..egui::epaint::RectShape::filled(rect, rounding, Color32::WHITE) });
}

impl RustCord {
    fn studio_send(&mut self, jobs: Vec<Job>) {
        for job in jobs {
            self.backend.send(Command::Glass(Box::new(job)));
        }
    }

    pub(crate) fn studio_answer(&mut self, ctx: &egui::Context, answer: Answer) {
        let studio = &mut self.glass.studio;
        let mut jobs = Vec::new();
        match answer {
            Answer::Asked { tag, result } => studio.answered(&tag, result, &mut jobs),
            Answer::Thumb { url, result } => {
                let shown = match result {
                    Ok(Thumb { pixels, size, colours, made }) => Shown::Here { texture: ctx.load_texture("glass-studio", pixels, egui::TextureOptions::LINEAR), size, colours, made: ctx.load_texture("glass-made", made, egui::TextureOptions::LINEAR) },
                    Err(e) => Shown::Gone(e),
                };
                studio.pictures.insert(url, shown);
            }
            Answer::Whole { url, result } if studio.link.as_ref() == Some(&url) => {
                studio.link = None;
                match result.and_then(|b| studio.take_mine(ctx, b)) {
                    Ok(()) => {
                        let open = studio.open.take();
                        jobs.extend(studio.like_mine(false));
                        studio.open = open;
                    }
                    Err(e) => studio.errors.push(tr(&e).to_owned()),
                }
            }
            Answer::Whole { url, result } => {
                if let Some((_, here)) = &mut studio.using {
                    here.insert(url, result);
                }
                self.studio_use();
            }
            Answer::Update(news) => self.update_news(news),
        }
        self.studio_send(jobs);
        ctx.request_repaint();
    }

    /// A picture somebody pointed at becomes the one that is searched with.
    pub(super) fn studio_take_link(&mut self, url: String) {
        let studio = &mut self.glass.studio;
        studio.pins.open = false;
        studio.errors.clear();
        studio.link = Some(url.clone());
        self.studio_send(vec![Job::Whole(url)]);
    }

    /// Sends the pictures of a set to the profile editor, once they are here.
    fn studio_use(&mut self) {
        let studio = &mut self.glass.studio;
        let Some((set, here)) = &studio.using else { return };
        if !set.pics().all(|p| here.contains_key(&p.full)) {
            return;
        }
        let Some((set, mut here)) = studio.using.take() else { return };
        let mut bytes = |pic: &Option<Pic>| pic.as_ref().map(|p| here.remove(&p.full).unwrap_or(Err(String::new()))).transpose();
        let pictures = (|| {
            // (Your own picture is the avatar of the set made for it.)
            let avatar = match bytes(&set.avatar)? {
                None => studio.mine.as_ref().map(|m| m.file.clone()),
                avatar => avatar,
            };
            let banner = match (bytes(&set.banner)?, &avatar) {
                (Some(b), _) => Some(fitted(&b, true)?),
                (None, Some(a)) => Some(banner_of(a)?),
                _ => None,
            };
            Ok::<_, String>((avatar.map(|a| fitted(&a, false)).transpose()?, banner))
        })();
        let colours = self.glass.studio.set_colours(&set);
        match pictures {
            Ok((avatar, banner)) => {
                let theme = colours.map(|p| [p[1], p[2]].map(crate::palette::for_white_text).map(|[r, g, b]| u32::from_be_bytes([0, r, g, b])));
                self.draft_from_studio(avatar, banner, theme);
                self.glass.open = false;
            }
            Err(e) => self.toast(trf("A picture of this set can't be used: {error}", &[("error", &tr(&e))]), true),
        }
    }

    /// The colours of a picture, and the shapes that go with them, on all of
    /// RustCord. (The preview's "Undo" takes them off again.)
    fn studio_wear(&mut self, palette: Scheme) {
        let before = self.glass.look.clone();
        dress(&mut self.glass.look, Ask::Paint(palette));
        dress(&mut self.glass.look, Ask::Mood(model::moods_for(palette[1])[0].0));
        self.glass.worn(before);
    }

    /// Pinterest's website, with its own search and sign-in.
    fn pins_ui(&mut self, ui: &mut Ui, t: &Theme) {
        // (RustCord's question before it opens a link lies under the page.)
        let covered = self.leaving.is_some();
        let studio = &mut self.glass.studio;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if small_button("← Back").show(ui, t).clicked() {
                studio.pins.open = false;
            }
            let r = ui.add(TextEdit::singleline(&mut studio.typed).id(Id::new("glass_pins_search")).hint_text(tr("Search Pinterest")).desired_width(260.0).char_limit(120).margin(vec2(10.0, 8.0)));
            let go = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            if Button::primary("Search").size(Size::Sm).show(ui, t).clicked() || go {
                studio.pins.go = Some(pins::search_page(&studio.typed));
            }
            if small_button("Sign out").show(ui, t).clicked() {
                pins::sign_out(&mut studio.pins);
            }
        });
        note(ui, t, "Sign in on the page as you always do. Point at a picture and press \"Use this picture\": its colours, a banner and the rest of the set are made at once.");
        ui.add_space(6.0);
        let clip = ui.clip_rect();
        let rect = Rect::from_min_max(ui.cursor().min, pos2(ui.max_rect().right().min(clip.right()), clip.bottom() - 16.0));
        if rect.height() < 60.0 {
            return;
        }
        ui.allocate_rect(rect, Sense::hover());
        ui.painter().rect_filled(rect, 8.0, t.bg_hover);
        match &studio.pins.error {
            Some(e) => {
                let text = format!("{}\n{e}", tr("The page didn't open here. Use \"In the browser\" on the page before."));
                ui.painter().text(rect.center(), Align2::CENTER_CENTER, text, FontId::proportional(14.0), t.text_normal);
            }
            None => drop(ui.painter().text(rect.center(), Align2::CENTER_CENTER, "Pinterest…", medium(16.0), t.text_muted)),
        }
        studio.pins.label = tr("Use this picture").to_owned();
        studio.pins.place = (!covered).then_some(rect);
    }

    pub(super) fn studio_ui(&mut self, ui: &mut Ui, t: &Theme) {
        let mut jobs = Vec::new();
        if self.glass.studio.pins.open {
            return self.pins_ui(ui, t);
        }
        let studio = &mut self.glass.studio;
        if !studio.started {
            jobs.extend(studio.recommended());
        }

        let mut go = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let r = ui.add(TextEdit::singleline(&mut studio.typed).id(Id::new("glass_studio_search")).hint_text(tr("A character, a style, or a picture's link")).desired_width(330.0).char_limit(600).margin(vec2(10.0, 8.0)));
            go = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            go |= Button::primary("Search").size(Size::Sm).enabled(!studio.typed.trim().is_empty()).show(ui, t).clicked();
            if Button::secondary("Search by picture…").size(Size::Sm).show(ui, t).clicked() {
                let picked = rfd::FileDialog::new().set_title(tr("Choose a Picture")).add_filter(tr("Pictures"), &["png", "jpg", "jpeg", "webp", "gif"]).pick_file();
                if let Some(Err(e)) = picked.map(|p| std::fs::read(p).map_err(|e| e.to_string()).and_then(|b| studio.take_mine(ui.ctx(), b))) {
                    studio.errors.push(tr(&e).to_owned());
                }
            }
        });
        if go && studio.typed.trim().starts_with("https://") {
            let link = std::mem::take(&mut studio.typed).trim().to_owned();
            studio.errors.clear();
            jobs.push(Job::Whole(link.clone()));
            studio.link = Some(link);
        } else if go && !studio.typed.trim().is_empty() {
            let typed = studio.typed.clone();
            shelf::edit(|s| s.searched(&typed));
            jobs.extend(studio.by_name(&typed));
        }
        let before = shelf::get(|s| s.searches.clone());
        if !before.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                ui.label(RichText::new(tr("Searched before")).size(12.0).color(t.text_muted));
                for s in before.iter().take(6) {
                    if ui.add(egui::Label::new(RichText::new(s).size(12.5).color(t.text_link)).sense(Sense::click())).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        studio.typed = s.clone();
                        jobs.extend(studio.by_name(s));
                    }
                }
            });
        }
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            let small = small_button;
            if small("Recommended for you").show(ui, t).clicked() {
                jobs.extend(studio.recommended());
            }
            for (name, shelf) in &SHELVES {
                if small(name).show(ui, t).clicked() {
                    jobs.extend(studio.shelf(name, shelf));
                }
            }
            if small("Surprise me").show(ui, t).clicked() {
                let (name, shelf) = &SHELVES[rand::random::<usize>() % SHELVES.len()];
                jobs.extend(studio.shelf(name, shelf));
            }
            if small("★ Favourites").show(ui, t).clicked() {
                studio.view = View::Favourites;
                studio.open = None;
            }
            if small("Recently viewed").show(ui, t).clicked() {
                studio.view = View::Seen;
                studio.open = None;
            }
        });
        pinterest_card(ui, t, studio);
        let mut wear = None;
        jobs.extend(mine_ui(ui, t, studio, &mut wear));

        // The sets.
        let list = match studio.view {
            View::Found => studio.found.clone(),
            View::Favourites => shelf::get(|s| s.sets.clone()),
            View::Seen => shelf::get(|s| s.seen.clone()),
        };
        let mut wanted = studio.wanted(&list);
        let mut use_it = None;
        if let Some(open) = studio.open.clone() {
            wanted.splice(0..0, open.pics().chain(&open.options).map(|p| p.thumb.clone()));
            jobs.extend(open_ui(ui, t, studio, &open, &mut wear, &mut use_it));
        }
        ui.add_space(6.0);
        let title = match studio.view {
            View::Found => tr(&studio.title).to_owned(),
            View::Favourites => tr("Favourites").to_owned(),
            View::Seen => tr("Recently viewed").to_owned(),
        };
        ui.label(RichText::new(title).font(bold_font(16.0)).color(t.header_primary));
        for e in &studio.errors {
            ui.label(RichText::new(e).size(12.5).color(t.danger));
        }
        // (In the order of colours nothing is shown before that is known: a list
        // that is still by chance is no answer.)
        let ranking = studio.view == View::Found && studio.near.is_some() && !studio.settled;
        if ranking && studio.errors.is_empty() {
            let here = list.iter().filter(|s| studio.main(s).is_some_and(|p| studio.pictures.get(&p.thumb).is_some_and(|p| !matches!(p, Shown::Coming)))).count();
            ui.label(RichText::new(trf("Comparing colours: {n} of {all}", &[("n", &here), ("all", &list.len())])).size(13.5).color(t.text_muted));
            ui.add(egui::ProgressBar::new(here as f32 / list.len().max(1) as f32).desired_width(ui.available_width().min(420.0)).fill(t.accent));
            ui.ctx().request_repaint_after(Duration::from_millis(200));
        } else if list.is_empty() {
            let text = if !studio.waiting.is_empty() && studio.view == View::Found { "Searching…" } else if studio.view == View::Found { "Nothing was found. Try another word, in English." } else { "Nothing here yet." };
            note(ui, t, text);
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
            for set in list.iter().filter(|_| !ranking) {
                if card(ui, t, studio, set) {
                    shelf::edit(|s| s.looked(set));
                    studio.open = Some(set.clone());
                }
            }
        });
        // (A few at a time, and each once.)
        let mut coming = studio.pictures.values().filter(|p| matches!(p, Shown::Coming)).count();
        for url in wanted {
            if coming >= 12 {
                break;
            }
            if !studio.pictures.contains_key(&url) {
                studio.pictures.insert(url.clone(), Shown::Coming);
                jobs.push(Job::Thumb(url));
                coming += 1;
            }
        }
        studio.settle();

        subheading(ui, t, "Your taste");
        let mut personal = shelf::get(|s| s.personal);
        if let Some(on) = crate::ui::settings::toggle_row(ui, t, "Learn what I like", "What you search for and save decides what is recommended. It stays on this computer.", personal) {
            personal = on;
            shelf::edit(|s| {
                s.personal = on;
                if !on {
                    s.forget();
                }
            });
        }
        if personal && Button::secondary("Clear history").size(Size::Sm).show(ui, t).clicked() {
            shelf::edit(shelf::Shelf::forget);
        }
        ui.add_space(8.0);
        note(ui, t, "Pictures come from AniList, Openverse and Pinterest, and stay theirs: each has its source on it. Use what you are allowed to.");

        if let Some(c) = wear {
            self.studio_wear(c);
        }
        if let Some(set) = use_it {
            let pics: Vec<String> = set.pics().map(|p| p.full.clone()).collect();
            shelf::edit(|s| s.likes(&set, 4.0));
            jobs.extend(pics.into_iter().map(Job::Whole));
            self.glass.studio.using = Some((set, HashMap::new()));
        }
        self.studio_send(jobs);
    }
}

/// Your picture, what it is like, and what can be done with it.
fn mine_ui(ui: &mut Ui, t: &Theme, studio: &mut Studio, wear: &mut Option<Scheme>) -> Vec<Job> {
    let mut jobs = Vec::new();
    let Some((texture, size, colours, words, jpeg)) = studio.mine.as_ref().map(|m| (m.texture.id(), m.size, m.colours, m.words.clone(), m.jpeg.clone())) else { return jobs };
    let mut gone = false;
    ui.add_space(8.0);
    Frame::none().fill(t.bg_hover).rounding(12.0).inner_margin(Margin::same(12.0)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            let (rect, _) = ui.allocate_exact_size(vec2(96.0, 96.0), Sense::hover());
            cover(ui, rect, 10.0, texture, size, true);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                let like: Vec<&str> = words.iter().map(|w| tr(w)).collect();
                ui.label(RichText::new(format!("{} {}", tr("Your picture:"), like.join(" · "))).font(medium(14.0)).color(t.header_primary));
                let (row, _) = ui.allocate_exact_size(vec2(200.0, 22.0), Sense::hover());
                for (i, c) in colours.into_iter().enumerate() {
                    let at = row.left_center() + vec2(11.0 + 28.0 * i as f32, 0.0);
                    ui.painter().circle_filled(at, 10.0, rgb(c));
                    ui.painter().circle_stroke(at, 10.0, Stroke::new(1.0_f32, crate::style::overlay(0.3)));
                }
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                    let small = small_button;
                    if Button::primary("Complete set").size(Size::Sm).show(ui, t).clicked() {
                        studio.open = studio.complete();
                    }
                    if small("Its colours on everything").show(ui, t).clicked() {
                        *wear = Some(colours);
                    }
                    if small("Characters like it").show(ui, t).clicked() {
                        jobs.extend(studio.like_mine(false));
                    }
                    if small("Matching banners").show(ui, t).clicked() {
                        jobs.extend(studio.like_mine(true));
                    }
                    if small("Which anime is this?").show(ui, t).on_hover_text(tr("Sends a small copy of the picture to trace.moe, which knows scenes of anime.")).clicked() {
                        studio.start("Which anime is this?".to_owned());
                        studio.question(&mut jobs, "trace", "https://api.trace.moe/search".into(), Body::Picture(jpeg.clone()));
                    }
                    gone = small("Remove").show(ui, t).clicked();
                });
            });
        });
    });
    if gone {
        studio.mine = None;
    }
    jobs
}

fn small_button(label: &str) -> Button<'_> {
    Button::secondary(label).size(Size::Sm)
}

const CARD: egui::Vec2 = vec2(216.0, 186.0);

/// A set as a small profile. True when it is clicked.
fn card(ui: &mut Ui, t: &Theme, studio: &Studio, set: &Set) -> bool {
    let (rect, r) = ui.allocate_exact_size(CARD, Sense::click());
    if !ui.is_rect_visible(rect) {
        return false;
    }
    let of = |p: &Option<Pic>| p.as_ref().and_then(|p| studio.pictures.get(&p.thumb));
    let (avatar, banner) = (of(&set.avatar), of(&set.banner).filter(|_| studio.banner_fits(set)));
    let colours = studio.set_colours(set);
    let [dark, main, second, _] = colours.map_or([t.bg_hover; 4], |p| p.map(rgb));
    let p = ui.painter();
    p.rect_filled(rect, 12.0, dark.lerp_to_gamma(main, if r.hovered() { 0.34 } else { 0.22 }));
    let top = rect.with_max_y(rect.top() + 78.0);
    let corners = egui::Rounding { nw: 12.0, ne: 12.0, sw: 0.0, se: 0.0 };
    match banner {
        Some(Shown::Here { texture, size, .. }) => cover(ui, top, corners, texture.id(), *size, false),
        _ => match avatar {
            Some(Shown::Here { made, .. }) => cover(ui, top, corners, made.id(), [340, 120], false),
            _ => drop(p.rect_filled(top, corners, main.gamma_multiply(0.8))),
        },
    }
    let av = Rect::from_center_size(pos2(rect.left() + 46.0, top.bottom()), vec2(64.0, 64.0));
    match (avatar, &set.avatar) {
        (Some(Shown::Here { texture, size, .. }), _) => cover(ui, av, 32.0, texture.id(), *size, true),
        // (A banner alone.)
        (_, None) => {}
        _ => drop(p.rect_filled(av, 32.0, t.bg_selected)),
    }
    if set.avatar.is_some() {
        p.circle_stroke(av.center(), 33.0, Stroke::new(3.0_f32, second));
    }
    if matches!(avatar.or(banner), None | Some(Shown::Coming)) {
        p.text(top.center(), Align2::CENTER_CENTER, "…", medium(18.0), Color32::from_white_alpha(170));
    }
    let clip = ui.painter().with_clip_rect(rect.shrink(8.0));
    clip.text(pos2(rect.left() + 12.0, rect.top() + 128.0), Align2::LEFT_CENTER, tr(&set.name), medium(14.0), Color32::WHITE);
    let credit = set.avatar.as_ref().or(set.banner.as_ref()).map_or("", |p| p.credit.as_str());
    clip.text(pos2(rect.left() + 12.0, rect.top() + 147.0), Align2::LEFT_CENTER, credit, FontId::proportional(11.0), Color32::from_white_alpha(170));
    if let Some(palette) = colours {
        for (i, c) in palette.into_iter().enumerate() {
            let at = pos2(rect.left() + 19.0 + 17.0 * i as f32, rect.bottom() - 16.0);
            p.circle_filled(at, 6.5, rgb(c));
            p.circle_stroke(at, 6.5, Stroke::new(1.0_f32, Color32::from_white_alpha(90)));
        }
    }
    let star = Rect::from_center_size(rect.right_bottom() - vec2(20.0, 16.0), vec2(26.0, 26.0));
    let kept = shelf::get(|s| s.keeps(set));
    let s = ui.interact(star, r.id.with("star"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    ui.painter().text(star.center(), Align2::CENTER_CENTER, if kept { icon::STAR } else { icon::STAR_OUTLINE }, icon_font(16.0), if kept { Color32::from_rgb(255, 205, 80) } else { Color32::from_white_alpha(200) });
    s.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, kept, tr("Favourite")));
    if s.clicked() {
        shelf::edit(|s| s.keep(set));
    }
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &set.name));
    r.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// The set that was clicked: a whole profile card with it, and what to do.
fn open_ui(ui: &mut Ui, t: &Theme, studio: &mut Studio, set: &Set, wear: &mut Option<Scheme>, use_it: &mut Option<Set>) -> Vec<Job> {
    let mut jobs = Vec::new();
    let mut close = false;
    type Held = (egui::TextureId, [u32; 2], egui::TextureId);
    let here = |p: &Option<Pic>| match p.as_ref().and_then(|p| studio.pictures.get(&p.thumb)) {
        Some(Shown::Here { texture, size, made, .. }) => Some((texture.id(), *size, made.id())),
        _ => None,
    };
    // (Yours, in a set without one.)
    let mine = studio.mine.as_ref().filter(|_| set.avatar.is_none()).map(|m| (m.texture.id(), m.size, m.made.id()));
    let avatar: Option<Held> = here(&set.avatar).or(mine);
    let banner = here(&set.banner).filter(|_| studio.banner_fits(set)).map(|b| (b.0, b.1)).or(avatar.map(|a| (a.2, [340, 120])));
    let colours = studio.set_colours(set);
    let palette = colours.unwrap_or([[16, 17, 24], [60, 64, 90], [90, 96, 130], [225, 228, 238]]);
    let mood = model::moods_for(palette[1])[0].0;
    ui.add_space(8.0);
    Frame::none().fill(t.bg_hover).rounding(12.0).inner_margin(Margin::same(14.0)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 18.0;
            let (rect, _) = ui.allocate_exact_size(vec2(300.0, 232.0), Sense::hover());
            let look = model::ProfileLook { colors: model::CardColors::Own, own: [palette[1], palette[2]], ..model::ProfileLook::default() };
            let pair = super::card_colors(&look, None).map(|c| c.map(rgb));
            ui.painter().add(super::card(ui.ctx(), rect, 16.0.into(), &look, pair, t.surface_high));
            let top = rect.shrink(2.0).with_max_y(rect.top() + 106.0);
            let corners = egui::Rounding { nw: 14.0, ne: 14.0, sw: 0.0, se: 0.0 };
            match banner {
                Some((texture, size)) => cover(ui, top, corners, texture, size, false),
                None => drop(ui.painter().add(super::banner(top, corners, pair.unwrap_or([t.accent; 2])))),
            }
            let av = Rect::from_min_size(rect.min + vec2(16.0, 62.0), vec2(84.0, 84.0));
            if let Some((texture, size, _)) = avatar {
                cover(ui, av, 42.0, texture, size, true);
                ui.painter().add(super::outline(av, 42.0.into(), 3.0, [rgb(palette[1]), rgb(palette[2])].map(|c| c.lerp_to_gamma(Color32::WHITE, 0.35))));
            }
            let p = ui.painter().with_clip_rect(rect.shrink(12.0));
            p.text(pos2(rect.left() + 18.0, rect.top() + 170.0), Align2::LEFT_CENTER, tr(&set.name), bold_font(18.0), Color32::WHITE);
            p.text(pos2(rect.left() + 18.0, rect.top() + 192.0), Align2::LEFT_CENTER, tr("A preview with these colours"), FontId::proportional(12.5), Color32::from_white_alpha(190));
            for (i, c) in palette.into_iter().enumerate() {
                let at = pos2(rect.left() + 27.0 + 24.0 * i as f32, rect.bottom() - 20.0);
                p.circle_filled(at, 9.0, rgb(c));
                p.circle_stroke(at, 9.0, Stroke::new(1.0_f32, Color32::from_white_alpha(110)));
            }
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                ui.set_width(ui.available_width());
                let ready = colours.is_some();
                if Button::primary("Apply the set").size(Size::Sm).enabled(ready && studio.using.is_none()).show(ui, t).clicked() {
                    *wear = colours;
                    *use_it = Some(set.clone());
                }
                note(ui, t, "Colours all of RustCord, and puts the pictures in Discord's profile editor. Others see them once you press Save there.");
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                    let small = small_button;
                    if small("Only the colours").enabled(ready).show(ui, t).clicked() {
                        *wear = colours;
                        }
                    if small("Only my profile").enabled(ready && studio.using.is_none()).show(ui, t).clicked() {
                        *use_it = Some(set.clone());
                    }
                    // (A picture from this computer has no address to keep.)
                    let kept = shelf::get(|s| s.keeps(set));
                    if set.avatar.is_some() && small(if kept { "★ Saved" } else { "☆ Save set" }).show(ui, t).clicked() {
                        shelf::edit(|s| s.keep(set));
                    }
                    if small("Find similar").enabled(ready).show(ui, t).clicked() {
                        jobs.extend(similar(studio, set, colours));
                    }
                    if small("Another banner").enabled(!set.options.is_empty() && avatar.is_some()).show(ui, t).clicked() {
                        studio.open = Some(next_banner(set));
                    }
                    if small("Search on Pinterest").show(ui, t).clicked() {
                        studio.pins.go = Some(pins::search_page(&set.name));
                        studio.pins.open = true;
                    }
                    close = small("Close").show(ui, t).clicked();
                });
                ui.label(RichText::new(trf("Falling shapes that go with it: {name}", &[("name", &tr(mood))])).size(12.5).color(t.text_muted));
                if !studio.banner_fits(set) {
                    note(ui, t, "The banner is made of the picture itself, so that it goes with it.");
                }
                let banner = Some(&set.banner).filter(|_| studio.banner_fits(set)).unwrap_or(&None);
                for (what, pic) in [("Avatar", &set.avatar), ("Banner", banner)] {
                    let Some(pic) = pic else { continue };
                    if let Some(Shown::Gone(e)) = studio.pictures.get(&pic.thumb) {
                        ui.label(RichText::new(format!("{}: {}", tr(what), tr(e))).size(12.5).color(t.danger));
                    }
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        ui.label(RichText::new(format!("{}: {}", tr(what), pic.credit)).size(12.0).color(t.text_muted));
                        if pic.page.starts_with("https://") && ui.add(egui::Label::new(RichText::new(tr("Source")).size(12.0).color(t.text_link)).sense(Sense::click())).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(&pic.page));
                        }
                    });
                }
                if studio.using.is_some() {
                    note(ui, t, "Getting the pictures…");
                }
            });
        });
    });
    if close {
        studio.open = None;
    }
    jobs
}

/// Characters of the same show; for a picture of yours, those in its colours.
fn similar(studio: &mut Studio, set: &Set, colours: Option<Scheme>) -> Vec<Job> {
    let Some(tag) = set.tags.iter().rev().find(|t| *t != "anime" && set.avatar.is_some()) else {
        return studio.like_mine(false);
    };
    let jobs = studio.by_name(tag);
    studio.near = colours;
    jobs
}

/// The banner after this one: the made one, then each of the shows', and round again.
fn next_banner(set: &Set) -> Set {
    let now = set.banner.as_ref().filter(|_| set.chosen).and_then(|b| set.options.iter().position(|o| o == b));
    let next = match now {
        Some(i) => set.options.get(i + 1),
        // (The first press: from whatever is there to one picked by hand.)
        None => set.options.first(),
    };
    Set { banner: next.cloned(), chosen: next.is_some(), ..set.clone() }
}

/// Pinterest, on the studio's first page.
fn pinterest_card(ui: &mut Ui, t: &Theme, studio: &mut Studio) {
    ui.add_space(8.0);
    Frame::none().fill(Color32::from_rgb(0xe6, 0x00, 0x23).gamma_multiply(0.22)).rounding(12.0).inner_margin(Margin::same(12.0)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let (dot, _) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::hover());
            ui.painter().circle_filled(dot.center(), 17.0, Color32::from_rgb(0xe6, 0x00, 0x23));
            ui.painter().text(dot.center(), Align2::CENTER_CENTER, "P", bold_font(19.0), Color32::WHITE);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                ui.label(RichText::new(tr("Pick from Pinterest: sign in, search, press a picture, and its whole set is made.")).size(13.5).color(t.header_primary));
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if Button::primary("Open Pinterest").size(Size::Sm).show(ui, t).clicked() {
                        studio.pins.go = Some(pins::search_page(&studio.typed));
                        (studio.pins.open, studio.pins.error) = (true, None);
                    }
                    if small_button("In the browser").show(ui, t).on_hover_text(tr("Copy a picture's address there and paste it into the search here.")).clicked() {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(pins::search_page(&studio.typed)));
                    }
                });
            });
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn character(name: &str, adult: bool) -> Value {
        json!({ "name": { "full": name }, "image": { "large": format!("https://s4.anilist.co/{name}.png") }, "siteUrl": "https://anilist.co/character/1",
            "media": { "nodes": [
                { "title": { "romaji": "Jujutsu", "english": null }, "bannerImage": null, "isAdult": adult, "siteUrl": "https://anilist.co/anime/1" },
                { "title": { "english": "JJK 0" }, "bannerImage": "https://s4.anilist.co/b.jpg", "isAdult": adult, "siteUrl": "https://anilist.co/anime/2" } ] } })
    }

    #[test]
    fn a_character_comes_with_a_banner_of_their_show() {
        let v = json!({ "data": { "people": { "characters": [character("Gojo", false), character("Hidden", true), { "name": { "full": "Nobody" }, "image": { "large": "https://s4.anilist.co/default.jpg" } }] } } });
        let sets = from_anilist(&v);
        assert_eq!(sets.len(), 1, "adult ones and those without a picture aren't shown");
        assert_eq!(sets[0].name, "Gojo");
        assert_eq!(sets[0].banner.as_ref().unwrap().full, "https://s4.anilist.co/b.jpg");
        assert_eq!(sets[0].avatar.as_ref().unwrap().credit, "AniList · Jujutsu");
        assert_eq!(sets[0].tags, ["Gojo", "Jujutsu", "anime"]);
        assert!(from_anilist(&json!({ "errors": [] })).is_empty());
        assert_eq!(sets[0].options.len(), 1);
        for q in [Want::Trending, Want::Loved(2), Want::Genre("Horror"), Want::Tag("Space"), Want::Banners(1), Want::Named("Gojo \"x\"")] {
            let q = anilist(q);
            let text = q["query"].as_str().unwrap();
            assert_eq!(text.matches('{').count(), text.matches('}').count(), "{text}");
            assert_eq!(text.matches('(').count(), text.matches(')').count(), "{text}");
        }
        assert_eq!(anilist(Want::Named("Gojo \"x\""))["variables"]["q"], "Gojo \"x\"", "what is typed is never part of the question");
    }

    #[test]
    fn pictures_have_their_license_and_the_sharp_ones_come_first() {
        let one = |n: &str, w: u32, mature: bool| json!({ "url": format!("https://x.org/{n}.jpg"), "thumbnail": format!("https://api.openverse.org/{n}/thumb/"), "width": w, "height": w, "creator": "Ann", "license": "by-sa", "license_version": "2.0", "foreign_landing_url": "https://x.org/page", "mature": mature });
        let v = json!({ "results": [one("small", 300, false), one("no", 900, true), one("big", 1500, false), { "url": "http://plain.org/a.jpg" }] });
        let pics = from_openverse(&v);
        assert_eq!(pics.iter().map(|p| p.full.as_str()).collect::<Vec<_>>(), ["https://x.org/big.jpg", "https://x.org/small.jpg"]);
        assert_eq!(pics[0].credit, "Ann · CC BY-SA 2.0");
        assert!(openverse("a&b=c", true).unwrap().contains("q=a%26b%3Dc"));
    }

    #[test]
    fn a_scene_counts_only_when_it_is_surely_the_one() {
        assert_eq!(from_trace(&json!({ "result": [{ "anilist": 113415, "similarity": 0.97 }] })), Some((113415, 0.97)));
        assert_eq!(from_trace(&json!({ "result": [{ "anilist": 1, "similarity": 0.6 }] })), None);
        assert_eq!(from_trace(&json!({ "result": [] })), None);
    }

    #[test]
    fn a_picture_is_put_in_words_by_what_is_in_it() {
        let of = |f: &dyn Fn(usize, usize) -> [u8; 3]| {
            let pixels = egui::ColorImage { size: [64, 64], pixels: (0..64 * 64).map(|i| { let [r, g, b] = f(i % 64, i / 64); Color32::from_rgb(r, g, b) }).collect() };
            let raw: Vec<u8> = pixels.pixels.iter().flat_map(|p| p.to_array()).collect();
            words(crate::palette::scheme(&raw, 64, 64), &pixels)
        };
        let navy = of(&|x, _| if x < 48 { [12, 16, 70] } else { [40, 60, 160] });
        assert!(navy.contains(&"dark") && navy.contains(&"blue") && navy.contains(&"illustration"), "{navy:?}");
        let noise = of(&|x, y| { let n = ((x * 7919 + y * 104_729) % 97) as u8; [200 + n / 2, 190 + n / 2, 195 + n / 2] });
        assert!(noise.contains(&"light") && !noise.contains(&"illustration"), "{noise:?}");
        let red = of(&|_, y| if y < 40 { [230, 20, 30] } else { [250, 60, 40] });
        assert!(red.contains(&"red") && red.contains(&"neon"), "{red:?}");
    }

    #[test]
    fn a_banner_is_the_shows_only_where_it_goes_with_the_picture() {
        let ctx = egui::Context::default();
        let mut s = Studio::default();
        let pic = |n: &str| Pic { thumb: n.into(), full: n.into(), ..Pic::default() };
        let mut here = |n: &str, c: Rgb| {
            let t = || ctx.load_texture("t", egui::ColorImage::new([1, 1], Color32::BLACK), Default::default());
            s.pictures.insert(n.into(), Shown::Here { texture: t(), size: [1, 1], colours: crate::palette::scheme(&[c[0], c[1], c[2], 255], 1, 1), made: t() });
        };
        here("red", [210, 40, 50]);
        here("wine", [170, 30, 60]);
        here("green", [40, 170, 70]);
        let set = |b: &str| Set { avatar: Some(pic("red")), banner: Some(pic(b)), options: vec![pic("wine"), pic("green")], ..Set::default() };
        assert!(s.banner_fits(&set("wine")) && !s.banner_fits(&set("green")));
        assert!(!s.banner_fits(&set("still coming")));
        // By hand every one can be had, and after the last the made one again.
        let one = next_banner(&set("green"));
        let two = next_banner(&one);
        assert_eq!((one.banner.as_ref(), two.banner.as_ref()), (Some(&pic("wine")), Some(&pic("green"))));
        assert!(s.banner_fits(&two) && next_banner(&two).banner.is_none());

        // In the order of colours, once all are here; what isn't near goes last.
        s.found = vec![set("wine"), Set { avatar: Some(pic("green")), ..Set::default() }, Set { avatar: Some(pic("gone")), ..Set::default() }];
        s.near = Some(crate::palette::scheme(&[30, 180, 60, 255], 1, 1));
        s.settle();
        assert_eq!(s.found.len(), 3, "one is still on its way");
        s.pictures.insert("gone".into(), Shown::Gone(String::new()));
        s.settle();
        assert_eq!(s.found.iter().map(|f| f.avatar.as_ref().unwrap().full.as_str()).collect::<Vec<_>>(), ["green", "red"]);
    }

    #[test]
    fn a_tall_picture_keeps_its_face_and_a_banner_its_shape() {
        assert_eq!(crop([230, 345], false), [0, 13, 230, 230]);
        assert_eq!(crop([1920, 1080], false), [420, 0, 1080, 1080]);
        let [_, _, w, h] = crop([1900, 400], true);
        assert!((w as f32 / h as f32 - 17.0 / 6.0).abs() < 0.02);
        let mut png = std::io::Cursor::new(Vec::new());
        image::RgbImage::from_pixel(2000, 1000, image::Rgb([9, 90, 200])).write_to(&mut png, image::ImageFormat::Png).unwrap();
        let out = image::load_from_memory(&fitted(png.get_ref(), true).unwrap()).unwrap();
        assert!(out.width() == 1360 && (out.height() as i32 - 480).abs() <= 1, "{}x{}", out.width(), out.height());
        assert!(fitted(b"no picture", false).is_err());
    }

    #[test]
    fn an_answer_to_an_older_search_is_not_shown() {
        let mut s = Studio::default();
        let jobs = s.by_name("Gojo");
        let Job::Ask { tag, .. } = &jobs[0] else { panic!() };
        let v = json!({ "data": { "people": { "characters": [character("Gojo", false)] } } });
        s.by_name("Sukuna");
        s.answered(tag, Ok(v), &mut Vec::new());
        assert!(s.found.is_empty());
        // Asked again soon, it is known already: AniList isn't asked twice.
        let again = s.by_name("Gojo");
        assert!(again.iter().all(|j| !matches!(j, Job::Ask { tag, .. } if tag.contains("anilist"))));
        assert_eq!(s.found.len(), 1);
    }
}
