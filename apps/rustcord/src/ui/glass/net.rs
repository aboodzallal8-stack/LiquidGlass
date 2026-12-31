//! What LiquidGlass asks of the network, away from the interface: searches of
//! public picture services, and the pictures themselves.

use super::eyes::{self, Gist};
use crate::backend::{Emitter, Event};
use eframe::egui;
use serde_json::Value;
use std::time::Duration;

/// Answers and pictures bigger than this aren't read.
const MOST_JSON: usize = 4 << 20;
const MOST_PICTURE: usize = 16 << 20;
/// How wide a picture is kept to be shown in a card.
const THUMB: u32 = 420;

#[derive(Clone, Debug)]
pub enum Body {
    None,
    Json(Value),
    Picture(std::sync::Arc<[u8]>),
}

#[derive(Clone, Debug)]
pub enum Job {
    /// A service's answer. `tag` says which question it is to.
    Ask { tag: String, url: String, body: Body },
    /// A picture as a card shows it, and its two main colours.
    /// (Its full size too, for where the small one isn't given.)
    Thumb { url: String, full: String },
    /// A picture as it is, to use.
    Whole(String),
    /// The picture behind a link: it itself, or the one its page shows for itself.
    Link(String),
    /// The address of the picture, clip or song itself behind a link.
    Real(String),
    /// Songs whose name is like this (iTunes Search).
    Songs(String),
    /// Half a minute of the song that is called this: all there are, so that
    /// one that doesn't play has another (iTunes, then Deezer).
    Clip { words: String, title: String },
    /// What a picture of yours (a small JPEG) is of.
    Look(std::sync::Arc<[u8]>),
    /// The model that sees that (see `eyes.rs`).
    Model,
    /// All pictures in a folder of this computer.
    Folder(std::path::PathBuf),
    /// What a widget of yours says, given to Discord with its application's key.
    Board { app: String, user: u64, key: String, data: Value },
    /// LiquidGlass's own updates (see `updates.rs`).
    Update(super::updates::Step),
}

pub struct Thumb {
    pub pixels: egui::ColorImage,
    pub size: [u32; 2],
    pub colours: [super::model::Rgb; 4],
    /// A banner made of it.
    pub made: egui::ColorImage,
}

pub enum Answer {
    Asked { tag: String, result: Result<Value, String> },
    Thumb { url: String, result: Result<Thumb, String> },
    Whole { url: String, result: Result<Vec<u8>, String> },
    Real { url: String, result: Result<String, String> },
    Songs { query: String, result: Result<Vec<Song>, String> },
    /// What the picture at `url` is of, a moment after [`Answer::Thumb`].
    Seen { url: String, sense: Option<Gist> },
    Look(Option<Gist>),
    /// How much of it is here, or that it is.
    Model(Result<f32, String>),
    /// Some more of a folder's pictures, and how many it has in all.
    Folder { of: std::path::PathBuf, all: usize, more: Vec<(String, Gist)>, done: bool },
    Board(Result<(), String>),
    Update(super::updates::News),
}

/// A song found: what to show and what plays.
#[derive(Clone, Debug)]
pub struct Song {
    pub title: String,
    pub artist: String,
    pub art: String,
    /// A 30-second clip that plays here (empty if the service gave none).
    pub preview: String,
}

/// The address of a file here, in a [`super::studio::Pic`].
pub const LOCAL: &str = "file://";

/// Who asks, for the services asked.
const ME: &str = concat!("RustCord-LiquidGlass/", env!("CARGO_PKG_VERSION"));
const HOME: &str = "https://github.com/aboodzallal8-stack/LiquidGlass";

/// `url`, or where a test has the same instead.
pub(crate) fn at(url: &str) -> String {
    match crate::diagnostics::dev_var("RUSTCORD_DEV_GLASS_NET") {
        Ok(base) => format!("{base}/{}", url.trim_start_matches("https://")),
        Err(_) => url.to_owned(),
    }
}

pub(super) fn get(client: &reqwest::Client, url: &str) -> reqwest::RequestBuilder {
    client.get(at(url)).header(reqwest::header::USER_AGENT, ME).timeout(Duration::from_secs(30))
}

