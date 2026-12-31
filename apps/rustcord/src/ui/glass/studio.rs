//! Smart Profile Studio: finds pictures for a profile, by name or by a picture
//! of yours, and makes sets of them that belong together: an avatar, a banner,
//! and colours for all of RustCord.
//!
//! A set is never put together by chance, and its banner is never its avatar
//! again: it is the show's the character is from, or another picture of the same
//! search, whichever is nearest to the avatar's colours. For a picture of yours
//! the banners are looked for by its colours, and make a set with it each. The
//! pictures stay where they are: a set keeps their addresses and where they come
//! from. The sources are public ones that need no account (AniList for
//! characters and shows, Wallhaven for drawings and wallpapers, Openverse for
//! photographs, trace.moe for "which anime is this"), and Pinterest's own
//! website in a page (`pins.rs`).

use super::model::{self, hsl, Rgb};
use super::eyes::{self, Gist};
use super::net::{self, Answer, Body, Job, Thumb};
use super::pins::{self, Pins};
use super::control::dress;
use super::picker::Ask;
use super::shelf::Place;
use super::{rgb, shelf};
use discord::Id as Sku;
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
    /// What was written with it, and the channel it was sent in.
    #[serde(skip)]
    pub(super) said: String,
}

impl Set {
    pub fn same(&self, other: &Set) -> bool {
        let of = |p: &Option<Pic>| p.as_ref().map(|p| p.full.clone());
        of(&self.avatar) == of(&other.avatar) && of(&self.banner) == of(&other.banner)
    }

