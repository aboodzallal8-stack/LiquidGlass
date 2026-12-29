//! Pinterest's own website in a page inside the Profile Studio. You sign in
//! there as in a browser (RustCord never sees what you type), it stays signed in,
//! and a press on a picture hands that one to the studio. Nothing else is read
//! from the page: only the picture somebody clicked.

use crate::app::RustCord;
use eframe::egui::{self, Rect};
use std::sync::mpsc::{sync_channel, Receiver};
use wry::dpi::{PhysicalPosition, PhysicalSize};
use wry::raw_window_handle::HasWindowHandle;
use wry::{WebContext, WebView, WebViewBuilder};

/// Where the page is to be, and what it is to show.
#[derive(Default)]
pub struct Pins {
    pub open: bool,
    /// The next picture is the open set's banner, not an avatar.
    pub banner: bool,
    /// An address it is to go to next.
    pub go: Option<String>,
    /// Its place, from the frame that is being drawn.
    pub place: Option<Rect>,
    /// What the label on a picture says, in the control centre's language.
    pub label: String,
    view: Option<PinView>,
    pub error: Option<String>,
}

impl Pins {
    /// Opens the page at `url`, or goes there.
    pub fn show(&mut self, url: String, banner: bool) {
        (self.open, self.banner, self.go, self.error) = (true, banner, Some(url), None);
    }
}

struct PinView {
    view: WebView,
    _context: Box<WebContext>,
    picked: Receiver<String>,
    links: Receiver<String>,
    placed: Rect,
}

fn host(url: &str) -> Option<String> {
    let url = reqwest::Url::parse(url).ok()?;
    (url.scheme() == "https").then(|| url.host_str().map(str::to_ascii_lowercase)).flatten()
}

/// `host` is `domain` or under it.
fn under(host: &str, domain: &str) -> bool {
    host == domain || host.strip_suffix(domain).is_some_and(|h| h.ends_with('.'))
}

/// Pinterest itself, by its many countries: pinterest.com, sa.pinterest.com,
/// pinterest.co.uk, pinterest.de…
fn is_pinterest(host: &str) -> bool {
    under(host, "pinterest.com") || ["", "www."].iter().any(|w| host.strip_prefix(w).and_then(|h| h.strip_prefix("pinterest.")).is_some_and(|end| (2..=6).contains(&end.len()) && !end.starts_with("com.") || matches!(end, "com.au" | "com.mx")))
}

/// A link to a page of Pinterest's, its short ones too.
pub fn is_page(url: &str) -> bool {
    host(url).is_some_and(|h| is_pinterest(&h) || h == "pin.it")
}

/// Where the page may go: Pinterest, and who it lets people sign in with.
fn allowed(url: &str) -> bool {
    url == "about:blank" || is_page(url) || host(url).is_some_and(|h| ["accounts.google.com", "www.google.com", "gstatic.com", "recaptcha.net", "facebook.com", "appleid.apple.com", "pinimg.com"].iter().any(|d| under(&h, d)))
}

/// A picture's address from the page, if it is one of Pinterest's: a good size of
/// it, rather than the small one of the list.
pub fn picture(address: &str) -> Option<String> {
    let url = reqwest::Url::parse(address).ok()?;
    if url.scheme() != "https" || url.host_str() != Some("i.pinimg.com") || address.len() > 400 {
        return None;
    }
    let mut parts: Vec<&str> = url.path_segments()?.collect();
    let sized = parts.first()?.split('x').next().is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    if sized {
        parts[0] = "736x";
    }
    Some(format!("https://i.pinimg.com/{}", parts.join("/")))
}

pub fn search_page(words: &str, banner: bool) -> String {
    let words = match (words.trim(), banner) {
        ("", false) => "anime pfp".to_owned(),
        ("", true) => "discord banner".to_owned(),
        (words, false) => format!("{words} pfp"),
        (words, true) => format!("{words} banner"),
    };
    reqwest::Url::parse_with_params("https://www.pinterest.com/search/pins/", [("q", words)]).map_or_else(|_| "https://www.pinterest.com/".into(), Into::into)
}

/// Where the page's sign-in is kept.
fn folder() -> Option<std::path::PathBuf> {
    Some(crate::paths::config_dir()?.join("pinterest"))
}

/// Forgets the sign-in, and closes the page.
pub fn sign_out(pins: &mut Pins) {
    // (Through the page too: on Windows its files are still open just now.)
    if let Some(v) = &pins.view {
        let _ = v.view.clear_all_browsing_data();
    }
    *pins = Pins::default();
    if let Some(folder) = folder().filter(|f| f.is_dir()) {
        if let Err(e) = std::fs::remove_dir_all(&folder) {
            log::warn!("liquid glass: Pinterest's sign-in wasn't removed: {e}");
        }
    }
}

fn bounds(rect: Rect, ppp: f32) -> wry::Rect {
    wry::Rect {
        position: PhysicalPosition::new((rect.left() * ppp) as i32, (rect.top() * ppp) as i32).into(),
        size: PhysicalSize::new((rect.width() * ppp).max(1.0) as u32, (rect.height() * ppp).max(1.0) as u32).into(),
    }
}