/// What went wrong, for people.
fn failed(e: reqwest::Error) -> String {
    if e.is_timeout() { "it took too long to answer".into() } else { e.without_url().to_string() }
}

/// The body of `sent`, no more than `most` bytes of it.
pub(super) async fn read(sent: reqwest::RequestBuilder, most: usize, so_far: impl Fn(usize)) -> Result<Vec<u8>, String> {
    let mut answer = sent.send().await.map_err(failed)?;
    let status = answer.status();
    if status.as_u16() == 429 || status.as_u16() == 402 {
        return Err("too many searches just now: try again in a few minutes".into());
    }
    if !status.is_success() {
        return Err(match status.as_u16() {
            401 | 403 => "it doesn't allow this".into(),
            404 | 410 => "it isn't there any more".into(),
            code => format!("it answered with error {code}"),
        });
    }
    let mut body = Vec::new();
    while let Some(chunk) = answer.chunk().await.map_err(failed)? {
        if body.len() + chunk.len() > most {
            return Err(format!("it is over {} MB", most >> 20));
        }
        body.extend_from_slice(&chunk);
        so_far(body.len());
    }
    Ok(body)
}

/// Discord's Application Identity Profile API: what a widget shows of `user`.
async fn board(client: &reqwest::Client, app: &str, user: u64, key: &str, data: &Value) -> Result<(), String> {
    let answer = client
        .patch(at(&format!("https://discord.com/api/v10/applications/{app}/users/{user}/identities/0/profile")))
        .header(reqwest::header::USER_AGENT, "DiscordBot (https://github.com/aboodzallal8-stack/LiquidGlass, 1)")
        .header(reqwest::header::AUTHORIZATION, format!("Bot {key}"))
        .header(reqwest::header::CONTENT_TYPE, "application/json")
        .body(data.to_string())
        .timeout(Duration::from_secs(30))
        .send()
        .await
        .map_err(failed)?;
    let status = answer.status().as_u16();
    if answer.status().is_success() {
        return Ok(());
    }
    let said: Value = answer.bytes().await.ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    Err(match status {
        401 => "the bot token isn't right".into(),
        403 => "the application isn't allowed yet: do step 4, and check that the widget is published".into(),
        429 => "too many searches just now: try again in a few minutes".into(),
        _ => said["message"].as_str().map_or_else(|| format!("it answered with error {status}"), str::to_owned),
    })
}

async fn ask(client: &reqwest::Client, url: &str, body: Body) -> Result<Value, String> {
    let sent = match body {
        Body::None => get(client, url),
        // (AniList refuses whoever doesn't say where they come from.)
        Body::Json(json) => client.post(at(url)).header(reqwest::header::CONTENT_TYPE, "application/json").header(reqwest::header::USER_AGENT, ME).header(reqwest::header::REFERER, HOME).body(json.to_string()).timeout(Duration::from_secs(20)),
        Body::Picture(bytes) => client.post(at(url)).header(reqwest::header::CONTENT_TYPE, "image/jpeg").body(bytes.to_vec()).timeout(Duration::from_secs(60)),
    }
    .header(reqwest::header::ACCEPT, "application/json");
    serde_json::from_slice(&read(sent, MOST_JSON, |_| {}).await?).map_err(|_| "its answer can't be read".into())
}

/// A picture somebody chose or found, small and with its colours.
pub fn thumb(bytes: &[u8]) -> Result<Thumb, String> {
    let picture = crate::net_images::decode_limited(bytes).map_err(|_| "it isn't a picture".to_owned())?;
    let size = [picture.width(), picture.height()];
    let small = picture.thumbnail(THUMB, THUMB).to_rgba8();
    let [w, h] = [small.width() as usize, small.height() as usize];
    let raw = crate::palette::scheme(small.as_raw(), w, h);
    let [a, b] = crate::palette::harmonious(raw);
    // The two middle colours are made to go together, so the banner, the swatches
    // and the profile all share one coordinated pair.
    let colours = [raw[0], a, b, raw[3]];
    let made = made_banner(&image::DynamicImage::ImageRgba8(small.clone()), colours, 340);
    Ok(Thumb { colours, made: egui::ColorImage::from_rgb([340, 120], made.as_raw()), pixels: egui::ColorImage::from_rgba_unmultiplied([w, h], small.as_raw()), size })
}

