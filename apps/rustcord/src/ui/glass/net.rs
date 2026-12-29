//! What LiquidGlass asks of the network, away from the interface: searches of
//! public picture services, and the pictures themselves.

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
    Thumb(String),
    /// A picture as it is, to use.
    Whole(String),
    /// The picture behind a link: it itself, or the one its page shows for itself.
    Link(String),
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
    Update(super::updates::News),
}

/// `url`, or where a test has the same instead.
fn at(url: &str) -> String {
    match crate::diagnostics::dev_var("RUSTCORD_DEV_GLASS_NET") {
        Ok(base) => format!("{base}/{}", url.trim_start_matches("https://")),
        Err(_) => url.to_owned(),
    }
}

pub(super) fn get(client: &reqwest::Client, url: &str) -> reqwest::RequestBuilder {
    client.get(at(url)).header(reqwest::header::USER_AGENT, concat!("RustCord-LiquidGlass/", env!("CARGO_PKG_VERSION"))).timeout(Duration::from_secs(30))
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

async fn ask(client: &reqwest::Client, url: &str, body: Body) -> Result<Value, String> {
    let sent = match body {
        Body::None => get(client, url),
        Body::Json(json) => client.post(at(url)).header(reqwest::header::CONTENT_TYPE, "application/json").body(json.to_string()).timeout(Duration::from_secs(30)),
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
    let colours = crate::palette::scheme(small.as_raw(), w, h);
    let made = made_banner(&image::DynamicImage::ImageRgba8(small.clone()), colours, 340);
    Ok(Thumb { colours, made: egui::ColorImage::from_rgb([340, 120], made.as_raw()), pixels: egui::ColorImage::from_rgba_unmultiplied([w, h], small.as_raw()), size })
}

/// The picture a page gives for previews of itself (`og:image`), as chats show it.
fn preview(page: &str) -> Option<String> {
    let tag = page.split("<meta").skip(1).filter_map(|t| t.split('>').next()).find(|t| ["\"og:image\"", "'og:image'"].iter().any(|n| t.contains(n)))?;
    let after = tag.split_once("content=")?.1;
    let quote = after.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    let url = after[1..].split(quote).next()?.replace("&amp;", "&");
    url.starts_with("https://").then_some(url)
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

pub fn spawn(client: reqwest::Client, job: Job, em: Emitter) {
    tokio::spawn(async move {
        let answer = match job {
            Job::Ask { tag, url, body } => Answer::Asked { result: ask(&client, &url, body).await, tag },
            Job::Thumb(url) => {
                let result = match read(get(&client, &url), MOST_PICTURE, |_| {}).await {
                    Ok(bytes) => tokio::task::spawn_blocking(move || thumb(&bytes)).await.unwrap_or_else(|e| Err(e.to_string())),
                    Err(e) => Err(e),
                };
                Answer::Thumb { url, result }
            }
            Job::Whole(url) => Answer::Whole { result: read(get(&client, &url), MOST_PICTURE, |_| {}).await, url },
            Job::Link(url) => Answer::Whole { result: linked(&client, &url).await, url },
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