impl PinView {
    fn open(parent: &impl HasWindowHandle, ctx: &egui::Context, url: &str, label: &str, rect: Rect, ppp: f32) -> Result<Self, String> {
        #[cfg(target_os = "linux")]
        crate::linux::web_pages_available()?;
        let (send, picked) = sync_channel(4);
        let (send_link, links) = sync_channel(4);
        // (Only this page's script knows it: a frame inside can't hand anything over.)
        let secret = format!("{:032x}:", rand::random::<u128>());
        let script = include_str!("pins.js").replace("__SECRET__", &secret).replace("__LABEL__", &label.replace(['"', '\\', '\u{202b}'], ""));
        let mut context = Box::new(WebContext::new(folder()));
        let (nav_link, ipc_ctx, link_ctx) = (send_link.clone(), ctx.clone(), ctx.clone());
        let start = crate::diagnostics::dev_var("RUSTCORD_DEV_GLASS_PINS").unwrap_or_else(|_| url.to_owned());
        let test = start != url;
        let builder = WebViewBuilder::new_with_web_context(&mut context)
            .with_url(&start)
            .with_devtools(false)
            .with_background_color((24, 24, 30, 255))
            .with_initialization_script(script)
            .with_navigation_handler(move |url| {
                if allowed(&url) || test {
                    return true;
                }
                if crate::embed_view::is_web(&url) {
                    let _ = nav_link.try_send(url);
                }
                false
            })
            .with_new_window_req_handler(move |url, _| {
                if crate::embed_view::is_web(&url) {
                    let _ = send_link.try_send(url);
                    link_ctx.request_repaint();
                }
                wry::NewWindowResponse::Deny
            })
            .with_download_started_handler(|_, _| false)
            .with_ipc_handler(move |request| {
                let from = host(&request.uri().to_string()).is_some_and(|h| is_pinterest(&h));
                if let Some(url) = request.body().strip_prefix(&secret).filter(|_| from || test).and_then(picture) {
                    let _ = send.try_send(url);
                    ipc_ctx.request_repaint();
                }
            })
            .with_bounds(bounds(rect, ppp));
        let view = crate::login_view::build_hidden(builder, parent).map_err(|e| e.to_string())?;
        Ok(Self { view, _context: context, picked, links, placed: rect })
    }
}

impl RustCord {
    /// After a frame: the page is where the studio left room for it, and gone
    /// when it didn't.
    pub(crate) fn manage_pins(&mut self, ctx: &egui::Context, frame: &eframe::Frame) {
        super::eyes::rest();
        let pins = &mut self.glass.studio.pins;
        let Some(rect) = pins.place.take().filter(|_| pins.open) else {
            pins.view = None;
            return;
        };
        let ppp = ctx.pixels_per_point();
        let mut picked = None;
        match &mut pins.view {
            Some(v) => {
                if v.placed != rect {
                    let _ = v.view.set_bounds(bounds(rect, ppp));
                    v.placed = rect;
                }
                if let Some(url) = pins.go.take() {
                    let _ = v.view.load_url(&url);
                }
                for link in v.links.try_iter() {
                    ctx.open_url(egui::OpenUrl::new_tab(link));
                }
                picked = v.picked.try_iter().last();
            }
            None if pins.error.is_none() => {
                let url = pins.go.take().unwrap_or_else(|| search_page("", pins.banner));
                match PinView::open(frame, ctx, &url, &pins.label, rect, ppp) {
                    Ok(v) => pins.view = Some(v),
                    Err(e) => pins.error = Some(e),
                }
            }
            None => {}
        }
        if let Some(url) = picked {
            self.studio_take_link(url);
            ctx.request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_pinterest_and_its_sign_ins_open_in_the_page() {
        for yes in ["https://www.pinterest.com/login/", "https://sa.pinterest.com/pin/1/", "https://www.pinterest.co.uk/", "https://pinterest.de/", "https://pin.it/abc", "https://accounts.google.com/x", "about:blank"] {
            assert!(allowed(yes), "{yes}");
        }
        for no in ["http://www.pinterest.com/", "https://pinterest.com.evil.net/", "https://evilpinterest.com/", "https://evilpin.it/", "https://pinterest.evil-site.com/", "https://discord.com/", "file:///etc/passwd", "javascript:1"] {
            assert!(!allowed(no), "{no}");
        }
    }

    #[test]
    fn a_clicked_picture_is_a_good_size_and_only_pinterests() {
        assert_eq!(picture("https://i.pinimg.com/236x/ab/cd/ef/x.jpg").as_deref(), Some("https://i.pinimg.com/736x/ab/cd/ef/x.jpg"));
        assert_eq!(picture("https://i.pinimg.com/75x75_RS/ab/x.jpg").as_deref(), Some("https://i.pinimg.com/736x/ab/x.jpg"));
        assert_eq!(picture("https://i.pinimg.com/originals/ab/x.png").as_deref(), Some("https://i.pinimg.com/originals/ab/x.png"));
        for no in ["https://evil.com/236x/a.jpg", "http://i.pinimg.com/a.jpg", "nonsense"] {
            assert_eq!(picture(no), None, "{no}");
        }
        assert!(search_page("a&b", false).contains("q=a%26b+pfp") && search_page(" x ", true).ends_with("q=x+banner"));
    }
}