/// What a page says of itself in its `<meta>` called `name`, if that is an address.
fn meta(page: &str, name: &str) -> Option<String> {
    said(page, name).filter(|url| url.starts_with("https://"))
}

fn said(page: &str, name: &str) -> Option<String> {
    let named = [format!("\"{name}\""), format!("'{name}'")];
    let tag = page.split("<meta").skip(1).filter_map(|t| t.split('>').next()).find(|t| named.iter().any(|n| t.contains(n.as_str())))?;
    let after = tag.split_once("content=")?.1;
    let quote = after.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    Some(after[1..].split(quote).next()?.replace("&amp;", "&"))
}

/// The picture a page gives for previews of itself (`og:image`), as chats show it.
fn preview(page: &str) -> Option<String> {
    meta(page, "og:image")
}

/// The file's kind an address ends in ("gif"), in small letters.
pub fn ending(url: &str) -> String {
    let path = url.split(['?', '#']).next().unwrap_or_default();
    path.rsplit('/').next().and_then(|f| f.rsplit_once('.')).map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default()
}

/// What a page shows: what moves before what stands still.
fn shown_by(page: &str) -> Option<String> {
    let of = |name| meta(page, name);
    let still = of("og:image");
    let clip = || ["og:video:secure_url", "og:video:url", "og:video"].into_iter().filter_map(of).find(|u| ending(u) == "mp4");
    still.clone().filter(|u| ending(u) == "gif").or_else(clip).or(still)
}

/// Songs whose name or artist is like `words`, from Apple's free search.
fn https(v: &Value) -> Option<String> {
    v.as_str().filter(|s| s.starts_with("https://")).map(str::to_owned)
}

async fn songs(client: &reqwest::Client, words: &str) -> Result<Vec<Song>, String> {
    if words.starts_with("https://") {
        return song_behind(client, words).await;
    }
    let mut found = apple(client, "search", &[("term", words), ("media", "music"), ("entity", "song"), ("limit", "24")]).await?;
    // (Its American shop lacks many Arabic songs.)
    if found.len() < 12 {
        let more = apple(client, "search", &[("term", words), ("media", "music"), ("entity", "song"), ("limit", "24"), ("country", "SA")]).await.unwrap_or_default();
        found.extend(more);
        let mut seen = std::collections::HashSet::new();
        found.retain(|s| seen.insert((s.title.to_lowercase(), s.artist.to_lowercase())));
    }
    Ok(found)
}

async fn clips(client: &reqwest::Client, words: &str, title: &str) -> Result<Vec<Song>, String> {
    let ask = |w: &str| [("term", w.to_owned()), ("media", "music".into()), ("entity", "song".into()), ("limit", "12".into())];
    let mut found = Vec::new();
    let mut error = None;
    // (By its name alone too: a video's channel isn't always who sings.)
    for term in [words, title] {
        let asked = ask(term);
        let asked: Vec<(&str, &str)> = asked.iter().map(|(k, v)| (*k, v.as_str())).collect();
        match apple(client, "search", &asked).await {
            Ok(more) => found.extend(more),
            Err(e) => error = Some(e),
        }
        if let Ok(url) = reqwest::Url::parse_with_params("https://api.deezer.com/search", [("q", term), ("limit", "12")]) {
            let v = read(get(client, url.as_str()), MOST_JSON, |_| {}).await.ok().and_then(|b| serde_json::from_slice(&b).ok());
            found.extend(from_deezer(&v.unwrap_or_default()));
        }
        if words == title {
            break;
        }
    }
    match error {
        Some(e) if found.is_empty() => Err(e),
        _ => Ok(found),
    }
}

fn from_deezer(v: &Value) -> Vec<Song> {
    let of = |r: &Value| Some(Song { title: r["title"].as_str()?.to_owned(), artist: r["artist"]["name"].as_str().unwrap_or_default().to_owned(), art: https(&r["album"]["cover_big"]).unwrap_or_default(), preview: https(&r["preview"]).unwrap_or_default() });
    v["data"].as_array().into_iter().flatten().filter_map(of).collect()
}