    /// Its links end after a day, as Discord's do: not one to keep.
    pub fn fades(&self) -> bool {
        self.pics().any(|p| p.full.contains(".discordapp."))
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

/// A picture of yours to search with.
struct Mine {
    texture: egui::TextureHandle,
    size: [u32; 2],
    colours: Scheme,
    /// A banner made of it.
    made: egui::TextureHandle,
    /// What it is like, as words to search for.
    words: Vec<&'static str>,
    /// What it is of, once it was looked at (see `eyes.rs`), and in words.
    sense: Option<Gist>,
    seen: Vec<&'static str>,
    /// As it is sent, if "Which anime is this?" is asked: a small JPEG.
    jpeg: std::sync::Arc<[u8]>,
    file: Vec<u8>,
}

struct Folder {
    at: std::path::PathBuf,
    all: usize,
    found: Vec<(String, Gist)>,
    done: bool,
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
    pub(super) errors: Vec<String>,
    /// Banners of what was searched for: as good as nearer in colour.
    kin: HashSet<String>,
    /// The list was put in the order of `near`.
    settled: bool,
    /// A first ordering by colour was done, before the slow look at each picture.
    roughed: bool,
    /// Photographs were asked for too, because nobody is called that.
    photos: bool,
    /// What the list is of, to ask for more of it, and how much there is.
    asked: Asked,
    page: u8,
    /// Wide pictures of the same search, kept as banners to try by hand.
    pool: Vec<Pic>,
    /// Pinterest, in a page.
    pub(super) pins: Pins,
    pictures: HashMap<String, Shown>,
    /// What they are of, if the model for that is here (`sees`); and how much
    /// of it is, while it is on its way.
    pub(super) senses: HashMap<String, Option<Gist>>,
    sees: bool,
    model: Option<f32>,
    /// The pictures of a folder of this computer.
    folder: Option<Folder>,
    /// Answers of the last minutes: the same search isn't sent twice.
    answers: HashMap<String, (Instant, Value)>,
    open: Option<Set>,
    mine: Option<Mine>,
    /// The address of a picture that is to become `mine`.
    link: Option<String>,
    /// Pictures on their way to the profile editor: which, and those here.
    using: Option<(Set, HashMap<String, Result<Vec<u8>, String>>)>,
    started: bool,
    /// The picture channels of your servers, and how reading them goes.
    rooms: Vec<Room>,
    /// Those of this server only.
    only: Option<Sku>,
    /// The one that is asked now, and how many more this time.
    reading: Option<usize>,
    left: usize,
    /// How long the list was when more was last asked for.
    had: usize,
    /// What is looked for in them, and what that is among pictures.
    sought: Option<(String, Option<Gist>)>,
}

/// A channel of a server you are in, read from its newest message back.
struct Room {
    id: Sku,
    guild: Sku,
    name: String,
    before: Option<Sku>,
    pages: u8,
    done: bool,
}

/// Tag of a channel's messages, asked for the sets in them.
const ROOM_TAG: &str = "studio-room:";
/// So many channels are read at a press, one after another.
const ROOMS: usize = 6;

const KEEP_ANSWERS: Duration = Duration::from_secs(600);
/// Pictures kept in memory: a few pages of results.
const MOST_PICTURES: usize = 420;
/// How often "More pictures" gives more.
const MOST_PAGES: u8 = 40;
/// Pictures of your servers that are looked at for what was typed, and banners
/// of theirs kept to go with pictures.
const MOST_SOUGHT: usize = 180;
const MOST_BANNERS: usize = 60;
/// Banners kept to go with pictures, in all.
const MOST_POOL: usize = 120;

/// What a list is of.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Asked {
    /// What cannot be continued.
    #[default]
    Once,
    Recommended,
    /// What the title says.
    Named,
    /// Of [`SHELVES`].
    Shelf(usize),
    /// Like the picture of yours; or banners for it.
    Mine { banners: bool },
    /// The folder of this computer.
    Folder,
    /// The picture channels of your servers.
    Servers,
}

/// What AniList is asked for.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Want<'a> {
    Named(&'a str),
    /// What is watched most now.
    Trending,
    /// The best liked characters, 50 at a time.
    Loved,
    /// Shows about something, by AniList's genres or tags.
    Genre(&'a str),
    Tag(&'a str),
    /// The best known shows, for their banners.
    Banners,
}

/// Ready searches, and what Wallhaven is asked for them. A colour: the best
/// liked characters in it.
enum Shelf {
    Ask(Want<'static>),
    Colour(Rgb),
    /// A thing, not anime: real photos of it (Openverse and Wallhaven).
    Real,
    /// Drawn faces to wear: these tags of Safebooru's, and a kind of nekos.best's.
    Drawn(&'static str, &'static str),
}

const SHELVES: [(&str, Shelf, &str); 20] = [
    ("Anime boys", Shelf::Drawn("1boy solo portrait", "husbando"), "anime boy"),
    ("Anime girls", Shelf::Drawn("1girl solo portrait", "waifu"), "anime girl"),
    ("Anime couples", Shelf::Drawn("1boy 1girl couple", ""), "anime couple"),
    ("Cat ears", Shelf::Drawn("cat_ears solo portrait", "neko"), "anime cat"),
    ("Trending", Shelf::Ask(Want::Trending), "anime"),
    ("Most loved", Shelf::Ask(Want::Loved), "anime"),
    ("Dark", Shelf::Ask(Want::Genre("Horror")), "dark anime"),
    ("Gaming", Shelf::Ask(Want::Tag("Video Games")), "video games"),
    ("Romance", Shelf::Ask(Want::Genre("Romance")), "anime romance"),
    ("Swords", Shelf::Ask(Want::Tag("Swordplay")), "anime sword"),
    ("Space", Shelf::Real, "galaxy"),
    ("Demons", Shelf::Ask(Want::Tag("Demons")), "demon"),
    ("Cars", Shelf::Real, "sports car"),
    ("Football", Shelf::Real, "football"),
    ("Red", Shelf::Colour([215, 35, 45]), "anime"),
    ("Blue", Shelf::Colour([50, 100, 225]), "anime"),
    ("Purple", Shelf::Colour([140, 70, 215]), "anime"),
    ("Green", Shelf::Colour([50, 165, 85]), "anime"),
    ("Pink", Shelf::Colour([240, 130, 180]), "anime"),
    ("Black and white", Shelf::Colour([128, 128, 130]), "anime"),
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

fn anilist(want: Want, page: u8) -> Value {
    let characters = |most: u8, media: u8, how: &str| format!("Page(page:{page},perPage:{most}){{characters({how}){{name{{full}} image{{large}} siteUrl media(perPage:{media},sort:[POPULARITY_DESC]){{nodes{{{MEDIA}}}}}}}}}");
    let shows = |most: u8, how: &str| format!("Page(page:{page},perPage:{most}){{media({how},isAdult:false){{{MEDIA} {LEAD}}}}}");
    match want {
        Want::Trending => json!({ "query": format!("{{shows:{}}}", shows(24, "type:ANIME,sort:[TRENDING_DESC]")) }),
        Want::Loved => json!({ "query": format!("{{people:{}}}", characters(50, 3, "sort:[FAVOURITES_DESC]")) }),
        Want::Genre(g) => json!({ "query": format!("query($q:String){{shows:{}}}", shows(30, "type:ANIME,genre:$q,sort:[POPULARITY_DESC]")), "variables": { "q": g } }),
        Want::Tag(t) => json!({ "query": format!("query($q:String){{shows:{}}}", shows(30, "type:ANIME,tag:$q,sort:[POPULARITY_DESC]")), "variables": { "q": t } }),
        Want::Banners => json!({ "query": format!("{{shows:{}}}", shows(40, "type:ANIME,sort:[POPULARITY_DESC]")) }),
        Want::Named(name) => json!({
            "query": format!("query($q:String){{people:{} shows:{}}}", characters(20, 6, "search:$q,sort:[SEARCH_MATCH,FAVOURITES_DESC]"), shows(6, "search:$q")),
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
        sets.push(Set { chosen: false, said: String::new(), options, tags: [name.clone(), from, "anime".into()].into_iter().filter(|t| !t.is_empty()).collect(), name, avatar: Some(avatar), banner });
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

pub(super) fn openverse(words: &str, wide: bool) -> Option<String> {
    let shape = if wide { "wide" } else { "square" };
    reqwest::Url::parse_with_params("https://api.openverse.org/v1/images/", [("q", words), ("page_size", "20"), ("aspect_ratio", shape), ("size", "large"), ("mature", "false")]).ok().map(Into::into)
}

/// The pictures in Openverse's answer, the sharpest first.
pub(super) fn from_openverse(v: &Value) -> Vec<Pic> {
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

/// The colours Wallhaven searches by.
const WALL_COLOURS: [u32; 29] = [
    0x660000, 0x990000, 0xcc0000, 0xcc3333, 0xea4c88, 0x993399, 0x663399, 0x333399, 0x0066cc, 0x0099cc, 0x66cccc, 0x77cc33, 0x669900, 0x336600, 0x666600, 0x999900, 0xcccc33, 0xffff00, 0xffcc33, 0xff9900, 0xff6600, 0xcc6633, 0x996633, 0x663300, 0x000000, 0x999999, 0xcccccc, 0xffffff, 0x424153,
];

/// A search of Wallhaven's, only of what is fit for everybody and without
/// photographs of people. `wide`: for banners, else for avatars.
pub(super) fn wallhaven(words: &str, wide: bool, colour: Option<Rgb>, page: u8) -> Option<String> {
    let one = |c: [u8; 3]| crate::palette::scheme(&[c[0], c[1], c[2], 255], 1, 1);
    let near = colour.map(one).and_then(|c| {
        let apart = |k: &u32| crate::palette::apart(c, one([(k >> 16) as u8, (k >> 8) as u8, *k as u8]));
        WALL_COLOURS.into_iter().min_by(|a, b| apart(a).total_cmp(&apart(b)))
    });
    let (colour, page) = (near.map_or(String::new(), |c| format!("{c:06x}")), page.to_string());
    // (For a style the best liked; for a name what is most about it.)
    let sorting = if colour.is_empty() && !SHELVES.iter().any(|s| s.2 == words) { "relevance" } else { "favorites" };
    let ask = [("q", words), ("categories", "110"), ("purity", "100"), ("ratios", if wide { "16x9" } else { "portrait" }), ("atleast", if wide { "1920x1080" } else { "" }), ("sorting", sorting), ("page", &page), ("colors", &colour)];
    reqwest::Url::parse_with_params("https://wallhaven.cc/api/v1/search", ask.into_iter().filter(|a| !a.1.is_empty())).ok().map(Into::into)
}

/// The pictures in Wallhaven's answer that aren't too big to use.
/// Underage-sexual tags that must never be shown, beyond Safebooru's own
/// safe-only rating; a post with any of these is dropped.
const UNSAFE_TAGS: [&str; 6] = ["loli", "shota", "lolicon", "shotacon", "toddlercon", "child"];

/// Safebooru (anime art, safe-rated only), the best-scored first — so a search
/// brings the pictures people liked most. Tags are joined with a space (AND).
pub(super) fn safebooru(tags: &str, page: u8) -> Option<String> {
    let tags = tags.trim();
    if tags.is_empty() {
        return None;
    }
    // The best liked first; never the tags above, even safe-rated.
    let q = format!("{tags} sort:score:desc {}", UNSAFE_TAGS.map(|t| format!("-{t}")).join(" "));
    let pid = page.saturating_sub(1).to_string();
    let ask = [("page", "dapi"), ("s", "post"), ("q", "index"), ("json", "1"), ("limit", "60"), ("pid", &pid), ("tags", &q)];
    reqwest::Url::parse_with_params("https://safebooru.org/index.php", ask).ok().map(Into::into)
}

/// The pictures in Safebooru's answer: safe-rated, never underage-sexual.
pub(super) fn from_safebooru(v: &Value) -> Vec<Pic> {
    v.as_array().into_iter().flatten()
        // (It says "general" for what it called "safe".)
        .filter(|p| matches!(p["rating"].as_str().unwrap_or("safe"), "safe" | "general"))
        .filter(|p| {
            let tags = p["tags"].as_str().unwrap_or_default();
            !tags.split(' ').any(|w| UNSAFE_TAGS.contains(&w))
        })
        .filter_map(|p| {
            // (The directory comes as a number, too.)
            let (dir, img) = (p["directory"].as_str().map(str::to_owned).or_else(|| p["directory"].as_u64().map(|d| d.to_string()))?, p["image"].as_str()?);
            if dir.is_empty() || img.is_empty() {
                return None;
            }
            let url = format!("https://safebooru.org/images/{dir}/{img}");
            let page = format!("https://safebooru.org/index.php?page=post&s=view&id={}", p["id"].as_u64().unwrap_or(0));
            if !super::bio::is_picture(&url) {
                return None;
            }
            // (The drawing itself can be very large: a card has a smaller one, where there is.)
            let thumb = https(&p["sample_url"]).filter(|_| p["sample"] == true).unwrap_or_else(|| url.clone());
            Some(Pic { thumb, full: url, page, credit: "Safebooru".into() })
        })
        .collect()
}

fn from_nekos(v: &Value) -> Vec<Pic> {
    let of = |p: &Value| {
        let url = https(&p["url"])?;
        let by = p["artist_name"].as_str().filter(|a| !a.is_empty()).map_or("nekos.best".to_owned(), |a| format!("{a} · nekos.best"));
        Some(Pic { thumb: url.clone(), full: url, page: https(&p["source_url"]).unwrap_or_default(), credit: by })
    };
    v["results"].as_array().into_iter().flatten().filter_map(of).collect()
}

pub(super) fn from_wallhaven(v: &Value) -> Vec<Pic> {
    let pics = v["data"].as_array().into_iter().flatten().filter(|p| p["purity"] == "sfw" && p["file_size"].as_u64().unwrap_or(0) < 15 << 20);
    pics.filter_map(|p| Some(Pic { thumb: https(&p["thumbs"]["original"])?, full: https(&p["path"])?, page: text(&p["url"]), credit: "Wallhaven".into() })).collect()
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
    let raw = crate::palette::scheme(small.as_raw(), small.width() as usize, small.height() as usize);
    let [a, b] = crate::palette::harmonious(raw);
    let colours = [raw[0], a, b, raw[3]];
    let mut out = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(net::made_banner(&picture, colours, 1360)).write_with_encoder(image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 93)).map_err(|e| e.to_string())?;
    Ok(out.into_inner())
}

// ---- searching ---------------------------------------------------------------

impl Studio {
    /// How much of the model that sees pictures is here, while it comes.
    pub(super) fn model_on_way(&self) -> Option<f32> {
        self.model
    }
    pub(super) fn model_comes(&mut self) {
        self.model = Some(0.0);
    }

    fn start(&mut self, title: String) {
        self.turn += 1;
        self.title = title;
        self.view = View::Found;
        (self.found, self.errors) = (Vec::new(), Vec::new());
        self.waiting.clear();
        self.near = None;
        self.settled = false;
        self.roughed = false;
        self.kin.clear();
        self.photos = false;
        self.open = None;
        self.started = true;
        (self.asked, self.page) = (Asked::Once, 1);
        self.rooms.clear();
        (self.reading, self.left) = (None, 0);
        self.pool.clear();
        self.sees = eyes::here();
    }

    /// The picture is here, and was looked at if it can be; or it won't come.
    fn known(&self, p: &Pic) -> bool {
        match self.pictures.get(&p.thumb) {
            Some(Shown::Here { .. }) => !self.sees || self.senses.contains_key(&p.thumb),
            Some(Shown::Gone(_)) => true,
            _ => false,
        }
    }

    /// How far a picture is from another by what is in them; nothing without a
    /// look at both.
    fn unlike(&self, a: Option<&Gist>, b: &Pic) -> f64 {
        let b = self.senses.get(&b.thumb).and_then(Option::as_ref);
        a.zip(b).map_or(0.0, |(a, b)| 1.9 * f64::from(1.0 - eyes::alike(a, b)))
    }

    /// What is searched for now, in words: what was typed, else what is in the
    /// picture of yours.
    fn about(&self) -> String {
        let typed = self.typed.trim();
        if !typed.is_empty() && !typed.starts_with("https://") {
            return typed.to_owned();
        }
        let Some(m) = &self.mine else { return String::new() };
        let words: Vec<_> = if m.seen.is_empty() { m.words.iter() } else { m.seen.iter() }.copied().filter(|w| !matches!(*w, "photograph" | "digital art")).take(4).collect();
        words.join(" ")
    }

    /// The folder's pictures: those like what was typed, and like the picture of
    /// yours, first; or those called that.
    fn from_folder(&self) -> Vec<Set> {
        let Some(f) = &self.folder else { return Vec::new() };
        let typed = self.typed.trim().to_lowercase();
        let meant = eyes::meant(&typed);
        let mine = self.mine.as_ref().and_then(|m| m.sense.clone());
        let mut all: Vec<(f32, &String)> = f.found.iter().map(|(url, s)| {
            let by = |to: &Option<Gist>, k: f32| to.as_ref().map_or(0.0, |t| eyes::alike(t, s) * k);
            let called = !typed.is_empty() && url.rsplit(['/', '\\']).next().is_some_and(|n| n.to_lowercase().contains(&typed));
            // (Words lie far from pictures: their differences are small ones.)
            (by(&meant, 3.0) + by(&mine, 1.0) + f32::from(u8::from(called)), url)
        }).collect();
        all.sort_by(|a, b| b.0.total_cmp(&a.0));
        all.into_iter().take(60 * usize::from(self.page)).map(|(_, url)| {
            let name = std::path::Path::new(url).file_stem().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
            Set { avatar: Some(Pic { thumb: url.clone(), full: url.clone(), page: String::new(), credit: "My computer".to_owned() }), name, ..Set::default() }
        }).collect()
    }

    /// A new list, of what can be asked for again.
    fn begin(&mut self, title: &str, asked: Asked) -> Vec<Job> {
        self.had = 0;
        self.start(title.to_owned());
        self.asked = asked;
        self.ask()
    }

    fn more(&mut self) -> Vec<Job> {
        self.page += 1;
// (Those in the order of colours are put in it anew.)
        self.settled = false;
        self.roughed = false;
        self.ask()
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

    fn ask_anilist(&mut self, jobs: &mut Vec<Job>, what: &str, want: Want) {
        self.question(jobs, what, "https://graphql.anilist.co".into(), Body::Json(anilist(want, self.page)));
    }

    /// `what`: "tall" ones for the list, a "pool" of banners for it, or "walls",
    /// each a set with the picture of yours.
    fn ask_wallhaven(&mut self, jobs: &mut Vec<Job>, what: &str, words: &str, colour: Option<Rgb>) {
        if let Some(url) = wallhaven(words, what != "tall", colour, self.page) {
            self.question(jobs, what, url, Body::None);
        }
    }

    /// Drawn faces, another twenty every time.
    fn ask_nekos(&mut self, jobs: &mut Vec<Job>, kind: &str) {
        if !kind.is_empty() {
            // (Always the same address: the page is only for the answers kept.)
            self.question(jobs, "nekos", format!("https://nekos.best/api/v2/{kind}?amount=20#page={}", self.page), Body::None);
        }
    }

    /// By name: characters, shows and drawings; photographs only if nobody is
    /// called that.
    fn by_name(&mut self, name: &str) -> Vec<Job> {
        self.begin(name.trim(), Asked::Named)
    }

    /// What was typed, where searches go.
    fn search(&mut self, typed: &str) -> Vec<Job> {
        match shelf::get(|s| s.place) {
            Place::Pinterest => {
                self.pins.show(pins::search_page(typed, false), false);
                Vec::new()
            }
            Place::Web => self.by_name(typed),
            Place::Here => self.begin("Pictures on this computer", Asked::Folder),
            Place::Servers => self.from_servers(typed),
        }
    }

    /// Profiles sent in your servers: all, or those like what was typed first.
    fn from_servers(&mut self, typed: &str) -> Vec<Job> {
        let typed = typed.trim().to_lowercase();
        self.sought = (!typed.is_empty()).then(|| (typed.clone(), eyes::meant(&typed)));
        self.begin("Profiles from my servers", Asked::Servers)
    }

    /// The page of the list that is next.
    fn ask(&mut self) -> Vec<Job> {
        let mut jobs = Vec::new();
        match self.asked {
            Asked::Once => {}
            Asked::Named => {
                let name = self.title.clone();
                self.ask_anilist(&mut jobs, "named", Want::Named(&name));
                self.ask_wallhaven(&mut jobs, "tall", &name, None);
                self.ask_wallhaven(&mut jobs, "pool", &name, None);
                // The best-scored art of this name on Safebooru.
                if let Some(url) = safebooru(&name.to_lowercase().replace(' ', "_"), self.page) {
                    self.question(&mut jobs, "booru", url, Body::None);
                }
            }
            // After what you like most: two of it, and what everybody does.
            Asked::Recommended => {
                let likes = shelf::get(|s| if s.personal { s.favourites(4) } else { Vec::new() });
                let likes: Vec<&String> = likes.iter().filter(|l| *l != "anime").take(2).collect();
                for like in &likes {
                    self.ask_anilist(&mut jobs, "anilist", Want::Named(like));
                    self.ask_wallhaven(&mut jobs, "tall", like, None);
                }
                if likes.is_empty() {
                    self.ask_anilist(&mut jobs, "anilist", Want::Trending);
                }
                self.ask_anilist(&mut jobs, "anilist", Want::Loved);
                if let Some(url) = safebooru("solo portrait", self.page) {
                    self.question(&mut jobs, "booru", url, Body::None);
                }
                self.ask_nekos(&mut jobs, if self.page % 2 == 1 { "husbando" } else { "waifu" });
                self.ask_wallhaven(&mut jobs, "tall", "anime", None);
                self.ask_wallhaven(&mut jobs, "pool", "anime", None);
            }
            Asked::Shelf(i) => {
                let (_, shelf, words) = &SHELVES[i];
                let colour = match shelf {
                    Shelf::Ask(want) => {
                        self.ask_anilist(&mut jobs, "anilist", *want);
                        None
                    }
                    Shelf::Colour(c) => {
                        self.near = Some(crate::palette::scheme(&[c[0], c[1], c[2], 255], 1, 1));
                        self.ask_anilist(&mut jobs, "anilist", Want::Loved);
                        Some(*c)
                    }
                    Shelf::Drawn(tags, kind) => {
                        if let Some(url) = safebooru(tags, self.page) {
                            self.question(&mut jobs, "booru", url, Body::None);
                        }
                        self.ask_nekos(&mut jobs, kind);
                        None
                    }
                    // A thing, not anime: real photos of it only.
                    Shelf::Real => {
                        if let Some(url) = openverse(words, false) {
                            self.question(&mut jobs, "photos", url, Body::None);
                        }
                        None
                    }
                };
                self.ask_wallhaven(&mut jobs, "tall", words, colour);
                self.ask_wallhaven(&mut jobs, "pool", words, colour);
            }
            Asked::Mine { banners } => self.ask_like_mine(banners, &mut jobs),
            Asked::Servers => {
                // (A search looks further back.)
                self.left = if self.sought.is_some() { ROOMS * 2 } else { ROOMS };
                self.ask_wallhaven(&mut jobs, "pool", "anime", None);
            }
            Asked::Folder => {
                self.found = self.from_folder();
                let about = self.about();
                self.ask_wallhaven(&mut jobs, "pool", if about.is_empty() { "anime" } else { &about }, None);
            }
        }
        jobs
    }

    /// Like your picture, the nearest colours first: characters for a drawn one,
    /// photographs for a photograph; or banners for it, a set with each.
    fn like_mine(&mut self, banners: bool) -> Vec<Job> {
        if self.mine.is_none() {
            return Vec::new();
        }
        let jobs = self.begin(if banners { "Sets for your picture" } else { "Like your picture" }, Asked::Mine { banners });
        if banners {
            self.open = self.complete();
        }
        jobs
    }

    fn ask_like_mine(&mut self, banners: bool, jobs: &mut Vec<Job>) {
        let Some(mine) = &self.mine else { return };
        let (words, colours) = (mine.words.clone(), mine.colours);
        self.near = Some(colours);
        let drawn = words.contains(&"illustration");
        if banners {
            // (What it was found by: then its own show's are there too.)
            let name = self.typed.trim().to_owned();
            if !name.is_empty() {
                self.ask_anilist(jobs, "kin", Want::Named(&name));
                self.ask_wallhaven(jobs, "walls", &name, None);
            }
            // By what is in it, where that is known.
            if let Some(m) = self.mine.as_ref().filter(|m| !m.seen.is_empty()) {
                for what in m.seen.clone().into_iter().take(2) {
                    self.ask_wallhaven(jobs, "walls", what, None);
                }
            }
            // By both of the colours that stand out in it.
            for colour in [colours[1], colours[2]] {
                self.ask_wallhaven(jobs, "walls", if drawn { "anime" } else { "" }, Some(colour));
            }
            self.ask_anilist(jobs, "banners", Want::Banners);
            if !drawn {
                if let Some(url) = openverse(&format!("{} wallpaper", words.join(" ")), true) {
                    self.question(jobs, "wide", url, Body::None);
                }
            }
        } else {
            if !drawn {
                let words: Vec<_> = words.into_iter().filter(|w| *w != "aesthetic").collect();
                if let Some(url) = openverse(&format!("{} portrait", words.join(" ")), false) {
                    self.question(jobs, "photos", url, Body::None);
                }
            }
            self.ask_anilist(jobs, "anilist", Want::Loved);
            self.ask_wallhaven(jobs, "tall", "anime", Some(colours[1]));
            self.ask_wallhaven(jobs, "pool", "anime", Some(colours[1]));
            // The best-scored anime art of what is in it, on Safebooru.
            let seen = self.mine.as_ref().map(|m| m.seen.clone()).unwrap_or_default();
            let tags = seen.iter().take(2).copied().chain(["solo"]).collect::<Vec<_>>().join(" ");
            if let Some(url) = safebooru(&tags, self.page) {
                self.question(jobs, "booru", url, Body::None);
            }
        }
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
                        "photos" | "wide" => "Openverse",
                        "tall" | "pool" | "walls" => "Wallhaven",
                        "booru" => "Safebooru",
                        "nekos" => "nekos.best",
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
            "banners" | "kin" => {
                let sets: Vec<Set> = from_anilist(&v).into_iter().filter(|s| s.banner.is_some()).map(|s| Set { avatar: None, ..s }).collect();
                if what == "kin" {
                    self.kin.extend(sets.iter().flat_map(Set::pics).map(|p| p.full.clone()));
                }
                sets
            }
            "pool" => {
                let new = from_wallhaven(&v);
                // (Of a name there may be hardly any.)
                if new.len() < 8 && self.page == 1 && !tag.contains("q=anime&") {
                    self.ask_wallhaven(jobs, "pool", "anime", None);
                }
                self.pool.extend(new);
                // (The oldest go: a long list would keep hundreds of them.)
                while let Some(i) = self.pool.iter().position(|p| !p.full.contains(".discordapp.")).filter(|_| self.pool.len() > MOST_POOL) {
                    self.pool.remove(i);
                }
                Vec::new()
            }
            "tall" => {
                let tags = vec![if self.asked == Asked::Named { self.title.clone() } else { "anime".into() }];
                from_wallhaven(&v).into_iter().map(|p| Set { name: "Wallhaven".into(), tags: tags.clone(), avatar: Some(p), ..Set::default() }).collect()
            }
            "booru" => {
                let tags = vec![if self.asked == Asked::Named { self.title.clone() } else { "anime".into() }];
                from_safebooru(&v).into_iter().map(|p| Set { name: "Safebooru".into(), tags: tags.clone(), avatar: Some(p), ..Set::default() }).collect()
            }
            "nekos" => from_nekos(&v).into_iter().map(|p| Set { name: "nekos.best".into(), tags: vec!["anime".into()], avatar: Some(p), ..Set::default() }).collect(),
            "walls" => from_wallhaven(&v).into_iter().map(|p| Set { name: "Wallhaven".into(), banner: Some(p), ..Set::default() }).collect(),
            "wide" => from_openverse(&v).into_iter().map(|p| Set { name: p.credit.split(" · ").next().unwrap_or_default().to_owned(), banner: Some(p), ..Set::default() }).collect(),
            "photos" => {
                let tags = vec![self.title.clone()];
                from_openverse(&v).into_iter().map(|p| Set { name: p.credit.split(" · ").next().unwrap_or_default().to_owned(), tags: tags.clone(), avatar: Some(p), ..Set::default() }).collect()
            }
            _ => from_anilist(&v),
        };
        if what == "named" && new.is_empty() && !self.photos && self.page == 1 {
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

    /// What came of a channel: whole profiles first.
    fn read(&mut self, i: usize, answer: Result<Value, String>) {
        let room = &mut self.rooms[i];
        room.pages += 1;
        match answer {
            Ok(page) => {
                let messages = page.as_array().map(Vec::as_slice).unwrap_or_default();
                room.before = super::bio::oldest_of(messages);
                room.done = messages.len() < 100 || room.before.is_none();
                let mut new = sent_sets(messages, &format!("# {}", room.name));
                // (One that got a banner here since is the same still.)
                new.retain(|s| !self.found.iter().any(|o| o.same(s) || s.banner.is_none() && o.avatar == s.avatar));
                // Banners sent alone are there for pictures sent alone.
                let loose: Vec<Pic> = new.iter().filter(|s| s.avatar.is_none()).filter_map(|s| s.banner.clone()).filter(|b| !self.pool.contains(b)).collect();
                let room = MOST_BANNERS.saturating_sub(self.pool.iter().filter(|p| p.full.contains(".discordapp.")).count());
                self.pool.splice(0..0, loose.into_iter().take(room));
                self.found.extend(new);
                // Whole profiles, then those that match, then single pictures.
                self.found.sort_by_key(kind_of);
            }
            // (One that can't be read isn't asked again.)
            Err(e) => {
                room.done = true;
                self.errors.push(format!("# {}: {}", room.name, tr(&e)));
            }
        }
    }

    /// Pictures that couldn't be had go, and with them what is only of them.
    fn weed(&mut self) {
        let gone = |p: &Pic| matches!(self.pictures.get(&p.thumb), Some(Shown::Gone(_)));
        if !self.found.iter().any(|s| s.pics().any(gone)) {
            return;
        }
        let mut found = std::mem::take(&mut self.found);
        for s in &mut found {
            if s.banner.as_ref().is_some_and(gone) && s.avatar.is_some() {
                s.options.retain(|o| !gone(o));
                s.banner = s.options.first().cloned();
            }
        }
        found.retain(|s| !self.main(s).is_some_and(gone));
        self.found = found;
    }

    /// A picture that stands alone gets the banner nearest to it, in colour and
    /// in what is on it: of those sent in the same servers, or found with it.
    /// Never its own copy.
    fn pair_up(&mut self) {
        if self.reading.is_some() || self.left > 0 || !self.waiting.is_empty() || !self.pool.iter().all(|p| self.known(p)) {
            return;
        }
        let mut worn: HashMap<String, usize> = HashMap::new();
        for b in self.found.iter().filter_map(|s| s.banner.as_ref()) {
            *worn.entry(b.full.clone()).or_default() += 1;
        }
        for i in 0..self.found.len() {
            let set = &self.found[i];
            let Some(avatar) = set.avatar.as_ref().filter(|a| set.banner.is_none() && set.options.is_empty() && self.known(a)) else { continue };
            let Some(colours) = self.colours(avatar) else { continue };
            let sense = self.senses.get(&avatar.thumb).and_then(Option::as_ref);
            let mut near: Vec<(f64, &Pic)> = self.pool.iter().filter(|p| p.full != avatar.full).filter_map(|p| {
                // (One of the servers' own rather than a stranger; and not one banner for all.)
                let less = if p.full.contains(".discordapp.") { 0.0 } else { 0.25 } + 0.2 * worn.get(&p.full).map_or(0.0, |n| *n as f64);
                Some((crate::palette::apart(colours, self.colours(p)?) + self.unlike(sense, p) + less, p))
            }).collect();
            // (Found on the web, only one that suits it.)
            near.retain(|n| self.asked == Asked::Servers || n.0 < 1.6);
            near.sort_by(|a, b| a.0.total_cmp(&b.0));
            let options: Vec<Pic> = near.into_iter().take(12).map(|n| n.1.clone()).collect();
            let Some(first) = options.first().cloned() else { continue };
            *worn.entry(first.full.clone()).or_default() += 1;
            let set = &mut self.found[i];
            if set.name == "Picture" {
                set.name = "Picture with a banner like it".to_owned();
            }
            (set.banner, set.options) = (Some(first), options);
        }
    }

    /// The found ones in the order of what was typed, once all were seen.
    fn sift(&mut self) {
        let Some((typed, meant)) = self.sought.clone().filter(|_| self.asked == Asked::Servers && !self.settled) else { return };
        if self.reading.is_some() || self.left > 0 || self.found.is_empty() || !self.found.iter().take(MOST_SOUGHT).all(|s| self.main(s).is_none_or(|p| self.known(p))) {
            return;
        }
        self.settled = true;
        let mut all: Vec<(f32, Set)> = std::mem::take(&mut self.found).into_iter().map(|s| {
            let sense = self.main(&s).and_then(|p| self.senses.get(&p.thumb)).and_then(Option::as_ref);
            (sought_by(&s.said, &typed) + sense.zip(meant.as_ref()).map_or(0.0, |(a, b)| 3.0 * eyes::alike(a, b)), s)
        }).collect();
        all.sort_by(|a, b| b.0.total_cmp(&a.0));
        self.found = all.into_iter().map(|s| s.1).collect();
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

    /// A set that was opened, with more banners to try by hand: its shows' (if
    /// any) and the nearest of the pool, each like it in colour and in what it
    /// is of. The one shown stays the banner made of the picture until the
    /// person picks another.
    fn opened(&self, set: &Set) -> Set {
        let mut set = set.clone();
        if let Some(colours) = self.set_colours(&set) {
            let sense = set.avatar.as_ref().and_then(|a| self.senses.get(&a.thumb)).and_then(Option::as_ref);
            let mut near: Vec<(f64, &Pic)> = self.pool.iter().filter(|p| !set.options.contains(p)).filter_map(|p| Some((crate::palette::apart(colours, self.colours(p)?) + self.unlike(sense, p), p))).collect();
            near.sort_by(|a, b| a.0.total_cmp(&b.0));
            set.options.extend(near.into_iter().take(12).map(|n| n.1.clone()));
        }
        // A distinct banner leads: the set's own show, else the nearest match found;
        // the banner made of the picture waits as a fallback you can cycle to.
        let banner = set.banner.clone().or_else(|| set.options.first().cloned());
        Set { banner, chosen: true, ..set }
    }

    /// The pictures that are needed whatever is in sight: all of a list that is
    /// put in the order of colours, and the banners for the others.
    fn wanted(&self, list: &[Set]) -> Vec<String> {
        let ranking = self.near.is_some() && !self.settled && self.view == View::Found;
        let mains = list.iter().filter(|_| ranking).filter_map(|s| self.main(s));
        let sought = self.asked == Asked::Servers && self.sought.is_some() && !self.settled && self.view == View::Found;
        let sought = list.iter().take(MOST_SOUGHT).filter(|_| sought).filter_map(|s| self.main(s));
        mains.chain(sought).chain(&self.pool).map(|p| p.thumb.clone()).collect()
    }

    /// Once every picture is here (or won't be), the nearest in colour come
    /// first and those that aren't near at all go.
    /// Looking at each picture is slow, so colours (which come with the picture)
    /// put good matches first the moment the pictures are here, before the look
    /// at each is done; `settle` then refines that order once it is.
    fn rough(&mut self) {
        let here = |p: &Pic| matches!(self.pictures.get(&p.thumb), Some(Shown::Here { .. } | Shown::Gone(_)));
        let ready = |s: &Set| self.main(s).is_none_or(here);
        let Some(near) = self.near.filter(|_| !self.settled && !self.roughed && self.waiting.is_empty() && !self.found.is_empty() && self.found.iter().all(ready)) else { return };
        self.roughed = true;
        let mut all: Vec<(f64, Set)> = std::mem::take(&mut self.found).into_iter().map(|s| {
            let far = self.main(&s).and_then(|p| self.colours(p)).map_or(f64::MAX, |c| crate::palette::apart(near, c));
            (if self.main(&s).is_some_and(|p| self.kin.contains(&p.full)) { far * 0.6 } else { far }, s)
        }).collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        self.found = all.into_iter().map(|s| s.1).collect();
    }

    fn settle(&mut self) {
        let done = |s: &Set| self.main(s).is_none_or(|p| self.known(p));
        let Some(near) = self.near.filter(|_| !self.settled && self.waiting.is_empty() && !self.found.is_empty() && self.found.iter().all(done)) else { return };
        self.settled = true;
        let mut all: Vec<(f64, Set)> = std::mem::take(&mut self.found).into_iter().filter_map(|s| {
            let main = self.main(&s)?;
            let mine = self.mine.as_ref().filter(|_| matches!(self.asked, Asked::Mine { .. })).and_then(|m| m.sense.as_ref());
            let apart = crate::palette::apart(near, self.colours(main)?) + self.unlike(mine, main);
            Some((if self.kin.contains(&main.full) { apart * 0.6 } else { apart }, s))
        }).collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        let keep = all.iter().take_while(|s| s.0 < 1.3).count().clamp(6, 40 * usize::from(self.page));
        self.found = all.into_iter().take(keep).map(|s| s.1).collect();
        // (The open one has waited for its banner.)
        if self.open.as_ref().is_some_and(|o| o.avatar.is_none() && o.banner.is_none()) {
            self.open = self.complete();
        }
    }

    /// Your picture as the avatar, with the banner that was found to go with it
    /// best. Until there is one, one is made of the picture.
    fn complete(&self) -> Option<Set> {
        let mine = self.mine.as_ref()?;
        let sense = mine.sense.as_ref();
        let mut options: Vec<Pic> = self.found.iter().filter(|s| self.settled && s.avatar.is_none()).filter_map(|s| s.banner.clone()).collect();
        // The banner that best matches your picture (in colour and in what it is of) leads.
        let score = |p: &Pic| self.colours(p).map_or(f64::MAX, |c| crate::palette::apart(mine.colours, c) + self.unlike(sense, p));
        options.sort_by(|a, b| score(a).total_cmp(&score(b)));
        options.truncate(12);
        let banner = options.first().cloned();
        Some(Set { name: "Your picture".to_owned(), tags: mine.words.iter().map(|w| (*w).to_owned()).collect(), avatar: None, chosen: true, banner, options, said: String::new() })
    }

    /// A picture of yours: it is looked at first, if it can be, then a set is
    /// made for it.
    pub(super) fn take_mine(&mut self, ctx: &egui::Context, bytes: Vec<u8>) -> Result<Vec<Job>, String> {
        self.put_mine(ctx, bytes)?;
        self.sees = eyes::here();
        match &self.mine {
            Some(m) if self.sees => Ok(vec![Job::Look(m.jpeg.clone())]),
            _ => Ok(self.with_mine()),
        }
    }

    fn with_mine(&mut self) -> Vec<Job> {
        if shelf::get(|s| s.place) == Place::Here && self.folder.is_some() { self.begin("Pictures on this computer", Asked::Folder) } else { self.like_mine(true) }
    }

    fn put_mine(&mut self, ctx: &egui::Context, bytes: Vec<u8>) -> Result<(), String> {
        let small = net::thumb(&bytes)?;
        let picture = image::RgbaImage::from_raw(small.pixels.size[0] as u32, small.pixels.size[1] as u32, small.pixels.pixels.iter().flat_map(|p| p.to_srgba_unmultiplied()).collect()).ok_or("it isn't a picture")?;
        let mut jpeg = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(picture).to_rgb8().write_to(&mut jpeg, image::ImageFormat::Jpeg).map_err(|e| e.to_string())?;
        self.mine = Some(Mine {
            words: words(small.colours, &small.pixels),
            sense: None,
            seen: Vec::new(),
            colours: small.colours,
            size: small.size,
            made: ctx.load_texture("glass-made", small.made, egui::TextureOptions::LINEAR),
            texture: ctx.load_texture("glass-mine", small.pixels, egui::TextureOptions::LINEAR),
            jpeg: jpeg.into_inner().into(),
            file: bytes,
        });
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
    pub(super) fn studio_send(&mut self, jobs: Vec<Job>) {
        for job in jobs {
            self.backend.send(Command::Glass(Box::new(job)));
        }
    }

    pub(crate) fn studio_answer(&mut self, ctx: &egui::Context, answer: Answer) {
        let answer = match answer {
            // (Asked for by the Profile Builder.)
            Answer::Asked { tag, result } if tag.starts_with(super::bio::TAG) => return self.glass.bio.pictures(&tag, result),
            Answer::Songs { query, result } => {
                self.clip_found(&query, &result);
                return self.glass.bio.songs_found(&query, result);
            }
            Answer::Asked { tag, result } if self.words_found(ctx, &tag, &result) => return,
            Answer::Board(result) => return self.board_sent(result),
            Answer::Real { url, result } => {
                if self.glass.bio.looked(&url, result, &mut self.glass.look.bio) {
                    self.glass.touched();
                }
                return ctx.request_repaint();
            }
            other => other,
        };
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
            Answer::Seen { url, sense } => {
                studio.senses.insert(url, sense);
            }
            Answer::Look(sense) => {
                if let Some(m) = &mut studio.mine {
                    m.seen = sense.as_ref().map_or_else(Vec::new, |s| eyes::words(s));
                    m.sense = sense;
                    jobs.extend(studio.with_mine());
                }
            }
            Answer::Model(got) => match got {
                Ok(part) if part < 1.0 => studio.model = Some(part),
                Ok(_) => {
                    // (All that is shown is looked at now.)
                    studio.model = None;
                    studio.pictures.clear();
                    studio.sees = true;
                    if let Some(m) = &studio.mine {
                        jobs.push(Job::Look(m.jpeg.clone()));
                    }
                }
                Err(e) => {
                    studio.model = None;
                    studio.errors.push(trf("The picture model wasn't downloaded: {error}", &[("error", &tr(&e))]));
                }
            },
            Answer::Folder { of, all, more, done } => {
                if let Some(f) = studio.folder.as_mut().filter(|f| f.at == of) {
                    (f.all, f.done) = (all, done);
                    f.found.extend(more);
                    if studio.asked == Asked::Folder {
                        studio.found = studio.from_folder();
                    }
                }
            }
            Answer::Whole { url, result } if studio.link.as_ref() == Some(&url) => {
                studio.link = None;
                match result.and_then(|b| studio.take_mine(ctx, b)) {
                    Ok(more) => jobs.extend(more),
                    // (The page itself still can be shown, and the picture pressed there.)
                    Err(_) if pins::is_page(&url) => {
                        studio.pins.show(url, false);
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
            Answer::Real { .. } | Answer::Songs { .. } | Answer::Board(_) => {}
        }
        self.studio_send(jobs);
        ctx.request_repaint();
    }

    /// A picture somebody pointed at becomes the one that is searched with.
    pub(super) fn studio_take_link(&mut self, url: String) {
        let studio = &mut self.glass.studio;
        studio.pins.open = false;
        if let Some(open) = studio.open.as_mut().filter(|_| studio.pins.banner) {
            let pic = Pic { thumb: url.clone(), full: url, page: String::new(), credit: "Pinterest".into() };
            open.options.retain(|o| *o != pic);
            open.options.insert(0, pic.clone());
            (open.banner, open.chosen) = (Some(pic), true);
            return;
        }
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
                studio.pins.go = Some(pins::search_page(&studio.typed, studio.pins.banner));
            }
            if small_button("In the browser").show(ui, t).on_hover_text(tr("Copy a picture's link there and paste it here: it loads by itself.")).clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(pins::search_page(&studio.typed, studio.pins.banner)));
            }
            if small_button("Sign out").show(ui, t).clicked() {
                pins::sign_out(&mut studio.pins);
            }
        });
        note(ui, t, if studio.pins.banner { "Press a wide picture: it becomes the banner of your set." } else { "Sign in on the page once, as you always do. Then press any picture: it comes here at once, with banners that go with it." });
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
                let text = format!("{}\n{e}", tr("The page didn't open here. Use \"In the browser\" above."));
                ui.painter().text(rect.center(), Align2::CENTER_CENTER, text, FontId::proportional(14.0), t.text_normal);
            }
            None => drop(ui.painter().text(rect.center(), Align2::CENTER_CENTER, "Pinterest…", medium(16.0), t.text_muted)),
        }
        studio.pins.label = tr(if studio.pins.banner { "Use as the banner" } else { "Use this picture" }).to_owned();
        studio.pins.place = (!covered).then_some(rect);
    }

    /// Reads the picture channels of the servers you are in, one at a time, for
    /// the profiles sent in them.
    fn studio_rooms(&mut self) {
        if self.glass.studio.asked != Asked::Servers {
            return;
        }
        if self.glass.studio.rooms.is_empty() {
            let only = self.glass.studio.only;
            self.glass.studio.rooms = super::bio::picture_rooms(&self.store).into_iter().map(|(id, guild, name)| Room { id, guild, done: only.is_some_and(|o| o != guild), name, before: None, pages: 0 }).collect();
        }
        if let Some(i) = self.glass.studio.reading {
            let tag = format!("{ROOM_TAG}{}", self.glass.studio.rooms[i].id);
            let Some(answer) = self.api_take(&tag) else { return };
            let studio = &mut self.glass.studio;
            studio.reading = None;
            studio.read(i, answer);
        }
        let studio = &mut self.glass.studio;
        // (The one read least is next.)
        let next = studio.rooms.iter().enumerate().filter(|(_, r)| !r.done).min_by_key(|(i, r)| (r.pages, *i)).map(|(i, _)| i);
        let Some(i) = next.filter(|_| studio.left > 0) else {
            studio.left = 0;
            return;
        };
        studio.left -= 1;
        studio.reading = Some(i);
        let (id, before) = (studio.rooms[i].id, studio.rooms[i].before.map_or(String::new(), |b| format!("&before={b}")));
        self.api(&format!("{ROOM_TAG}{id}"), reqwest::Method::GET, format!("/channels/{id}/messages?limit=100{before}"), None);
    }

    pub(super) fn studio_ui(&mut self, ui: &mut Ui, t: &Theme) {
        let mut jobs = Vec::new();
        if self.glass.studio.pins.open {
            return self.pins_ui(ui, t);
        }
        self.studio_rooms();
        let mut discover = false;
        let studio = &mut self.glass.studio;
        if !studio.started {
            jobs.extend(studio.begin("Recommended for you", Asked::Recommended));
        }

        let mut go = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let r = ui.add(TextEdit::singleline(&mut studio.typed).id(Id::new("glass_studio_search")).hint_text(tr("A character, a style, or a picture's link")).desired_width(330.0).char_limit(600).margin(vec2(10.0, 8.0)));
            go = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            // (A link needs no press.)
            go |= pasted(ui, &r) && studio.typed.trim().starts_with("https://");
            go |= Button::primary("Search").size(Size::Sm).enabled(!studio.typed.trim().is_empty()).show(ui, t).clicked();
            if Button::secondary("Search by picture…").size(Size::Sm).show(ui, t).on_hover_text(tr("Pick a picture, or drag one onto the window: it crops into a profile and finds its like.")).clicked() {
                let picked = rfd::FileDialog::new().set_title(tr("Choose a Picture")).add_filter(tr("Pictures"), &["png", "jpg", "jpeg", "webp", "gif"]).pick_file();
                match picked.map(|p| std::fs::read(p).map_err(|e| e.to_string()).and_then(|b| studio.take_mine(ui.ctx(), b))) {
                    Some(Ok(more)) => jobs.extend(more),
                    Some(Err(e)) => studio.errors.push(tr(&e).to_owned()),
                    None => {}
                }
            }
        });
        if go && studio.typed.trim().starts_with("https://") {
            let link = std::mem::take(&mut studio.typed).trim().to_owned();
            studio.errors.clear();
            jobs.push(Job::Link(link.clone()));
            studio.link = Some(link);
        } else if go && !studio.typed.trim().is_empty() {
            let typed = studio.typed.clone();
            shelf::edit(|s| s.searched(&typed));
            jobs.extend(studio.search(&typed));
        }
        ui.add_space(6.0);
        jobs.extend(place_ui(ui, t, studio));
        let before = shelf::get(|s| s.searches.clone());
        if !before.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                ui.label(RichText::new(tr("Searched before")).size(12.0).color(t.text_muted));
                for s in before.iter().take(6) {
                    if ui.add(egui::Label::new(RichText::new(s).size(12.5).color(t.text_link)).sense(Sense::click())).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        studio.typed = s.clone();
                        jobs.extend(studio.search(s));
                    }
                }
            });
        }
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            let small = small_button;
            if (if studio.asked == Asked::Servers { Button::primary("From my servers").size(Size::Sm) } else { small("From my servers") }).show(ui, t).on_hover_text(tr("Profiles people sent in the picture channels of the servers you are in: a picture with its banner, or pictures that match.")).clicked() {
                let typed = studio.typed.clone();
                jobs.extend(studio.from_servers(&typed));
            }
            if small("Recommended for you").show(ui, t).clicked() {
                jobs.extend(studio.begin("Recommended for you", Asked::Recommended));
            }
            for (i, (name, shelf, words)) in SHELVES.iter().enumerate() {
                // A category always brings its pictures here, never a website.
                let _ = (shelf, words);
                if small(name).show(ui, t).clicked() {
                    jobs.extend(studio.begin(name, Asked::Shelf(i)));
                }
            }
            if small("Surprise me").show(ui, t).clicked() {
                let i = rand::random::<usize>() % SHELVES.len();
                jobs.extend(studio.begin(SHELVES[i].0, Asked::Shelf(i)));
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
        if studio.link.is_some() {
            note(ui, t, "Getting the pictures…");
        }
        if studio.asked == Asked::Servers {
            let (again, look) = rooms_ui(ui, t, studio, &self.store);
            discover = look;
            if again {
                jobs.extend(studio.begin("Profiles from my servers", Asked::Servers));
            }
        }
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
            let text = if (!studio.waiting.is_empty() || studio.reading.is_some()) && studio.view == View::Found { "Searching…" } else if studio.asked == Asked::Servers && studio.view == View::Found { "No profiles were sent in these channels lately." } else if studio.view == View::Found { "Nothing was found. Try another word, in English." } else { "Nothing here yet." };
            note(ui, t, text);
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
            for set in list.iter().filter(|_| !ranking) {
                if card(ui, t, studio, set, &mut wanted) {
                    let set = studio.opened(set);
                    if !set.fades() {
                        shelf::edit(|s| s.looked(&set));
                    }
                    studio.open = Some(set);
                }
            }
        });
        if studio.view == View::Found && !ranking && !list.is_empty() && studio.asked != Asked::Once {
            ui.add_space(8.0);
            if !studio.waiting.is_empty() || studio.reading.is_some() {
                note(ui, t, "Searching…");
            } else if studio.page < MOST_PAGES && (studio.asked != Asked::Servers || studio.rooms.iter().any(|r| !r.done)) {
                let more = Button::primary("More pictures").show(ui, t);
                // (They come by themselves at the end of the list, unless they change its
                // order or the last time brought none.)
                let by_itself = ui.is_rect_visible(more.rect) && studio.near.is_none() && studio.sought.is_none() && list.len() > studio.had;
                if more.clicked() || by_itself {
                    studio.had = list.len();
                    jobs.extend(studio.more());
                }
            }
        }
        if studio.pictures.len() > MOST_PICTURES {
            let keep: HashSet<&String> = wanted.iter().collect();
            studio.pictures.retain(|url, p| keep.contains(url) || matches!(p, Shown::Coming));
        }
        // (A few of each site at a time, and each once: one that hangs keeps no other waiting.)
        let site = |url: &str| url.split('/').nth(2).unwrap_or_default().to_owned();
        let mut coming: HashMap<String, usize> = HashMap::new();
        for (url, _) in studio.pictures.iter().filter(|p| matches!(p.1, Shown::Coming)) {
            *coming.entry(site(url)).or_default() += 1;
        }
        // (Each with its full size, for where the small one isn't given.)
        let open = studio.open.iter().flat_map(|s| s.pics().chain(&s.options));
        let full: HashMap<String, String> = list.iter().flat_map(Set::pics).chain(&studio.pool).chain(open).map(|p| (p.thumb.clone(), p.full.clone())).collect();
        // (What is in sight before the banners that may go with it.)
        let spare: HashSet<&String> = studio.pool.iter().map(|p| &p.thumb).collect();
        wanted.sort_by_key(|url| spare.contains(url));
        drop(spare);
        for url in wanted {
            let count = coming.entry(site(&url)).or_default();
            if *count < 16 && !studio.pictures.contains_key(&url) {
                studio.pictures.insert(url.clone(), Shown::Coming);
                jobs.push(Job::Thumb { full: full.get(&url).cloned().unwrap_or_default(), url });
                *count += 1;
            }
        }
        studio.rough();
        studio.settle();
        studio.sift();
        studio.weed();
        studio.pair_up();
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
        note(ui, t, "Pictures come from AniList, Wallhaven, Safebooru, nekos.best, Openverse and Pinterest, and stay theirs: each has its source on it. Use what you are allowed to.");

        if discover {
            self.glass.open = false;
            self.open_discover_for("pfp");
        }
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

/// Whether a file's name is one that any picture can have.
fn unnamed(file: &str) -> bool {
    let name = file.rsplit_once('.').map_or(file, |n| n.0);
    matches!(name, "image" | "unknown" | "IMG" | "image0" | "image1" | "images" | "SPOILER_image" | "download")
}

/// The pictures of a message, and what was written with them.
type Post = (Vec<super::bio::Found>, String);

fn is_wide(f: &super::bio::Found) -> bool {
    f.size[0] as f32 >= f.size[1] as f32 * 1.7
}

fn kind_of(s: &Set) -> usize {
    ["Picture and banner", "Matching pictures", "Picture with a banner like it", "Picture"].iter().position(|n| *n == s.name).unwrap_or(4)
}

/// How many of the words typed were said with a picture.
fn sought_by(said: &str, typed: &str) -> f32 {
    typed.split_whitespace().filter(|w| w.chars().count() > 1 && said.contains(w)).count() as f32
}

/// The messages of somebody who fills a channel: what is in one belongs
/// together, and a picture and a banner that were sent by turns do.
fn paired(run: Vec<Post>) -> Vec<Post> {
    // (Some: only wide ones, or none that is.)
    let kind = |p: &Post| {
        let wide = p.0.iter().filter(|f| is_wide(f)).count();
        (wide == 0 || wide == p.0.len()).then_some(wide > 0)
    };
    let kinds: Vec<Option<bool>> = run.iter().map(kind).collect();
    let mut run: Vec<Option<Post>> = run.into_iter().map(Some).collect();
    let mut posts = Vec::new();
    let mut whole = true;
    for i in 0..run.len() {
        let Some(mut post) = run[i].take() else { continue };
        let next = kinds.get(i + 1).copied().flatten();
        // By turns: the one before was whole too, and what comes after isn't of the next one's kind.
        let turns = whole && kinds[i].zip(next).is_some_and(|(a, b)| a != b) && kinds.get(i + 2).copied().flatten() != next;
        if let Some(other) = run.get_mut(i + 1).filter(|_| turns).and_then(Option::take) {
            post.0.extend(other.0);
            post.1.push_str(&other.1);
        }
        whole = turns || kinds[i].is_none();
        posts.push(post);
    }
    posts
}

/// Profiles sent in a channel. What one person sends in a row belongs
/// together: a square picture and a wide one are an avatar with its banner,
/// several square ones match each other.
fn sent_sets(messages: &[Value], credit: &str) -> Vec<Set> {
    // (A picture sent again and again is a line between posts, whatever its
    // shape: servers of pictures put the same lace or stars after each.)
    let same = |p: &super::bio::Found| (p.full.split('?').next().and_then(|u| u.rsplit('/').next()).unwrap_or_default().to_owned(), p.size);
    let mut often: HashMap<_, usize> = HashMap::new();
    let all: Vec<_> = messages.iter().map(|m| super::bio::pictures_of(m).into_iter().filter(|p| !p.full.contains(".mp4") && p.size[0] < p.size[1] * 7 / 2).collect::<Vec<_>>()).collect();
    all.iter().flatten().filter(|p| !unnamed(&same(p).0)).for_each(|p| *often.entry(same(p)).or_default() += 1);
    // (Newest first, as Discord gives them: turned round.)
    let mut runs: Vec<(&str, Vec<Post>)> = Vec::new();
    for (m, mut pictures) in messages.iter().zip(all).rev() {
        let by = m["author"]["id"].as_str().unwrap_or_default();
        pictures.retain(|p| often.get(&same(p)).is_none_or(|n| *n == 1));
        if pictures.is_empty() {
            continue;
        }
        let post = (pictures, format!("{} {credit} ", m["content"].as_str().unwrap_or_default()).to_lowercase());
        match runs.last_mut().filter(|r| r.0 == by && !by.is_empty()) {
            Some(r) => r.1.push(post),
            None => runs.push((by, vec![post])),
        }
    }
    let mut posts = Vec::new();
    for (by, run) in runs {
        if run.iter().map(|p| p.0.len()).sum::<usize>() > 4 {
            posts.extend(paired(run).into_iter().map(|p| (by, p)));
        } else {
            posts.push((by, run.into_iter().fold((Vec::new(), String::new()), |mut all, (pictures, said)| {
                all.0.extend(pictures);
                all.1.push_str(&said);
                all
            })));
        }
    }
    let mut sets = Vec::new();
    for (_, (pictures, said)) in posts.into_iter().rev() {
        let pic = |f: &super::bio::Found| Pic { thumb: f.thumb.clone(), full: f.full.clone(), page: String::new(), credit: credit.to_owned() };
        let (wide, rest): (Vec<_>, Vec<_>) = pictures.iter().partition(|f| is_wide(f));
        let square: Vec<_> = rest.into_iter().filter(|f| (0.75..1.34).contains(&(f.size[0] as f32 / f.size[1] as f32))).collect();
        let name = if !square.is_empty() && !wide.is_empty() { "Picture and banner" } else if square.len() > 1 { "Matching pictures" } else if square.is_empty() { "Banner" } else { "Picture" };
        for i in 0..square.len().max(wide.len()) {
            // (Two of a pair may have one banner, and the other way round.)
            let of = |all: &[&super::bio::Found]| (!all.is_empty()).then(|| pic(all[i % all.len()]));
            sets.push(Set { name: name.to_owned(), avatar: of(&square), banner: of(&wide), said: said.clone(), ..Set::default() });
        }
    }
    // Whole profiles, then those that match, then single pictures.
    sets.sort_by_key(kind_of);
    sets
}

/// The servers whose picture channels are read: (another was chosen, or it is to
/// look for more servers).
fn rooms_ui(ui: &mut Ui, t: &Theme, studio: &mut Studio, store: &crate::store::Store) -> (bool, bool) {
    let (mut again, mut look) = (false, false);
    ui.add_space(6.0);
    let mut guilds: Vec<Sku> = studio.rooms.iter().map(|r| r.guild).collect();
    guilds.dedup();
    guilds.sort_by_key(|g| store.guild_order.iter().position(|o| o == g));
    guilds.dedup();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for guild in std::iter::once(None).chain(guilds.into_iter().map(Some)) {
            let name = guild.map_or(tr("All my servers"), |g| store.guilds.get(&g).map_or("", |g| g.guild.name.as_str()));
            let b = if studio.only == guild { Button::primary(name) } else { Button::secondary(name) };
            if b.size(Size::Sm).show(ui, t).clicked() {
                (studio.only, again) = (guild, true);
            }
        }
        look = small_button("Find picture servers").show(ui, t).clicked();
    });
    if let Some(i) = studio.reading {
        note(ui, t, &trf("Reading {channel}…", &[("channel", &format!("# {}", studio.rooms[i].name))]));
        ui.ctx().request_repaint_after(Duration::from_millis(150));
    } else if studio.rooms.is_empty() {
        note(ui, t, "None of your servers has a channel named for profile pictures (pfp, avatars, banners, matching…). Join one that has, and it comes here by itself.");
    }
    (again, look)
}

/// Your picture, what it is like, and what can be done with it.
fn mine_ui(ui: &mut Ui, t: &Theme, studio: &mut Studio, wear: &mut Option<Scheme>) -> Vec<Job> {
    let mut jobs = Vec::new();
    let Some((texture, size, colours, words, jpeg)) = studio.mine.as_ref().map(|m| (m.texture.id(), m.size, m.colours, m.seen.iter().chain(&m.words).copied().collect::<Vec<_>>(), m.jpeg.clone())) else { return jobs };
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
                    if Button::primary("More like it on Pinterest").size(Size::Sm).show(ui, t).clicked() {
                        studio.typed.clear();
                        studio.pins.show(pins::search_page(&studio.about(), false), false);
                    }
                    if small("Complete set").show(ui, t).clicked() {
                        jobs.extend(studio.like_mine(true));
                    }
                    if small("Its colours on everything").show(ui, t).clicked() {
                        *wear = Some(colours);
                    }
                    if small("Characters like it").show(ui, t).clicked() {
                        jobs.extend(studio.like_mine(false));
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

/// Where searches go, and what each of those places needs.
fn place_ui(ui: &mut Ui, t: &Theme, studio: &mut Studio) -> Vec<Job> {
    let mut jobs = Vec::new();
    let (mut place, last) = shelf::get(|s| (s.place, s.folder.clone()));
    let mut folder = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        ui.label(RichText::new(tr("Search in")).size(13.0).color(t.text_muted));
        for (one, name) in Place::ALL {
            let b = if one == place { Button::primary(name) } else { Button::secondary(name) };
            if b.size(Size::Sm).show(ui, t).clicked() {
                place = one;
                shelf::edit(|s| s.place = one);
                if one == Place::Servers {
                    let typed = studio.typed.clone();
                    jobs.extend(studio.from_servers(&typed));
                }
                if one == Place::Here && studio.sees && studio.folder.is_none() {
                    folder = last.clone().filter(|f| f.is_dir());
                }
            }
        }
        if place == Place::Pinterest && small_button("Open Pinterest").show(ui, t).clicked() {
            studio.pins.show(pins::search_page(&studio.about(), false), false);
        }
        if place == Place::Here && studio.sees && small_button("Choose a folder…").show(ui, t).clicked() {
            folder = rfd::FileDialog::new().set_title(tr("Choose a folder…")).pick_folder();
        }
    });
    if let Some(at) = folder {
        shelf::edit(|s| s.folder = Some(at.clone()));
        studio.folder = Some(Folder { at: at.clone(), all: 0, found: Vec::new(), done: false });
        jobs.extend(studio.begin("Pictures on this computer", Asked::Folder));
        jobs.push(Job::Folder(at));
    }
    if let (Place::Here, Some(f)) = (place, &studio.folder) {
        let n = f.found.len();
        ui.label(RichText::new(if f.done { trf("{n} pictures in {folder}. Write what is in the one you look for, or use a picture.", &[("n", &n), ("folder", &f.at.display())]) } else { trf("Looking at your pictures: {n} of {all}", &[("n", &n), ("all", &f.all)]) }).size(12.5).color(t.text_muted));
        if !f.done {
            ui.ctx().request_repaint_after(Duration::from_millis(300));
        }
    }
    // The model that sees what is in a picture.
    if let Some(part) = studio.model {
        ui.add(egui::ProgressBar::new(part).desired_width(ui.available_width().min(420.0)).fill(t.accent));
        note(ui, t, "Downloading the picture model…");
    } else if !studio.sees {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            if Button::primary("Understand pictures").size(Size::Sm).show(ui, t).clicked() {
                studio.model = Some(0.0);
                jobs.push(Job::Model);
            }
            note(ui, t, "Downloads a model once (89 MB, OpenAI's CLIP). Then RustCord knows what is in a picture: it says it in words to search for, finds what is like it, and searches your folders. It works on your computer and sends no picture anywhere.");
        });
    }
    jobs
}

/// Something was pasted into `r` just now.
pub(super) fn pasted(ui: &Ui, r: &egui::Response) -> bool {
    r.changed() && ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Paste(_))))
}

fn small_button(label: &str) -> Button<'_> {
    Button::secondary(label).size(Size::Sm)
}

const CARD: egui::Vec2 = vec2(216.0, 186.0);

/// A set as a small profile. True when it is clicked.
/// `wanted`: the pictures it needs, once it is in sight or nearly.
fn card(ui: &mut Ui, t: &Theme, studio: &Studio, set: &Set, wanted: &mut Vec<String>) -> bool {
    let (rect, r) = ui.allocate_exact_size(CARD, Sense::click());
    if !rect.expand(500.0).intersects(ui.clip_rect()) {
        return false;
    }
    wanted.extend(set.pics().map(|p| p.thumb.clone()));
    if !ui.is_rect_visible(rect) {
        return false;
    }
    wanted.extend(set.banner.iter().map(|p| p.thumb.clone()));
    let of = |p: &Option<Pic>| p.as_ref().and_then(|p| studio.pictures.get(&p.thumb));
    let (avatar, banner) = (of(&set.avatar), of(&set.banner));
    // (Yours, in a set without one.)
    let mine = studio.mine.as_ref().filter(|_| set.avatar.is_none());
    let colours = studio.set_colours(set);
    let [dark, main, second, _] = colours.map_or([t.bg_hover; 4], |p| p.map(rgb));
    let p = ui.painter();
    p.rect_filled(rect, 12.0, dark.lerp_to_gamma(main, if r.hovered() { 0.34 } else { 0.22 }));
    let top = rect.with_max_y(rect.top() + 78.0);
    let corners = egui::Rounding { nw: 12.0, ne: 12.0, sw: 0.0, se: 0.0 };
    // (Without a banner its colours stand there, never the same picture again.)
    match banner {
        Some(Shown::Here { texture, size, .. }) => cover(ui, top, corners, texture.id(), *size, false),
        _ => drop(p.add(super::blend(top, corners, [main, second], vec2(1.0, 0.4)))),
    }
    let av = Rect::from_center_size(pos2(rect.left() + 46.0, top.bottom()), vec2(64.0, 64.0));
    match (avatar, &set.avatar) {
        (Some(Shown::Here { texture, size, .. }), _) => cover(ui, av, 32.0, texture.id(), *size, true),
        (_, None) => {
            if let Some(m) = mine {
                cover(ui, av, 32.0, m.texture.id(), m.size, true);
            }
        }
        _ => drop(p.rect_filled(av, 32.0, t.bg_selected)),
    }
    if set.avatar.is_some() || mine.is_some() {
        p.circle_stroke(av.center(), 33.0, Stroke::new(3.0_f32, second));
    }
    if matches!(avatar.or(banner), None | Some(Shown::Coming)) {
        p.text(top.center(), Align2::CENTER_CENTER, "…", medium(18.0), Color32::from_white_alpha(170));
    }
    let clip = ui.painter().with_clip_rect(rect.shrink(8.0));
    clip.text(pos2(rect.left() + 12.0, rect.top() + 128.0), Align2::LEFT_CENTER, tr(&set.name), medium(14.0), Color32::WHITE);
    let credit = set.avatar.as_ref().or(set.banner.as_ref()).map_or("", |p| tr(&p.credit));
    clip.text(pos2(rect.left() + 12.0, rect.top() + 147.0), Align2::LEFT_CENTER, credit, FontId::proportional(11.0), Color32::from_white_alpha(170));
    if let Some(palette) = colours {
        for (i, c) in palette.into_iter().enumerate() {
            let at = pos2(rect.left() + 19.0 + 17.0 * i as f32, rect.bottom() - 16.0);
            p.circle_filled(at, 6.5, rgb(c));
            p.circle_stroke(at, 6.5, Stroke::new(1.0_f32, Color32::from_white_alpha(90)));
        }
    }
    let clicked = r.clicked();
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &set.name));
    let r = r.on_hover_cursor(CursorIcon::PointingHand);
    if set.fades() {
        return clicked;
    }
    let star = Rect::from_center_size(rect.right_bottom() - vec2(20.0, 16.0), vec2(26.0, 26.0));
    let kept = shelf::get(|s| s.keeps(set));
    let s = ui.interact(star, r.id.with("star"), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    ui.painter().text(star.center(), Align2::CENTER_CENTER, if kept { icon::STAR } else { icon::STAR_OUTLINE }, icon_font(16.0), if kept { Color32::from_rgb(255, 205, 80) } else { Color32::from_white_alpha(200) });
    s.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, kept, tr("Favourite")));
    if s.clicked() {
        shelf::edit(|s| s.keep(set));
    }
    clicked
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
    // The distinct banner that goes with the picture is shown; a set with none
    // falls back to one made of the avatar.
    let banner = here(&set.banner).map(|b| (b.0, b.1)).or(avatar.map(|a| (a.2, [340, 120])));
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
            ui.painter().add(super::card(ui.ctx(), rect, 16.0.into(), &look, pair, t.surface_high, None));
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
                    if set.avatar.is_some() && !set.fades() && small(if kept { "★ Saved" } else { "☆ Save set" }).show(ui, t).clicked() {
                        shelf::edit(|s| s.keep(set));
                    }
                    if small("Find similar").enabled(ready).show(ui, t).clicked() {
                        jobs.extend(similar(studio, set, colours));
                    }
                    if small("Another banner").enabled(!set.options.is_empty()).show(ui, t).clicked() {
                        studio.open = Some(next_banner(set));
                    }
                    if small("Banner from Pinterest").enabled(avatar.is_some()).show(ui, t).clicked() {
                        studio.pins.show(pins::search_page(&studio.about(), true), true);
                    }
                    if small("Search on Pinterest").show(ui, t).clicked() {
                        studio.pins.show(pins::search_page(set.tags.first().map_or("", |t| t), false), false);
                    }
                    close = small("Close").show(ui, t).clicked();
                });
                ui.label(RichText::new(trf("Falling shapes that go with it: {name}", &[("name", &tr(mood))])).size(12.5).color(t.text_muted));
                if set.banner.is_none() {
                    note(ui, t, "The banner is made of the picture itself, so that it goes with it.");
                }
                for (what, pic) in [("Avatar", &set.avatar), ("Banner", &set.banner)] {
                    let Some(pic) = pic else { continue };
                    if let Some(Shown::Gone(e)) = studio.pictures.get(&pic.thumb) {
                        ui.label(RichText::new(format!("{}: {}", tr(what), tr(e))).size(12.5).color(t.danger));
                    }
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        ui.label(RichText::new(format!("{}: {}", tr(what), tr(&pic.credit))).size(12.0).color(t.text_muted));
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

/// The banner after this one, and round again.
fn next_banner(set: &Set) -> Set {
    // The made-of-picture banner is the first choice; then each option; and round.
    let slots: Vec<Option<&Pic>> = std::iter::once(None).chain(set.options.iter().map(Some)).collect();
    let now = slots.iter().position(|slot| slot.map(|p| &p.full) == set.banner.as_ref().map(|p| &p.full)).unwrap_or(0);
    Set { banner: slots[(now + 1) % slots.len()].cloned(), chosen: true, ..set.clone() }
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
    fn what_a_person_sends_in_a_row_is_a_profile() {
        let sent = |name: &str, w: u32, h: u32| json!({ "url": format!("https://cdn.discordapp.com/attachments/1/2/{name}?ex=1"), "proxy_url": format!("https://media.discordapp.net/attachments/1/2/{name}?ex=1"), "width": w, "height": h });
        let says = |by: &str, all: Vec<Value>| json!({ "id": "1", "author": { "id": by }, "attachments": all });
        // (Newest first.)
        let page = [
            says("9", vec![sent("alone.png", 500, 500)]),
            says("8", vec![sent("one.png", 500, 500), sent("two.png", 512, 500)]),
            says("7", vec![sent("banner.png", 1500, 500)]),
            says("7", vec![sent("face.png", 800, 800)]),
            says("6", vec![sent("tall.png", 500, 1500)]),
        ];
        let sets = sent_sets(&page, "# pfp");
        let of = |p: &Option<Pic>| p.as_ref().map(|p| p.full.split(['/', '?']).nth(6).unwrap().to_owned());
        let all: Vec<_> = sets.iter().map(|s| (s.name.as_str(), of(&s.avatar), of(&s.banner))).collect();
        let some = |s: &str| Some(s.to_owned());
        assert_eq!(all, [("Picture and banner", some("face.png"), some("banner.png")), ("Matching pictures", some("one.png"), None), ("Matching pictures", some("two.png"), None), ("Picture", some("alone.png"), None)]);
        assert!(sets.iter().all(Set::fades));

        // One who fills the channel, with the same lace after each: no lace, and nobody's banner on all.
        let lace = || sent("lace.png", 1600, 600);
        let many: Vec<Value> = (0..6).flat_map(|i| [says("5", vec![lace()]), says("5", vec![sent(&format!("p{i}.png"), 500, 500)])]).chain([says("5", vec![sent("a.png", 500, 500), sent("b.png", 1500, 500)]), says("5", vec![sent("strip.png", 2000, 90)])]).collect();
        let sets = sent_sets(&many, "# pfp");
        assert_eq!(sets.iter().map(|s| (of(&s.avatar), of(&s.banner))).collect::<Vec<_>>()[..2], [(some("a.png"), some("b.png")), (some("p0.png"), None)]);
        assert_eq!(sets.len(), 7);
    }

    #[test]
    fn a_picture_and_a_banner_sent_by_turns_belong_together() {
        let post = |names: &str| (names.chars().map(|c| super::super::bio::Found { thumb: c.to_string(), full: c.to_string(), size: if c.is_uppercase() { [600, 240] } else { [500, 500] } }).collect::<Vec<_>>(), String::new());
        let of = |run: &[&str]| paired(run.iter().map(|n| post(n)).collect()).into_iter().map(|p| p.0.iter().map(|f| f.full.as_str()).collect::<String>()).collect::<Vec<_>>();
        assert_eq!(of(&["a", "A", "b", "B", "c", "C"]), ["aA", "bB", "cC"]);
        assert_eq!(of(&["A", "a", "B", "b"]), ["Aa", "Bb"]);
        assert_eq!(of(&["aA", "bB", "c"]), ["aA", "bB", "c"]);
        // Not by turns: which goes with which isn't known.
        assert_eq!(of(&["a", "b", "A", "B"]), ["a", "b", "A", "B"]);
        assert_eq!(of(&["a", "b", "c"]), ["a", "b", "c"]);
        assert_eq!((sought_by("dark anime girl # pfp", "anime girl"), sought_by("cat", "anime girl")), (2.0, 0.0));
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
        for q in [Want::Trending, Want::Loved, Want::Genre("Horror"), Want::Tag("Space"), Want::Banners, Want::Named("Gojo \"x\"")] {
            let q = anilist(q, 2);
            let text = q["query"].as_str().unwrap();
            assert_eq!(text.matches('{').count(), text.matches('}').count(), "{text}");
            assert_eq!(text.matches('(').count(), text.matches(')').count(), "{text}");
        }
        assert_eq!(anilist(Want::Named("Gojo \"x\""), 1)["variables"]["q"], "Gojo \"x\"", "what is typed is never part of the question");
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
    fn a_set_keeps_the_banner_made_of_its_picture_and_can_try_others() {
        let pic = |n: &str| Pic { thumb: n.into(), full: n.into(), ..Pic::default() };
        let set = Set { avatar: Some(pic("red")), banner: None, options: vec![pic("show"), pic("wine")], ..Set::default() };
        // The made-of-picture banner comes first (no banner picked), then each option, and round.
        let a = next_banner(&set);
        assert_eq!(a.banner.as_ref().map(|b| b.full.as_str()), Some("show"));
        let b = next_banner(&a);
        assert_eq!(b.banner.as_ref().map(|b| b.full.as_str()), Some("wine"));
        assert_eq!(next_banner(&b).banner, None);
        // A set with no options only has the made one.
        assert_eq!(next_banner(&Set { avatar: Some(pic("red")), ..Set::default() }).banner, None);
    }

    #[test]
    fn the_list_is_put_in_the_order_of_colours_and_what_is_far_goes_last() {
        let ctx = egui::Context::default();
        let mut s = Studio::default();
        let pic = |n: &str| Pic { thumb: n.into(), full: n.into(), ..Pic::default() };
        let mut here = |n: &str, c: Rgb| {
            let t = || ctx.load_texture("t", egui::ColorImage::new([1, 1], Color32::BLACK), Default::default());
            s.pictures.insert(n.into(), Shown::Here { texture: t(), size: [1, 1], colours: crate::palette::scheme(&[c[0], c[1], c[2], 255], 1, 1), made: t() });
        };
        here("red", [210, 40, 50]);
        here("green", [40, 170, 70]);
        let set = |a: &str| Set { avatar: Some(pic(a)), ..Set::default() };
        s.found = vec![set("red"), set("green"), set("gone")];
        s.near = Some(crate::palette::scheme(&[30, 180, 60, 255], 1, 1));
        s.page = 1;
        s.settle();
        assert_eq!(s.found.len(), 3, "one is still on its way");
        s.pictures.insert("gone".into(), Shown::Gone(String::new()));
        s.settle();
        assert_eq!(s.found.iter().map(|f| f.avatar.as_ref().unwrap().full.as_str()).collect::<Vec<_>>(), ["green", "red"]);
    }

    #[test]
    fn colours_order_the_list_before_each_picture_is_looked_at() {
        // With the model on, the look at each picture is slow. The colours put
        // good matches first straight away; the list is not settled until the
        // looks are done.
        let ctx = egui::Context::default();
        let mut s = Studio::default();
        s.sees = true;
        let pic = |n: &str| Pic { thumb: n.into(), full: n.into(), ..Pic::default() };
        let mut here = |n: &str, c: Rgb| {
            let t = || ctx.load_texture("t", egui::ColorImage::new([1, 1], Color32::BLACK), Default::default());
            s.pictures.insert(n.into(), Shown::Here { texture: t(), size: [1, 1], colours: crate::palette::scheme(&[c[0], c[1], c[2], 255], 1, 1), made: t() });
        };
        here("red", [210, 40, 50]);
        here("green", [40, 170, 70]);
        let set = |a: &str| Set { avatar: Some(pic(a)), ..Set::default() };
        s.found = vec![set("red"), set("green")];
        s.near = Some(crate::palette::scheme(&[30, 180, 60, 255], 1, 1));
        s.page = 1;
        let order = |s: &Studio| s.found.iter().map(|f| f.avatar.as_ref().unwrap().full.clone()).collect::<Vec<_>>();
        // No look yet: not settled, but the colours already lead.
        s.settle();
        assert!(!s.settled, "the looks are not done");
        s.rough();
        assert_eq!(order(&s), ["green", "red"]);
        assert!(!s.settled && s.roughed);
        // The looks arrive: now it settles.
        s.senses.insert("red".into(), Some(vec![1.0f32, 0.0].into()));
        s.senses.insert("green".into(), Some(vec![0.0f32, 1.0].into()));
        s.settle();
        assert!(s.settled);
        assert_eq!(order(&s), ["green", "red"]);
    }

    #[test]
    fn wallhaven_is_asked_for_and_gives_only_what_is_fit_for_all() {
        let url = wallhaven("a&b", true, Some([250, 250, 250]), 2).unwrap();
        assert!(url.contains("q=a%26b&categories=110&purity=100&ratios=16x9") && url.ends_with("page=2&colors=ffffff"), "{url}");
        let url = wallhaven("Gojo", false, None, 1).unwrap();
        assert!(url.contains("ratios=portrait&sorting=relevance") && !url.contains("colors"), "{url}");
        let one = |n: &str, purity: &str, size: u64| json!({ "url": "https://wallhaven.cc/w/x", "path": format!("https://w.wallhaven.cc/full/{n}.jpg"), "purity": purity, "file_size": size, "thumbs": { "original": format!("https://th.wallhaven.cc/orig/{n}.jpg") } });
        let pics = from_wallhaven(&json!({ "data": [one("a", "sfw", 9), one("b", "sketchy", 9), one("c", "sfw", 40 << 20)] }));
        assert_eq!(pics.iter().map(|p| p.thumb.as_str()).collect::<Vec<_>>(), ["https://th.wallhaven.cc/orig/a.jpg"]);
        assert!(from_wallhaven(&json!({ "error": "x" })).is_empty());
    }

    #[test]
    fn safebooru_asks_for_the_best_and_never_shows_unsafe_posts() {
        let url = safebooru("ken kaneki", 1).unwrap();
        assert!(url.contains("safebooru.org") && url.contains("json=1") && url.contains("limit=60"), "{url}");
        // Best-scored first, and the underage-sexual tags excluded in the query.
        assert!(url.contains("sort%3Ascore") && url.contains("-loli") && url.contains("-shota"), "{url}");
        assert!(safebooru("   ", 1).is_none());
        let post = |id: u64, rating: &str, tags: &str| json!({ "id": id, "directory": "12/34", "image": format!("{id}.jpg"), "rating": rating, "tags": tags, "score": 50 });
        let v = json!([post(1, "safe", "ken_kaneki solo"), post(2, "safe", "loli solo"), post(3, "questionable", "x"), { "directory": "", "image": "" }]);
        let pics = from_safebooru(&v);
        let small = from_safebooru(&json!([{ "id": 4, "directory": 103, "image": "4.png", "rating": "general", "tags": "solo", "sample": true, "sample_url": "https://safebooru.org/samples/103/sample_4.jpg" }, { "id": 5, "directory": "103", "image": "5.mp4", "rating": "general", "tags": "solo" }]));
        assert_eq!(small.iter().map(|p| (p.thumb.as_str(), p.full.as_str())).collect::<Vec<_>>(), [("https://safebooru.org/samples/103/sample_4.jpg", "https://safebooru.org/images/103/4.png")]);
        // Only the safe, clean post, with its picture URL built from directory and name.
        assert_eq!(pics.iter().map(|p| p.full.as_str()).collect::<Vec<_>>(), ["https://safebooru.org/images/12/34/1.jpg"]);
    }

    #[test]
    fn a_picture_that_cant_be_had_leaves_and_its_banner_is_replaced() {
        let pic = |n: &str| Pic { thumb: n.into(), full: n.into(), ..Pic::default() };
        let set = |a: &str, b: &str, options: &[&str]| Set { avatar: Some(pic(a)), banner: Some(pic(b)), options: options.iter().map(|o| pic(o)).collect(), ..Set::default() };
        let mut s = Studio { found: vec![set("a", "x", &["x", "y"]), set("x", "y", &[]), set("b", "x", &[])], ..Studio::default() };
        s.pictures.insert("x".into(), Shown::Gone(String::new()));
        s.weed();
        let left: Vec<_> = s.found.iter().map(|f| (f.avatar.as_ref().unwrap().full.as_str(), f.banner.as_ref().map(|b| b.full.as_str()))).collect();
        assert_eq!(left, [("a", Some("y")), ("b", None)]);
        let v = json!({ "results": [{ "url": "https://nekos.best/api/v2/neko/a.png", "artist_name": "Ann", "source_url": "https://x.org/1" }, { "url": "http://no" }] });
        assert_eq!(from_nekos(&v), [Pic { thumb: "https://nekos.best/api/v2/neko/a.png".into(), full: "https://nekos.best/api/v2/neko/a.png".into(), page: "https://x.org/1".into(), credit: "Ann · nekos.best".into() }]);
    }

    #[test]
    fn more_of_a_list_is_its_next_page() {
        let mut s = Studio::default();
        // Every query carries the page: page=n / page:n, or Safebooru's 0-based pid=n-1.
        let page = |jobs: &[Job], n: u8| !jobs.is_empty() && jobs.iter().all(|j| matches!(j, Job::Ask { tag, .. } if tag.contains(&format!("page={n}")) || tag.contains(&format!("page:{n}")) || tag.contains(&format!("pid={}", n - 1))));
        assert!(page(&s.by_name("Gojo"), 1) && page(&s.more(), 2));
        assert!(page(&s.begin("Dark", Asked::Shelf(6)), 1));
        assert!(page(&s.begin("Anime boys", Asked::Shelf(0)), 1) && page(&s.more(), 2));
    }

    #[test]
    fn a_thing_category_brings_real_photos_not_anime() {
        // "Cars" (index 12) is a thing, not an anime tag: real photos, never AniList.
        assert_eq!(SHELVES[12].0, "Cars");
        let jobs = Studio::default().begin("Cars", Asked::Shelf(12));
        assert!(jobs.iter().any(|j| matches!(j, Job::Ask { url, .. } if url.contains("api.openverse.org"))), "real photos");
        assert!(jobs.iter().any(|j| matches!(j, Job::Ask { url, .. } if url.contains("wallhaven.cc"))), "wallpapers");
        assert!(jobs.iter().all(|j| !matches!(j, Job::Ask { url, .. } if url.contains("graphql.anilist"))), "no anime");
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
        assert!(again.iter().all(|j| !matches!(j, Job::Ask { tag, .. } if tag.contains("graphql.anilist"))));
        assert_eq!(s.found.len(), 1);
    }
}