async fn apple(client: &reqwest::Client, what: &str, asked: &[(&str, &str)]) -> Result<Vec<Song>, String> {
    let url = reqwest::Url::parse_with_params(&format!("https://itunes.apple.com/{what}"), asked).map_err(|_| "bad search".to_owned())?;
    let v: Value = serde_json::from_slice(&read(get(client, url.as_str()), MOST_JSON, |_| {}).await?).map_err(|_| "its answer can't be read".to_owned())?;
    Ok(from_apple(&v))
}

fn from_apple(v: &Value) -> Vec<Song> {
    let of = |r: &Value| {
        // A bigger cover than the 100px one it gives.
        let art = https(&r["artworkUrl100"]).map(|u| u.replace("100x100bb", "300x300bb")).unwrap_or_default();
        Some(Song { title: r["trackName"].as_str()?.to_owned(), artist: r["artistName"].as_str().unwrap_or_default().to_owned(), art, preview: https(&r["previewUrl"]).unwrap_or_default() })
    };
    v["results"].as_array().into_iter().flatten().filter_map(of).collect()
}

/// The song a link leads to first, then those of Apple's that sound like it
/// (whose clips play here, as a page's song can't).
async fn song_behind(client: &reqwest::Client, link: &str) -> Result<Vec<Song>, String> {
    let url = reqwest::Url::parse(link).map_err(|_| "A link starts with https://".to_owned())?;
    let name = || url.path_segments().and_then(|mut p| p.next_back()).unwrap_or_default().to_owned();
    if super::bio::plays_here(link) {
        return Ok(vec![Song { title: name(), artist: String::new(), art: String::new(), preview: link.to_owned() }]);
    }
    let host = url.host_str().unwrap_or_default();
    let is = |of: &str| host == of || host.strip_suffix(of).is_some_and(|h| h.ends_with('.'));
    if let Some((_, id)) = url.query_pairs().find(|(k, _)| k == "i").filter(|_| is("music.apple.com")) {
        return apple(client, "lookup", &[("id", &id)]).await;
    }
    let told = if is("youtube.com") || is("youtu.be") {
        Some("https://www.youtube.com/oembed")
    } else if is("soundcloud.com") {
        Some("https://soundcloud.com/oembed")
    } else if is("spotify.com") {
        Some("https://open.spotify.com/oembed")
    } else {
        None
    };
    let song = match told {
        Some(service) => {
            let ask = reqwest::Url::parse_with_params(service, [("format", "json"), ("url", link)]).map_err(|_| "bad search".to_owned())?;
            let v: Value = serde_json::from_slice(&read(get(client, ask.as_str()), MOST_JSON, |_| {}).await?).map_err(|_| "its answer can't be read".to_owned())?;
            let text = |key: &str| v[key].as_str().unwrap_or_default().to_owned();
            Song { title: text("title"), artist: text("author_name"), art: https(&v["thumbnail_url"]).unwrap_or_default(), preview: link.to_owned() }
        }
        None => {
            let page = read(get(client, link), MOST_JSON, |_| {}).await?;
            let page = String::from_utf8_lossy(&page);
            Song { title: said(&page, "og:title").unwrap_or_else(name), artist: String::new(), art: preview(&page).unwrap_or_default(), preview: link.to_owned() }
        }
    };
    let like = plain_title(&song.title);
    let more = if like.is_empty() { Vec::new() } else { apple(client, "search", &[("term", &like), ("media", "music"), ("entity", "song"), ("limit", "8")]).await.unwrap_or_default() };
    // (The same song of Apple's goes first: it plays here, with its own cover.)
    let named = song.title.to_lowercase();
    let same = more.iter().position(|s| !s.preview.is_empty() && !s.title.is_empty() && named.contains(&s.title.to_lowercase()));
    let mut found = Vec::new();
    let mut more = more;
    found.extend(same.map(|i| more.remove(i)));
    found.push(song);
    found.extend(more);
    Ok(found)
}

/// A video's title without what isn't the song's: "(Official Video)", "[4K]", "| Lyrics".
pub(super) fn plain_title(title: &str) -> String {
    let mut depth = 0;
    let open: String = title
        .chars()
        .filter(|c| match c {
            '(' | '[' | '{' => {
                depth += 1;
                false
            }
            ')' | ']' | '}' => {
                depth = (depth - 1).max(0);
                false
            }
            _ => depth == 0,
        })
        .collect();
    let first = open.split('|').next().unwrap_or_default().replace(" - ", " ");
    first.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `url` itself if it is a picture, a clip or a song, else what its page shows.
async fn real(client: &reqwest::Client, url: &str) -> Result<String, String> {
    let sent = get(client, url).send().await.map_err(failed)?;
    let kind = sent.headers().get(reqwest::header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or_default().to_owned();
    if sent.status().is_success() && ["image/", "video/mp4", "audio/"].iter().any(|k| kind.starts_with(k)) {
        return Ok(url.to_owned());
    }
    drop(sent);
    let page = read(get(client, url), MOST_JSON, |_| {}).await?;
    let found = shown_by(&String::from_utf8_lossy(&page)).ok_or("there is no picture behind this link")?;
    Ok(super::pins::picture(&found).unwrap_or(found))
}

async fn linked(client: &reqwest::Client, url: &str) -> Result<Vec<u8>, String> {
    let bytes = read(get(client, url), MOST_PICTURE, |_| {}).await?;
    if image::guess_format(&bytes).is_ok() {
        return Ok(bytes);
    }
    let picture = preview(&String::from_utf8_lossy(&bytes)).ok_or("there is no picture behind this link")?;
    // (Pinterest's is a small one.)
    read(get(client, &super::pins::picture(&picture).unwrap_or(picture)), MOST_PICTURE, |_| {}).await
}

/// A picture on the web, or one of this computer's; `secs` for each of two tries.
async fn picture(client: &reqwest::Client, url: &str, secs: u64) -> Result<Vec<u8>, String> {
    let Some(path) = url.strip_prefix(LOCAL).map(std::path::PathBuf::from) else {
        // (Once more if it got stuck: many are asked for at a time.)
        let once = || read(get(client, url).timeout(Duration::from_secs(secs)), MOST_PICTURE, |_| {});
        return match once().await {
            Err(_) => once().await,
            got => got,
        };
    };
    tokio::task::spawn_blocking(move || eyes::read_picture(&path)).await.unwrap_or_else(|e| Err(e.to_string()))
}

/// What a picture is of, if the model is here. (Each takes a whole core for
/// a quarter of a second, so others are left for everything else.)
async fn seen(rgb: image::RgbImage) -> Option<Gist> {
    static FEW: std::sync::LazyLock<tokio::sync::Semaphore> = std::sync::LazyLock::new(|| tokio::sync::Semaphore::new(eyes::cores()));
    if !eyes::here() {
        return None;
    }
    let _one = FEW.acquire().await.ok()?;
    tokio::task::spawn_blocking(move || eyes::look(&rgb)).await.ok().flatten()
}

pub fn spawn(client: reqwest::Client, job: Job, em: Emitter) {
    tokio::spawn(async move {
        let answer = match job {
            Job::Ask { tag, url, body } => Answer::Asked { result: ask(&client, &url, body).await, tag },
            Job::Thumb { url, full } => {
                let small = async |url: &str, secs: u64| match picture(&client, url, secs).await {
                    Ok(bytes) => tokio::task::spawn_blocking(move || thumb(&bytes)).await.unwrap_or_else(|e| Err(e.to_string())),
                    Err(e) => Err(e),
                };
                let mut result = small(&url, 12).await;
                if result.is_err() && full != url && !full.is_empty() {
                    result = small(&full, 30).await;
                }
                let rgb = result.as_ref().ok().and_then(|t| image::RgbImage::from_raw(t.pixels.size[0] as u32, t.pixels.size[1] as u32, t.pixels.pixels.iter().flat_map(|p| [p.r(), p.g(), p.b()]).collect()));
                em.emit(Event::Glass(Box::new(Answer::Thumb { url: url.clone(), result })));
                let Some(rgb) = rgb else { return };
                Answer::Seen { sense: seen(rgb).await, url }
            }
            Job::Look(jpeg) => Answer::Look(match image::load_from_memory(&jpeg) {
                Ok(p) => seen(p.to_rgb8()).await,
                Err(_) => None,
            }),
            Job::Model => {
                let said = std::sync::atomic::AtomicUsize::new(0);
                let going = |n: usize| {
                    let part = n * 100 / eyes::SIZE;
                    if part > said.swap(part, std::sync::atomic::Ordering::Relaxed) {
                        em.emit(Event::Glass(Box::new(Answer::Model(Ok(part as f32 / 101.0)))));
                    }
                };
                let got = match read(get(&client, eyes::URL).timeout(Duration::from_secs(3600)), eyes::SIZE, going).await {
                    Ok(bytes) => tokio::task::spawn_blocking(move || eyes::keep(&bytes)).await.unwrap_or_else(|e| Err(e.to_string())),
                    Err(e) => Err(e),
                };
                Answer::Model(got.map(|()| 1.0))
            }
            Job::Folder(of) => {
                let _ = tokio::task::spawn_blocking(move || eyes::folder(&of, |all, more, done| em.emit(Event::Glass(Box::new(Answer::Folder { of: of.clone(), all, more, done }))))).await;
                return;
            }
            Job::Whole(url) => Answer::Whole { result: picture(&client, &url, 30).await, url },
            Job::Link(url) => Answer::Whole { result: linked(&client, &url).await, url },
            Job::Real(url) => Answer::Real { result: real(&client, &url).await, url },
            Job::Clip { words, title } => Answer::Songs { result: clips(&client, &words, &title).await, query: words },
            Job::Songs(query) => Answer::Songs { result: songs(&client, &query).await, query },
            Job::Board { app, user, key, data } => Answer::Board(board(&client, &app, user, &key, &data).await),
            Job::Update(step) => return super::updates::run(&client, step, &em).await,
        };
        em.emit(Event::Glass(Box::new(answer)));
    });
}

/// A banner made of a picture itself, for one that has none that goes with it:
/// the picture on the right, melting into its own colours. `w` pixels wide.
pub fn made_banner(picture: &image::DynamicImage, scheme: [super::model::Rgb; 4], w: u32) -> image::RgbImage {
    let h = w * 6 / 17;
    let (pw, ph) = (picture.width().max(1), picture.height().max(1));
    // What lies behind: the picture, so blurred that only its colours are left.
    // (Made small: a blur has nothing to lose.)
    let back = picture.resize_to_fill(68, 24, image::imageops::FilterType::Triangle).blur(5.0).resize_exact(w, h, image::imageops::FilterType::CatmullRom).to_rgb8();
    // The picture on the right half, from near its top, where the face is.
    let shown = w * 46 / 100;
    let scale = (shown as f32 / pw as f32).max(h as f32 / ph as f32);
    let sized = picture.resize_exact((pw as f32 * scale).ceil() as u32, (ph as f32 * scale).ceil() as u32, image::imageops::FilterType::Lanczos3).to_rgba8();
    let top = ((sized.height() - h.min(sized.height())) as f32 * 0.18) as u32;
    let left = (sized.width() - shown.min(sized.width())) / 2;
    let light = |c: super::model::Rgb| c.map(f32::from);
    let [ground, accent, second, _] = scheme.map(light);
    image::RgbImage::from_fn(w, h, |x, y| {
        let (u, v) = (x as f32 / w as f32, y as f32 / h as f32);
        let mut c = back.get_pixel(x, y).0.map(f32::from);
        let mix = |c: [f32; 3], to: [f32; 3], k: f32| -> [f32; 3] { std::array::from_fn(|i| c[i] + (to[i] - c[i]) * k) };
        c = mix(c, ground, 0.42 * (1.0 - u) + 0.10);
        // Two soft beams across it.
        let beam = |at: f32, wide: f32| (-((u + v * 0.35 - at) / wide).powi(2)).exp();
        c = mix(c, accent, 0.38 * beam(0.30, 0.10));
        c = mix(c, second, 0.26 * beam(0.52, 0.07));
        let from = w - shown;
        if x >= from {
            let p = sized.get_pixel((x - from + left).min(sized.width() - 1), (y + top).min(sized.height() - 1)).0;
            let k = ((x - from) as f32 / (shown as f32 * 0.55)).min(1.0);
            c = mix(c, [p[0], p[1], p[2]].map(f32::from), k * k * (3.0 - 2.0 * k) * f32::from(p[3]) / 255.0);
        }
        image::Rgb(c.map(|v| v.round().clamp(0.0, 255.0) as u8))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picture_of_a_page_is_the_one_it_gives_for_previews() {
        let page = |tag: &str| format!("<head><meta charset=utf-8><meta property=\"og:title\" content=\"x\">{tag}</head>");
        assert_eq!(preview(&page(r#"<meta data-app="true" property="og:image" content="https://i.pinimg.com/a.jpg?a=1&amp;b=2"/>"#)).as_deref(), Some("https://i.pinimg.com/a.jpg?a=1&b=2"));
        assert_eq!(preview(&page("<meta content='https://x.org/b.png' name='og:image'>")).as_deref(), Some("https://x.org/b.png"));
        for no in ["", r#"<meta property="og:image" content="http://x.org/a.jpg">"#, r#"<meta property="og:image">"#, r#"<meta property="og:image" content=é>"#, r#"<meta property="og:image:width" content="9">"#] {
            assert_eq!(preview(&page(no)), None, "{no}");
        }
    }

    #[test]
    fn a_videos_title_becomes_the_songs() {
        for (title, song) in [("The Weeknd - Blinding Lights (Official Video) [4K]", "The Weeknd Blinding Lights"), ("راشد الماجد | المسافر", "راشد الماجد"), ("Plain) one", "Plain one"), ("(all of it)", "")] {
            assert_eq!(plain_title(title), song);
        }
    }

    #[test]
    fn songs_are_read_from_apple() {
        let v: Value = serde_json::json!({"results":[
            {"trackName":"Blinding Lights","artistName":"The Weeknd","artworkUrl100":"https://is1.mzstatic.com/a100x100bb.jpg","previewUrl":"https://audio.itunes.apple.com/clip.m4a"},
            {"trackName":"No art","artistName":"X"}
        ]});
        let out = from_apple(&v);
        assert_eq!(out.len(), 2);
        assert!(out[0].art.ends_with("300x300bb.jpg") && out[0].preview.ends_with(".m4a") && out[0].artist == "The Weeknd");
        // No artwork is allowed (the tile shows a note instead); a .m4a preview plays here.
        assert!(out[1].art.is_empty() && super::super::bio::plays_here(&out[0].preview) && !super::super::bio::plays_here("https://youtube.com/watch"));
    }

    #[test]
    fn a_page_gives_what_moves_first() {
        let page = |tags: &[(&str, &str)]| tags.iter().map(|(n, u)| format!("<meta property=\"{n}\" content=\"{u}\">")).collect::<String>();
        let (gif, mp4, png) = ("https://m.x/a.gif", "https://m.x/a.mp4?b=1", "https://m.x/a.png");
        assert_eq!(shown_by(&page(&[("og:video", mp4), ("og:image", gif)])).as_deref(), Some(gif));
        assert_eq!(shown_by(&page(&[("og:image", png), ("og:video", mp4)])).as_deref(), Some(mp4));
        // (A player's page is no clip.)
        assert_eq!(shown_by(&page(&[("og:video", "https://x.org/embed/1"), ("og:image", png)])).as_deref(), Some(png));
        assert_eq!(shown_by("<html>nothing</html>"), None);
        assert_eq!((ending("https://a.b/c.GIF?x=.png"), ending("https://tenor.com/view/cat-gif-12")), ("gif".into(), String::new()));
    }

    #[test]
    fn a_banner_is_made_of_the_picture_and_its_colours() {
        let p = image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(230, 345, |_, y| image::Rgb(if y < 170 { [250, 60, 60] } else { [20, 30, 90] })));
        let scheme = crate::palette::scheme(p.to_rgba8().as_raw(), 230, 345);
        let b = made_banner(&p, scheme, 1020);
        assert_eq!(b.dimensions(), (1020, 360));
        let right = b.get_pixel(1000, 20).0;
        assert!(right[0] > 230 && right[1] < 90, "the picture itself: {right:?}");
        assert!(crate::palette::apart(scheme, crate::palette::scheme(&b.pixels().flat_map(|p| [p[0], p[1], p[2], 255]).collect::<Vec<_>>(), 1020, 360)) < 0.35);
        // (Very small, very wide and see-through ones too.)
        for (w, h) in [(1, 1), (900, 20), (20, 900)] {
            assert_eq!(made_banner(&image::DynamicImage::new_rgba8(w, h), scheme, 340).dimensions(), (340, 120));
        }
    }
}
