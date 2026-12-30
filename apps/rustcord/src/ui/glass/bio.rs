//! Your bio page: a one-link personal profile in the style of halo.rip. It is
//! edited in the control centre, kept on this device, and exported as one
//! standalone HTML file (styles and script inside it) that you host and share.
//! Nothing here is public until you put the file somewhere yourself.

use super::model::{self, Bio, CustomBadge, Section};

/// HTML-escape text that goes between tags.
fn esc(s: &str) -> String {
    s.chars()
        .flat_map(|c| match c {
            '&' => "&amp;".chars().collect::<Vec<_>>(),
            '<' => "&lt;".chars().collect(),
            '>' => "&gt;".chars().collect(),
            '"' => "&quot;".chars().collect(),
            '\'' => "&#39;".chars().collect(),
            c => vec![c],
        })
        .collect()
}

/// A link kept only if it is a real web address, escaped for an attribute.
fn link(url: &str) -> Option<String> {
    let url = url.trim();
    (url.starts_with("https://") || url.starts_with("http://")).then(|| esc(url))
}

/// A picture link, escaped for a CSS `url(...)` or an attribute.
fn pic(url: &str) -> Option<String> {
    let url = url.trim();
    (url.starts_with("https://") || url.starts_with("http://")).then(|| esc(url))
}

fn hex(c: model::Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

/// The brand icon for a social, or a generic globe. Simple one-path SVGs.
fn social_icon(kind: &str) -> &'static str {
    match kind.trim().to_ascii_lowercase().as_str() {
        "youtube" => "<svg viewBox='0 0 24 24'><path d='M23 7.5a3 3 0 0 0-2.1-2.1C19 5 12 5 12 5s-7 0-8.9.4A3 3 0 0 0 1 7.5 31 31 0 0 0 .6 12 31 31 0 0 0 1 16.5a3 3 0 0 0 2.1 2.1C5 19 12 19 12 19s7 0 8.9-.4a3 3 0 0 0 2.1-2.1 31 31 0 0 0 .4-4.5 31 31 0 0 0-.4-4.5zM9.8 15.3V8.7l5.7 3.3z'/></svg>",
        "github" => "<svg viewBox='0 0 24 24'><path d='M12 1a11 11 0 0 0-3.5 21.4c.6.1.8-.2.8-.5v-2c-3 .6-3.7-1.3-3.7-1.3-.5-1.3-1.2-1.6-1.2-1.6-1-.7.1-.7.1-.7 1.1.1 1.7 1.2 1.7 1.2 1 1.7 2.6 1.2 3.2.9.1-.7.4-1.2.7-1.5-2.4-.3-5-1.2-5-5.4 0-1.2.4-2.2 1.1-3-.1-.3-.5-1.4.1-2.9 0 0 .9-.3 3 1.1a10 10 0 0 1 5.5 0c2.1-1.4 3-1.1 3-1.1.6 1.5.2 2.6.1 2.9.7.8 1.1 1.8 1.1 3 0 4.2-2.6 5.1-5 5.4.4.3.8 1 .8 2.1v3c0 .3.2.6.8.5A11 11 0 0 0 12 1z'/></svg>",
        "tiktok" => "<svg viewBox='0 0 24 24'><path d='M16.5 3c.3 2.1 1.5 3.4 3.5 3.6v2.4c-1.2.1-2.3-.3-3.5-1v6.3a5.6 5.6 0 1 1-5.6-5.6c.3 0 .6 0 .9.1v2.5a3.1 3.1 0 1 0 2.2 3V3z'/></svg>",
        "twitch" => "<svg viewBox='0 0 24 24'><path d='M4 2 3 6v13h4v3h3l3-3h4l5-5V2zm16 9-3 3h-4l-3 3v-3H6V4h14zM15 7h-2v4h2zm-5 0H8v4h2z'/></svg>",
        "instagram" => "<svg viewBox='0 0 24 24'><path d='M12 2c2.7 0 3 0 4.1.1 2.7.1 4 1.4 4.1 4.1 0 1.1.1 1.4.1 4.1s0 3-.1 4.1c-.1 2.7-1.4 4-4.1 4.1-1.1 0-1.4.1-4.1.1s-3 0-4.1-.1c-2.7-.1-4-1.4-4.1-4.1C3.7 15 3.7 14.7 3.7 12s0-3 .1-4.1C3.9 5.2 5.2 3.9 7.9 3.8 9 3.7 9.3 3.7 12 3.7zm0 3.2a5.1 5.1 0 1 0 0 10.2 5.1 5.1 0 0 0 0-10.2zm0 8.4a3.3 3.3 0 1 1 0-6.6 3.3 3.3 0 0 1 0 6.6zm5.3-9.6a1.2 1.2 0 1 0 0 2.4 1.2 1.2 0 0 0 0-2.4z'/></svg>",
        "x" | "twitter" => "<svg viewBox='0 0 24 24'><path d='M18 2h3l-7 8 8 12h-6l-5-7-5 7H3l7-9L2 2h6l4 6zm-1 18h2L7 4H5z'/></svg>",
        "discord" => "<svg viewBox='0 0 24 24'><path d='M20 4.5A17 17 0 0 0 15.8 3l-.2.4a13 13 0 0 1 3.7 1.9 16 16 0 0 0-14.6 0A13 13 0 0 1 8.4 3.4L8.2 3A17 17 0 0 0 4 4.5 18 18 0 0 0 1 17a17 17 0 0 0 5.2 2.6l.6-1a11 11 0 0 1-1.8-.9l.4-.3a12 12 0 0 0 10.4 0l.4.3a11 11 0 0 1-1.8.9l.6 1A17 17 0 0 0 23 17 18 18 0 0 0 20 4.5zM8.5 14.3c-1 0-1.9-1-1.9-2.1s.8-2.1 1.9-2.1 1.9 1 1.9 2.1-.8 2.1-1.9 2.1zm7 0c-1 0-1.9-1-1.9-2.1s.8-2.1 1.9-2.1 1.9 1 1.9 2.1-.8 2.1-1.9 2.1z'/></svg>",
        "spotify" => "<svg viewBox='0 0 24 24'><path d='M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20zm4.6 14.4a.6.6 0 0 1-.9.2c-2.4-1.5-5.4-1.8-9-1a.6.6 0 1 1-.3-1.2c3.9-.9 7.3-.5 10 1.1.3.2.4.6.2.9zm1.2-2.7a.8.8 0 0 1-1 .3c-2.7-1.7-6.9-2.2-10.1-1.2a.8.8 0 1 1-.5-1.5c3.7-1.1 8.3-.6 11.4 1.4.3.2.5.7.2 1zm.1-2.8C14.6 8.9 9.4 8.7 6.3 9.6a.9.9 0 1 1-.6-1.8c3.6-1 9.3-.8 13 1.4a.9.9 0 1 1-1 1.6z'/></svg>",
        _ => "<svg viewBox='0 0 24 24'><path d='M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20zm6.9 6h-2.9a15 15 0 0 0-1.3-3.2A8 8 0 0 1 18.9 8zM12 4c.8 1.1 1.4 2.5 1.8 4h-3.6c.4-1.5 1-2.9 1.8-4zM4.3 14a8 8 0 0 1 0-4h3.3a17 17 0 0 0 0 4zm.8 2h2.9c.3 1.2.8 2.3 1.3 3.2A8 8 0 0 1 5.1 16zm2.9-8H5.1a8 8 0 0 1 4.2-3.2A15 15 0 0 0 8 8zM12 20c-.8-1.1-1.4-2.5-1.8-4h3.6c-.4 1.5-1 2.9-1.8 4zm2.2-6H9.8a15 15 0 0 1 0-4h4.4a15 15 0 0 1 0 4zm.5 5.2c.5-.9 1-2 1.3-3.2h2.9a8 8 0 0 1-4.2 3.2zM16.4 14a17 17 0 0 0 0-4h3.3a8 8 0 0 1 0 4z'/></svg>",
    }
}

fn section(bio: &Bio, badges: &[CustomBadge], s: Section) -> String {
    match s {
        Section::About if !bio.about.trim().is_empty() => {
            format!("<section class='about reveal'><p>{}</p></section>", esc(bio.about.trim()))
        }
        Section::Socials if !bio.socials.is_empty() => {
            let items: String = bio.socials.iter().filter(|s| !s.url.trim().is_empty()).map(|s| {
                let href = link(&s.url).map_or(String::new(), |u| format!(" href='{u}' target='_blank' rel='noopener'"));
                let label = if s.label.trim().is_empty() { s.kind.clone() } else { s.label.clone() };
                format!("<a class='social' title='{}'{href}>{}</a>", esc(&label), social_icon(&s.kind))
            }).collect();
            if items.is_empty() { String::new() } else { format!("<section class='socials reveal'>{items}</section>") }
        }
        Section::Links if !bio.links.is_empty() => {
            let items: String = bio.links.iter().filter(|l| !l.title.trim().is_empty() || !l.url.trim().is_empty()).map(|l| {
                let href = link(&l.url).map_or(String::new(), |u| format!(" href='{u}' target='_blank' rel='noopener'"));
                let icon = if l.icon.trim().starts_with("http") {
                    pic(&l.icon).map_or(String::new(), |u| format!("<img src='{u}' alt=''>"))
                } else if !l.icon.trim().is_empty() {
                    format!("<span class='emoji'>{}</span>", esc(l.icon.trim()))
                } else {
                    String::new()
                };
                let about = if l.about.trim().is_empty() { String::new() } else { format!("<small>{}</small>", esc(l.about.trim())) };
                format!("<a class='link-card'{href}>{icon}<span><b>{}</b>{about}</span></a>", esc(l.title.trim()))
            }).collect();
            format!("<section class='links reveal'>{items}</section>")
        }
        Section::Games if !bio.games.is_empty() => {
            let items: String = bio.games.iter().filter(|g| !g.name.trim().is_empty()).map(|g| {
                let href = link(&g.url).map_or(String::new(), |u| format!(" href='{u}' target='_blank' rel='noopener'"));
                let img = pic(&g.image).map_or_else(|| "<div class='ph'></div>".into(), |u| format!("<div class='thumb' style=\"background-image:url('{u}')\"></div>"));
                let user = if g.username.trim().is_empty() { String::new() } else { format!("<small>{}</small>", esc(g.username.trim())) };
                let about = if g.about.trim().is_empty() { String::new() } else { format!("<p>{}</p>", esc(g.about.trim())) };
                format!("<a class='card game'{href}>{img}<div><b>{}</b>{user}{about}</div></a>", esc(g.name.trim()))
            }).collect();
            format!("<h3 class='reveal'>Games</h3><section class='grid reveal'>{items}</section>")
        }
        Section::Portfolio if !bio.works.is_empty() => {
            let items: String = bio.works.iter().filter(|w| !w.title.trim().is_empty()).map(|w| {
                let href = link(&w.url).map_or(String::new(), |u| format!(" href='{u}' target='_blank' rel='noopener'"));
                let img = pic(&w.image).map_or_else(|| "<div class='ph'></div>".into(), |u| format!("<div class='thumb' style=\"background-image:url('{u}')\"></div>"));
                let about = if w.about.trim().is_empty() { String::new() } else { format!("<p>{}</p>", esc(w.about.trim())) };
                format!("<a class='card work'{href}>{img}<div><b>{}</b>{about}</div></a>", esc(w.title.trim()))
            }).collect();
            format!("<h3 class='reveal'>Portfolio</h3><section class='grid reveal'>{items}</section>")
        }
        Section::Badges => {
            let on: Vec<&CustomBadge> = badges.iter().filter(|b| b.on && (!b.name.trim().is_empty() || !b.icon.trim().is_empty())).collect();
            if on.is_empty() {
                return String::new();
            }
            let chips: String = on.iter().map(|b| {
                let bg = hex(b.color);
                let icon = if b.icon.trim().starts_with("http") {
                    pic(&b.icon).map_or(String::new(), |u| format!("<img src='{u}' alt=''>"))
                } else {
                    format!("<span>{}</span>", esc(b.icon.trim()))
                };
                let inner = format!("{icon}{}", esc(b.name.trim()));
                let tip = if b.tip.trim().is_empty() { String::new() } else { format!(" title='{}'", esc(b.tip.trim())) };
                match link(&b.link) {
                    Some(u) => format!("<a class='chip' style='background:{bg}'{tip} href='{u}' target='_blank' rel='noopener'>{inner}</a>"),
                    None => format!("<span class='chip' style='background:{bg}'{tip}>{inner}</span>"),
                }
            }).collect();
            format!("<section class='badges reveal'>{chips}</section>")
        }
        _ => String::new(),
    }
}

/// The whole page as one self-contained HTML string.
pub fn html(bio: &Bio, badges: &[CustomBadge]) -> String {
    let name = if bio.display.trim().is_empty() {
        if bio.username.trim().is_empty() { "Your name".to_owned() } else { bio.username.trim().to_owned() }
    } else {
        bio.display.trim().to_owned()
    };
    let user = (!bio.username.trim().is_empty()).then(|| format!("<p class='user'>@{}</p>", esc(bio.username.trim()))).unwrap_or_default();
    let status = (!bio.status.trim().is_empty()).then(|| format!("<div class='status'><i></i>{}</div>", esc(bio.status.trim()))).unwrap_or_default();
    let avatar = pic(&bio.avatar).map_or_else(
        || format!("<div class='avatar ph'>{}</div>", esc(name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default().as_str())),
        |u| format!("<div class='avatar' style=\"background-image:url('{u}')\"></div>"),
    );
    let banner = pic(&bio.banner).map_or_else(|| "<div class='banner'></div>".into(), |u| format!("<div class='banner' style=\"background-image:url('{u}')\"></div>"));
    let bg = pic(&bio.background).map(|u| format!("background-image:url('{u}');background-size:cover;background-position:center;")).unwrap_or_default();
    let body: String = bio.sections.iter().map(|s| section(bio, badges, *s)).collect();
    let (a1, a2) = (hex(bio.accent), hex(bio.accent2));
    format!(
        "<!DOCTYPE html>\n<html lang='en'><head><meta charset='utf-8'>\
<meta name='viewport' content='width=device-width,initial-scale=1'>\
<title>{title}</title>\
<style>{css}</style></head>\
<body style=\"--a:{a1};--b:{a2};{bg}\">\
<div class='glow'></div>\
<main class='card'>{banner}\
<div class='head'>{avatar}{status}<h1>{name}</h1>{user}</div>\
{body}\
<footer>made with <b>LiquidGlass</b></footer>\
</main>\
<script>{js}</script></body></html>",
        title = esc(&name),
        css = CSS,
        js = JS,
        a1 = a1,
        a2 = a2,
        bg = bg,
        banner = banner,
        avatar = avatar,
        status = status,
        name = esc(&name),
        user = user,
        body = body,
    )
}

const CSS: &str = "\
*{box-sizing:border-box;margin:0;padding:0}\
:root{--ease:cubic-bezier(.2,.9,.25,1)}\
html{scroll-behavior:smooth}\
body{font-family:'Inter','Segoe UI',system-ui,-apple-system,sans-serif;background:#07060e;color:#ece9f6;min-height:100vh;display:flex;align-items:flex-start;justify-content:center;padding:48px 16px;position:relative;overflow-x:hidden}\
body::after{content:'';position:fixed;inset:0;background:radial-gradient(900px 500px at 50% -10%,color-mix(in srgb,var(--a) 40%,transparent),transparent 70%),linear-gradient(180deg,var(--b),#05040a 60%);z-index:-2}\
.glow{position:fixed;width:60vw;height:60vw;left:50%;top:-20%;transform:translateX(-50%);background:radial-gradient(closest-side,color-mix(in srgb,var(--a) 55%,transparent),transparent);filter:blur(60px);opacity:.55;z-index:-1;animation:float 9s var(--ease) infinite alternate}\
@keyframes float{to{transform:translateX(-50%) translateY(30px) scale(1.1)}}\
.card{width:min(100%,560px);background:rgba(18,15,30,.55);backdrop-filter:blur(26px) saturate(1.3);-webkit-backdrop-filter:blur(26px) saturate(1.3);border:1px solid rgba(255,255,255,.09);border-radius:30px;overflow:hidden;box-shadow:0 40px 90px rgba(0,0,0,.65),inset 0 1px 0 rgba(255,255,255,.08);animation:rise .9s var(--ease) both}\
@keyframes rise{from{opacity:0;transform:translateY(28px)}}\
.banner{height:150px;background:linear-gradient(120deg,var(--a),color-mix(in srgb,var(--a) 20%,#1a1230));background-size:cover;background-position:center;position:relative}\
.banner::after{content:'';position:absolute;inset:0;background:linear-gradient(180deg,transparent,rgba(18,15,30,.6))}\
.head{padding:0 26px 22px;text-align:center;position:relative;margin-top:-52px}\
.avatar{width:104px;height:104px;border-radius:50%;margin:0 auto;background:#1a1530 center/cover;border:4px solid rgba(18,15,30,.9);box-shadow:0 10px 30px rgba(0,0,0,.5),0 0 0 2px color-mix(in srgb,var(--a) 60%,transparent);position:relative;z-index:2;display:grid;place-items:center;font-size:40px;font-weight:700;color:#fff}\
.status{display:inline-flex;align-items:center;gap:7px;margin:14px auto 0;padding:5px 12px;border-radius:999px;background:rgba(255,255,255,.06);border:1px solid rgba(255,255,255,.08);font-size:13px;color:#cfc8e6}\
.status i{width:9px;height:9px;border-radius:50%;background:#43e07f;box-shadow:0 0 10px #43e07f}\
h1{margin-top:12px;font-size:27px;font-weight:800;letter-spacing:-.02em}\
.user{color:color-mix(in srgb,var(--a) 70%,#b9b2d6);font-size:15px;margin-top:3px;font-weight:600}\
.about{padding:4px 26px 0;text-align:center;color:#c7c1dc;line-height:1.6;font-size:15px}\
.badges{display:flex;flex-wrap:wrap;gap:8px;justify-content:center;padding:18px 26px 4px}\
.chip{display:inline-flex;align-items:center;gap:6px;padding:6px 12px;border-radius:999px;color:#fff;font-size:13px;font-weight:600;text-decoration:none;box-shadow:0 4px 14px rgba(0,0,0,.3);transition:transform .25s var(--ease)}\
.chip:hover{transform:translateY(-2px) scale(1.04)}.chip img,.chip span{width:16px;height:16px;object-fit:cover;border-radius:4px;display:inline-block;text-align:center;line-height:16px}\
.socials{display:flex;flex-wrap:wrap;gap:12px;justify-content:center;padding:20px 26px}\
.social{width:46px;height:46px;border-radius:14px;display:grid;place-items:center;background:rgba(255,255,255,.05);border:1px solid rgba(255,255,255,.09);color:#d9d4ec;transition:all .28s var(--ease)}\
.social:hover{transform:translateY(-4px);background:var(--a);color:#fff;border-color:transparent;box-shadow:0 12px 26px color-mix(in srgb,var(--a) 50%,transparent)}\
.social svg{width:22px;height:22px;fill:currentColor}\
.links{display:flex;flex-direction:column;gap:11px;padding:8px 26px 20px}\
.link-card{display:flex;align-items:center;gap:14px;padding:15px 18px;border-radius:16px;background:rgba(255,255,255,.045);border:1px solid rgba(255,255,255,.08);color:#ece9f6;text-decoration:none;transition:all .28s var(--ease)}\
.link-card:hover{transform:translateX(4px);background:rgba(255,255,255,.08);border-color:color-mix(in srgb,var(--a) 50%,transparent)}\
.link-card img,.link-card .emoji{width:34px;height:34px;border-radius:9px;object-fit:cover;display:grid;place-items:center;font-size:20px;background:rgba(255,255,255,.05);flex:none}\
.link-card b{font-size:15px}.link-card small{display:block;color:#a79fc4;font-size:12.5px;margin-top:2px}\
h3{padding:14px 26px 0;font-size:13px;text-transform:uppercase;letter-spacing:.14em;color:#8e86ad}\
.grid{display:grid;grid-template-columns:1fr 1fr;gap:12px;padding:12px 26px 22px}\
.card.game,.card.work{display:flex;flex-direction:column;border-radius:16px;overflow:hidden;background:rgba(255,255,255,.045);border:1px solid rgba(255,255,255,.08);color:#ece9f6;text-decoration:none;transition:all .3s var(--ease)}\
.card.game:hover,.card.work:hover{transform:translateY(-4px);border-color:color-mix(in srgb,var(--a) 55%,transparent);box-shadow:0 16px 34px rgba(0,0,0,.4)}\
.thumb,.ph{height:94px;background:#221a3a center/cover}.ph{background:linear-gradient(120deg,color-mix(in srgb,var(--a) 30%,#221a3a),#1a1430)}\
.grid div{padding:12px 13px}.grid b{font-size:14px}.grid small{color:color-mix(in srgb,var(--a) 70%,#a59ec0);font-size:12px;display:block;margin:2px 0}.grid p{color:#b2abc9;font-size:12.5px;line-height:1.5;margin-top:4px}\
footer{text-align:center;padding:18px;color:#6f6790;font-size:12.5px;border-top:1px solid rgba(255,255,255,.05)}footer b{color:color-mix(in srgb,var(--a) 80%,#fff)}\
.reveal{opacity:0;transform:translateY(16px);animation:up .7s var(--ease) forwards}\
@keyframes up{to{opacity:1;transform:none}}\
@media(max-width:480px){.grid{grid-template-columns:1fr}h1{font-size:23px}}\
";

const JS: &str = "\
document.querySelectorAll('.reveal').forEach((el,i)=>{el.style.animationDelay=(i*0.08+0.2)+'s'});\
const c=document.querySelector('.card');\
addEventListener('pointermove',e=>{const r=innerWidth,x=(e.clientX/r-.5)*6;c.style.transform='perspective(1000px) rotateY('+x+'deg)'});\
addEventListener('pointerleave',()=>{c.style.transform=''});\
";

// ---- editing and preview, inside RustCord -------------------------------------

use crate::app::RustCord;
use crate::i18n::tr;
use crate::style::{bold_font, icon, Theme};
use crate::ui::button::{icon_button, Button, Size};
use crate::ui::settings::note;
use eframe::egui::{self, pos2, vec2, Align2, Color32, ComboBox, CursorIcon, FontId, Frame, Margin, Rect, RichText, Rounding, Sense, Stroke, TextEdit, Ui};
use model::{Game, LinkCard, Rgb, Social, Work};
use super::control::{subheading, switch};
use super::picker::colour;
use super::rgb;

/// Socials with a known brand: id, name, colour.
const KINDS: [(&str, &str, Rgb); 8] = [
    ("discord", "Discord", [88, 101, 242]),
    ("youtube", "YouTube", [230, 33, 23]),
    ("x", "X", [26, 29, 33]),
    ("instagram", "Instagram", [214, 41, 118]),
    ("tiktok", "TikTok", [37, 37, 45]),
    ("twitch", "Twitch", [145, 70, 255]),
    ("github", "GitHub", [64, 70, 78]),
    ("spotify", "Spotify", [30, 185, 84]),
];

fn kind_colour(kind: &str) -> Color32 {
    let k = kind.trim().to_ascii_lowercase();
    KINDS.iter().find(|x| x.0 == k).map_or(Color32::from_rgb(120, 120, 135), |x| rgb(x.2))
}
fn kind_name(kind: &str) -> String {
    let k = kind.trim();
    KINDS.iter().find(|x| x.0 == k.to_ascii_lowercase()).map(|x| x.1.to_owned()).unwrap_or_else(|| if k.is_empty() { tr("Link").to_owned() } else { k.to_owned() })
}

/// Preset themes: name, main colour, the wash behind.
const THEMES: [(&str, Rgb, Rgb); 7] = [
    ("Glass", [139, 92, 246], [17, 12, 32]),
    ("Dark", [124, 131, 158], [18, 20, 30]),
    ("Black", [150, 150, 160], [6, 6, 9]),
    ("Purple", [168, 85, 247], [26, 12, 46]),
    ("Red", [239, 68, 68], [34, 10, 14]),
    ("Blue", [59, 130, 246], [10, 18, 40]),
    ("Minimal", [210, 210, 220], [22, 22, 26]),
];

enum Act {
    Up,
    Down,
    Del,
}

/// Up / down / delete for item `i` of `len`.
fn tools(ui: &mut Ui, t: &Theme, i: usize, len: usize) -> Option<Act> {
    let mut act = None;
    if i > 0 && icon_button(ui, t, icon::CHEVRON, Size::Sm, "Move up").clicked() {
        act = Some(Act::Up);
    }
    if i + 1 < len && icon_button(ui, t, icon::CHEVRON_DOWN, Size::Sm, "Move down").clicked() {
        act = Some(Act::Down);
    }
    if icon_button(ui, t, icon::DELETE, Size::Sm, "Delete").clicked() {
        act = Some(Act::Del);
    }
    act
}
fn run<T>(list: &mut Vec<T>, i: usize, act: Act) {
    match act {
        Act::Up => list.swap(i, i - 1),
        Act::Down => list.swap(i, i + 1),
        Act::Del => drop(list.remove(i)),
    }
}

fn field(ui: &mut Ui, label: &str, value: &mut String, hint: &str, cap: usize) {
    ui.add_space(5.0);
    ui.label(RichText::new(tr(label)).size(12.5).color(ui.visuals().weak_text_color()));
    ui.add(TextEdit::singleline(value).hint_text(tr(hint)).char_limit(cap).desired_width(f32::INFINITY));
}
fn area(ui: &mut Ui, label: &str, value: &mut String, hint: &str) {
    ui.add_space(5.0);
    ui.label(RichText::new(tr(label)).size(12.5).color(ui.visuals().weak_text_color()));
    ui.add(TextEdit::multiline(value).hint_text(tr(hint)).char_limit(600).desired_rows(2).desired_width(f32::INFINITY));
}

fn card<R>(ui: &mut Ui, t: &Theme, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::none().fill(t.bg_hover).rounding(10.0).inner_margin(Margin::same(10.0)).show(ui, add).inner
}

// shortcut: preset thumbnails are served by picsum.photos (a public host); if it
// is down the swatch is blank but the field and the site buttons still work.
// Upgrade: bundle a few thumbnails with the app.
const BACKDROPS: [&str; 5] =
    ["https://picsum.photos/seed/glassbg1/600/760?blur=3", "https://picsum.photos/seed/glassbg2/600/760?blur=3", "https://picsum.photos/seed/glassbg3/600/760?blur=3", "https://picsum.photos/seed/glassbg4/600/760?blur=3", "https://picsum.photos/seed/glassbg5/600/760?blur=3"];
const BANNERS: [&str; 5] =
    ["https://picsum.photos/seed/glassban1/800/280", "https://picsum.photos/seed/glassban2/800/280", "https://picsum.photos/seed/glassban3/800/280", "https://picsum.photos/seed/glassban4/800/280", "https://picsum.photos/seed/glassban5/800/280"];
// (label, url) pairs for the "find one online" buttons — nice sites with search,
// photos and animated GIFs (a GIF link animates right in the card).
const IMG_SITES: [(&str, &str); 2] = [("Photos", "https://www.pexels.com/search/aesthetic/"), ("GIFs", "https://tenor.com/search/live-wallpaper-gifs")];
const BAN_SITES: [(&str, &str); 2] = [("Photos", "https://www.pexels.com/search/banner/"), ("GIFs", "https://tenor.com/search/banner-gifs")];
const AVA_SITES: [(&str, &str); 2] = [("PFPs", "https://pfps.gg/pfps"), ("GIFs", "https://tenor.com/search/anime-pfp-gifs")];
const MUSIC_SITES: [(&str, &str); 1] = [("Find online", "https://music.youtube.com")];

/// A text field for a picture or song link, with pickable preset thumbnails (if
/// any) and buttons that open websites to find one (photos and GIFs).
#[allow(clippy::too_many_arguments)]
fn image_field(ui: &mut Ui, t: &Theme, label: &str, value: &mut String, hint: &str, cap: usize, presets: &[&str], sites: &[(&str, &str)]) {
    field(ui, label, value, hint, cap);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(5.0, 5.0);
        for url in presets {
            let (r, resp) = ui.allocate_exact_size(vec2(46.0, 30.0), Sense::click());
            egui::Image::new((*url).to_owned()).rounding(6.0).paint_at(ui, r);
            if value.trim() == *url {
                ui.painter().rect_stroke(r, 6.0, Stroke::new(2.0, Color32::WHITE));
            }
            if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                *value = (*url).to_owned();
            }
        }
        for (label, url) in sites {
            if Button::secondary(label).size(Size::Sm).show(ui, t).clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(*url));
            }
        }
        if !value.trim().is_empty() && Button::secondary("Clear").size(Size::Sm).show(ui, t).clicked() {
            value.clear();
        }
    });
}

fn sections_editor(ui: &mut Ui, t: &Theme, bio: &mut Bio) {
    note(ui, t, "Drag with the arrows to order them; hide one with its cross. Add a hidden one below.");
    let len = bio.sections.len();
    let mut act = None;
    for (i, s) in bio.sections.iter().enumerate() {
        let name = Section::ALL.iter().find(|x| x.0 == *s).map_or("", |x| x.1);
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr(name)).size(13.5));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some(a) = tools(ui, t, i, len) {
                    act = Some((i, a));
                }
            });
        });
    }
    if let Some((i, a)) = act {
        run(&mut bio.sections, i, a);
    }
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        for (s, name) in Section::ALL {
            if !bio.sections.contains(&s) && Button::secondary(name).size(Size::Sm).show(ui, t).clicked() {
                bio.sections.push(s);
            }
        }
    });
}

fn socials_editor(ui: &mut Ui, t: &Theme, bio: &mut Bio) {
    let len = bio.socials.len();
    let mut act = None;
    for (i, s) in bio.socials.iter_mut().enumerate() {
        card(ui, t, |ui| {
            ui.horizontal(|ui| {
                ComboBox::from_id_salt(("bio_social", i)).selected_text(kind_name(&s.kind)).show_ui(ui, |ui| {
                    for (id, name, _) in KINDS {
                        ui.selectable_value(&mut s.kind, id.to_owned(), name);
                    }
                    ui.selectable_value(&mut s.kind, "custom".into(), tr("Custom"));
                });
                ui.add(TextEdit::singleline(&mut s.label).hint_text(tr("Name")).char_limit(40).desired_width(120.0));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(a) = tools(ui, t, i, len) {
                        act = Some((i, a));
                    }
                });
            });
            ui.add(TextEdit::singleline(&mut s.url).hint_text(tr("https://…")).char_limit(400).desired_width(f32::INFINITY));
        });
        ui.add_space(6.0);
    }
    if let Some((i, a)) = act {
        run(&mut bio.socials, i, a);
    }
    if bio.socials.len() < Bio::MOST {
        note(ui, t, "Add a social: pick an app, then type your link.");
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(5.0, 5.0);
            for (id, name, _) in KINDS {
                if Button::secondary(name).size(Size::Sm).show(ui, t).clicked() {
                    bio.socials.push(Social { kind: id.into(), ..Default::default() });
                }
            }
            if Button::secondary("Custom").size(Size::Sm).show(ui, t).clicked() {
                bio.socials.push(Social { kind: "custom".into(), ..Default::default() });
            }
        });
    }
}

fn links_editor(ui: &mut Ui, t: &Theme, bio: &mut Bio) {
    let len = bio.links.len();
    let mut act = None;
    for (i, l) in bio.links.iter_mut().enumerate() {
        card(ui, t, |ui| {
            ui.horizontal(|ui| {
                ui.add(TextEdit::singleline(&mut l.title).hint_text(tr("Title")).char_limit(60).desired_width(160.0));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(a) = tools(ui, t, i, len) {
                        act = Some((i, a));
                    }
                });
            });
            ui.add(TextEdit::singleline(&mut l.about).hint_text(tr("A short line (optional)")).char_limit(120).desired_width(f32::INFINITY));
            ui.add(TextEdit::singleline(&mut l.url).hint_text(tr("https://…")).char_limit(400).desired_width(f32::INFINITY));
            ui.add(TextEdit::singleline(&mut l.icon).hint_text(tr("An emoji or a picture link (optional)")).char_limit(400).desired_width(f32::INFINITY));
        });
        ui.add_space(6.0);
    }
    if let Some((i, a)) = act {
        run(&mut bio.links, i, a);
    }
    if bio.links.len() < Bio::MOST && Button::primary("Add a link").size(Size::Sm).show(ui, t).clicked() {
        bio.links.push(LinkCard::default());
    }
}

fn games_editor(ui: &mut Ui, t: &Theme, bio: &mut Bio) {
    let len = bio.games.len();
    let mut act = None;
    for (i, g) in bio.games.iter_mut().enumerate() {
        card(ui, t, |ui| {
            ui.horizontal(|ui| {
                ui.add(TextEdit::singleline(&mut g.name).hint_text(tr("Game")).char_limit(60).desired_width(140.0));
                ui.add(TextEdit::singleline(&mut g.username).hint_text(tr("Your name in it")).char_limit(60).desired_width(140.0));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(a) = tools(ui, t, i, len) {
                        act = Some((i, a));
                    }
                });
            });
            ui.add(TextEdit::singleline(&mut g.about).hint_text(tr("A short line (optional)")).char_limit(120).desired_width(f32::INFINITY));
            ui.add(TextEdit::singleline(&mut g.url).hint_text(tr("Link (optional)")).char_limit(400).desired_width(f32::INFINITY));
            ui.add(TextEdit::singleline(&mut g.image).hint_text(tr("Picture link (optional)")).char_limit(400).desired_width(f32::INFINITY));
        });
        ui.add_space(6.0);
    }
    if let Some((i, a)) = act {
        run(&mut bio.games, i, a);
    }
    if bio.games.len() < Bio::MOST {
        note(ui, t, "Pick a game, or add your own to type its name.");
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(5.0, 5.0);
            for name in GAMES {
                if !bio.games.iter().any(|g| g.name == name) && Button::secondary(name).size(Size::Sm).show(ui, t).clicked() {
                    bio.games.push(Game { name: name.to_owned(), ..Default::default() });
                }
            }
            if Button::primary("Add your own").size(Size::Sm).show(ui, t).clicked() {
                bio.games.push(Game::default());
            }
        });
    }
}

/// Popular games offered as quick picks; any other name can be typed in.
const GAMES: [&str; 12] =
    ["Roblox", "Minecraft", "Valorant", "Fortnite", "League of Legends", "CS2", "Genshin Impact", "Overwatch 2", "Apex Legends", "Call of Duty", "GTA V", "osu!"];

fn works_editor(ui: &mut Ui, t: &Theme, bio: &mut Bio) {
    let len = bio.works.len();
    let mut act = None;
    for (i, w) in bio.works.iter_mut().enumerate() {
        card(ui, t, |ui| {
            ui.horizontal(|ui| {
                ui.add(TextEdit::singleline(&mut w.title).hint_text(tr("Project")).char_limit(60).desired_width(170.0));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(a) = tools(ui, t, i, len) {
                        act = Some((i, a));
                    }
                });
            });
            ui.add(TextEdit::singleline(&mut w.about).hint_text(tr("A short line (optional)")).char_limit(120).desired_width(f32::INFINITY));
            ui.add(TextEdit::singleline(&mut w.url).hint_text(tr("Link (optional)")).char_limit(400).desired_width(f32::INFINITY));
            ui.add(TextEdit::singleline(&mut w.image).hint_text(tr("Picture link (optional)")).char_limit(400).desired_width(f32::INFINITY));
        });
        ui.add_space(6.0);
    }
    if let Some((i, a)) = act {
        run(&mut bio.works, i, a);
    }
    if bio.works.len() < Bio::MOST && Button::primary("Add a project").size(Size::Sm).show(ui, t).clicked() {
        bio.works.push(Work::default());
    }
}

fn edit(ui: &mut Ui, t: &Theme, bio: &mut Bio) {
    switch(ui, t, "Show my profile builder", "A personal profile page, kept on this device only.", &mut bio.on);
    subheading(ui, t, "Who you are");
    field(ui, "Display name", &mut bio.display, "Your name", 60);
    field(ui, "Username", &mut bio.username, "name (shown as @name)", 40);
    field(ui, "Status", &mut bio.status, "e.g. making things", 60);
    area(ui, "About", &mut bio.about, "A line or two about you");
    image_field(ui, t, "Avatar picture link", &mut bio.avatar, "https://… a direct .png / .jpg / .gif (empty = your Discord avatar)", 400, &[], &AVA_SITES);
    image_field(ui, t, "Banner picture link", &mut bio.banner, "https://… a picture or a GIF", 400, &BANNERS, &BAN_SITES);
    image_field(ui, t, "Background picture link", &mut bio.background, "https://… a picture or a GIF (empty = a colour)", 400, &BACKDROPS, &IMG_SITES);
    subheading(ui, t, "Music");
    field(ui, "Song", &mut bio.song, "Song title", 80);
    field(ui, "Artist", &mut bio.artist, "Artist", 80);
    image_field(ui, t, "Cover picture link", &mut bio.cover, "https://…", 400, &[], &IMG_SITES);
    image_field(ui, t, "Song link", &mut bio.music, "https://… (opens to play)", 400, &[], &MUSIC_SITES);
    subheading(ui, t, "Theme");
    ui.horizontal_wrapped(|ui| {
        for (name, a, b) in THEMES {
            if Button::secondary(name).size(Size::Sm).show(ui, t).clicked() {
                bio.accent = a;
                bio.accent2 = b;
            }
        }
    });
    ui.add_space(4.0);
    colour(ui, t, "Main colour", &mut bio.accent);
    colour(ui, t, "Colour behind", &mut bio.accent2);
    subheading(ui, t, "Sections");
    sections_editor(ui, t, bio);
    subheading(ui, t, "Socials");
    socials_editor(ui, t, bio);
    subheading(ui, t, "Link cards");
    links_editor(ui, t, bio);
    subheading(ui, t, "Games");
    games_editor(ui, t, bio);
    subheading(ui, t, "Portfolio");
    works_editor(ui, t, bio);
    subheading(ui, t, "Start over");
    if Button::secondary("Reset the whole profile").size(Size::Sm).show(ui, t).clicked() {
        *bio = Bio { on: true, ..Bio::default() };
    }
}

/// The display name with a soft accent glow, like the website's.
fn glow_name(ui: &mut Ui, name: &str, accent: Color32) {
    let font = bold_font(22.0);
    let size = ui.painter().layout_no_wrap(name.to_owned(), font.clone(), Color32::WHITE).size();
    let (rect, _) = ui.allocate_exact_size(size + vec2(8.0, 6.0), Sense::hover());
    let c = rect.center();
    let glow = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 85);
    for d in [vec2(1.6, 0.0), vec2(-1.6, 0.0), vec2(0.0, 1.6), vec2(0.0, -1.6)] {
        ui.painter().text(c + d, Align2::CENTER_CENTER, name, font.clone(), glow);
    }
    ui.painter().text(c, Align2::CENTER_CENTER, name, font.clone(), Color32::WHITE);
}

/// A chip: a colour with an emoji or a picture.
fn chip(ui: &Ui, rect: Rect, colour: Color32, icon: &str) {
    ui.painter().rect_filled(rect, 6.0, colour);
    let icon = icon.trim();
    if icon.starts_with("http") {
        crate::ui::paint_contained(ui, rect.shrink(3.0), egui::Image::new(icon.to_owned()));
    } else if !icon.is_empty() {
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, icon, FontId::proportional(15.0), Color32::WHITE);
    }
}

/// The profile as it will look, drawn here in RustCord: a full-bleed background
/// with a frosted glass card over it, like the website.
fn preview(ui: &mut Ui, t: &Theme, bio: &Bio, me: Option<&discord::model::User>, badges: &[model::CustomBadge]) {
    let accent = rgb(bio.accent);
    let name = if !bio.display.trim().is_empty() {
        bio.display.trim().to_owned()
    } else if !bio.username.trim().is_empty() {
        bio.username.trim().to_owned()
    } else {
        me.map(|u| crate::streamer::name(u).into_owned()).unwrap_or_else(|| tr("Your name").to_owned())
    };
    // The page background, filling the pane behind the card.
    let full = ui.available_rect_before_wrap();
    if bio.background.trim().starts_with("http") {
        egui::Image::new(bio.background.trim().to_owned()).paint_at(ui, full);
        ui.painter().rect_filled(full, 0.0, Color32::from_black_alpha(130));
    } else {
        ui.painter().rect_filled(full, 0.0, rgb(bio.accent2));
        let glow = Rect::from_min_size(full.min, vec2(full.width(), full.height() * 0.55));
        ui.painter().rect_filled(glow, 0.0, accent.gamma_multiply(0.16));
    }
    ui.add_space(16.0);
    ui.vertical_centered(|ui| {
        let w = ui.available_width().min(380.0);
        Frame::none().fill(Color32::from_rgba_unmultiplied(16, 13, 26, 234)).rounding(22.0).stroke(Stroke::new(1.0, Color32::from_white_alpha(30))).show(ui, |ui| {
            ui.set_width(w);
            ui.spacing_mut().item_spacing.y = 0.0;
            // Banner.
            let (banner, _) = ui.allocate_exact_size(vec2(w, 110.0), Sense::hover());
            let tl = Rounding { nw: 22.0, ne: 22.0, sw: 0.0, se: 0.0 };
            if bio.banner.trim().starts_with("http") {
                egui::Image::new(bio.banner.trim().to_owned()).rounding(tl).paint_at(ui, banner);
            } else {
                ui.painter().rect_filled(banner, tl, accent.gamma_multiply(0.9));
                ui.painter().rect_filled(banner, tl, Color32::from_black_alpha(40));
            }
            // Avatar over the banner's foot.
            let av = Rect::from_center_size(pos2(banner.center().x, banner.bottom()), vec2(86.0, 86.0));
            ui.painter().circle_filled(av.center(), 45.0, Color32::from_rgb(16, 13, 26));
            let url = (bio.avatar.trim().starts_with("http")).then(|| bio.avatar.trim().to_owned()).or_else(|| me.map(|u| u.avatar_or_default(128)));
            crate::ui::paint_avatar_round(ui, av, 41.0, url, &name);
            ui.painter().circle_stroke(av.center(), 43.0, Stroke::new(2.0, accent));
            ui.add_space(48.0);
            ui.vertical_centered(|ui| {
                glow_name(ui, &name, accent);
                if !bio.username.trim().is_empty() {
                    ui.label(RichText::new(format!("@{}", bio.username.trim())).size(14.0).color(accent.lerp_to_gamma(Color32::WHITE, 0.3)));
                }
                if !bio.status.trim().is_empty() {
                    ui.add_space(6.0);
                    Frame::none().fill(Color32::from_white_alpha(14)).rounding(999.0).inner_margin(Margin::symmetric(11.0, 4.0)).show(ui, |ui| {
                        ui.label(RichText::new(format!("\u{25cf} {}", bio.status.trim())).size(12.5).color(Color32::from_rgb(207, 200, 230)));
                    });
                }
                ui.add_space(10.0);
                for s in &bio.sections {
                    preview_section(ui, t, bio, me, badges, accent, *s);
                }
                if !bio.song.trim().is_empty() || bio.music.trim().starts_with("http") {
                    preview_music(ui, bio, accent);
                }
                ui.add_space(14.0);
            });
        });
    });
    ui.add_space(16.0);
}

/// A small music player at the foot of the card, like the website's.
fn preview_music(ui: &mut Ui, bio: &Bio, accent: Color32) {
    let r = Frame::none().fill(Color32::from_white_alpha(14)).rounding(14.0).inner_margin(Margin::same(10.0)).show(ui, |ui| {
        ui.set_width(ui.available_width() - 32.0);
        ui.horizontal(|ui| {
            let (thumb, _) = ui.allocate_exact_size(vec2(46.0, 46.0), Sense::hover());
            if bio.cover.trim().starts_with("http") {
                egui::Image::new(bio.cover.trim().to_owned()).rounding(9.0).paint_at(ui, thumb);
            } else {
                ui.painter().rect_filled(thumb, 9.0, accent.gamma_multiply(0.8));
            }
            ui.painter().circle_filled(thumb.center(), 13.0, Color32::from_black_alpha(140));
            ui.painter().text(thumb.center(), Align2::CENTER_CENTER, "\u{25b6}", FontId::proportional(14.0), Color32::WHITE);
            ui.add_space(4.0);
            ui.vertical(|ui| {
                let song = if bio.song.trim().is_empty() { tr("Music").to_owned() } else { bio.song.trim().to_owned() };
                ui.label(RichText::new(song).size(14.0).color(Color32::WHITE).strong());
                if !bio.artist.trim().is_empty() {
                    ui.label(RichText::new(bio.artist.trim()).size(12.0).color(Color32::from_rgb(167, 159, 196)));
                }
                ui.add_space(4.0);
                let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width().min(190.0), 4.0), Sense::hover());
                ui.painter().rect_filled(bar, 2.0, Color32::from_white_alpha(32));
                ui.painter().rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * 0.35, 4.0)), 2.0, accent);
            });
        });
    });
    if r.response.interact(Sense::click()).on_hover_cursor(CursorIcon::PointingHand).clicked() && bio.music.trim().starts_with("http") {
        ui.ctx().open_url(egui::OpenUrl::new_tab(bio.music.trim()));
    }
    ui.add_space(8.0);
}

fn preview_section(ui: &mut Ui, _t: &Theme, bio: &Bio, _me: Option<&discord::model::User>, badges: &[model::CustomBadge], accent: Color32, s: Section) {
    let pad = |ui: &mut Ui| ui.set_width(ui.available_width() - 32.0);
    match s {
        Section::About if !bio.about.trim().is_empty() => {
            ui.horizontal_wrapped(|ui| {
                pad(ui);
                ui.label(RichText::new(bio.about.trim()).size(14.5).color(Color32::from_rgb(199, 193, 220)));
            });
            ui.add_space(10.0);
        }
        Section::Badges => {
            let on: Vec<&model::CustomBadge> = badges.iter().filter(|b| b.on && (!b.name.trim().is_empty() || !b.icon.trim().is_empty())).collect();
            if !on.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    pad(ui);
                    ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                    for b in on {
                        Frame::none().fill(rgb(b.color)).rounding(999.0).inner_margin(Margin::symmetric(10.0, 5.0)).show(ui, |ui| {
                            let (c, _) = ui.allocate_exact_size(vec2(15.0, 15.0), Sense::hover());
                            chip(ui, c, rgb(b.color), &b.icon);
                            ui.add(egui::Label::new(RichText::new(b.name.trim()).size(12.5).color(Color32::WHITE)).wrap_mode(egui::TextWrapMode::Extend));
                        });
                    }
                });
                ui.add_space(10.0);
            }
        }
        Section::Socials if bio.socials.iter().any(|s| !s.url.trim().is_empty()) => {
            ui.horizontal_wrapped(|ui| {
                pad(ui);
                ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                for s in bio.socials.iter().filter(|s| !s.url.trim().is_empty()) {
                    let label = if s.label.trim().is_empty() { kind_name(&s.kind) } else { s.label.trim().to_owned() };
                    let r = Frame::none().fill(kind_colour(&s.kind)).rounding(12.0).inner_margin(Margin::symmetric(13.0, 8.0)).show(ui, |ui| {
                        ui.add(egui::Label::new(RichText::new(label).size(13.0).color(Color32::WHITE)).wrap_mode(egui::TextWrapMode::Extend));
                    });
                    if r.response.interact(Sense::click()).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(s.url.trim()));
                    }
                }
            });
            ui.add_space(10.0);
        }
        Section::Links if !bio.links.is_empty() => {
            for l in bio.links.iter().filter(|l| !l.title.trim().is_empty() || !l.url.trim().is_empty()) {
                let r = Frame::none().fill(Color32::from_white_alpha(12)).rounding(14.0).inner_margin(Margin::same(12.0)).show(ui, |ui| {
                    pad(ui);
                    ui.horizontal(|ui| {
                        if !l.icon.trim().is_empty() {
                            let (c, _) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::hover());
                            chip(ui, c, Color32::from_white_alpha(18), &l.icon);
                        }
                        ui.vertical(|ui| {
                            ui.label(RichText::new(l.title.trim()).size(14.5).color(Color32::WHITE).strong());
                            if !l.about.trim().is_empty() {
                                ui.label(RichText::new(l.about.trim()).size(12.0).color(Color32::from_rgb(167, 159, 196)));
                            }
                        });
                    });
                });
                if r.response.interact(Sense::click()).on_hover_cursor(CursorIcon::PointingHand).clicked() && l.url.trim().starts_with("http") {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(l.url.trim()));
                }
                ui.add_space(8.0);
            }
        }
        Section::Games if bio.games.iter().any(|g| !g.name.trim().is_empty()) => {
            preview_heading(ui, accent, "Games");
            for g in bio.games.iter().filter(|g| !g.name.trim().is_empty()) {
                preview_item(ui, &g.image, &g.name, &g.username, &g.about, &g.url);
            }
        }
        Section::Portfolio if bio.works.iter().any(|w| !w.title.trim().is_empty()) => {
            preview_heading(ui, accent, "Portfolio");
            for w in bio.works.iter().filter(|w| !w.title.trim().is_empty()) {
                preview_item(ui, &w.image, &w.title, "", &w.about, &w.url);
            }
        }
        _ => {}
    }
}

fn preview_heading(ui: &mut Ui, accent: Color32, text: &str) {
    ui.horizontal(|ui| {
        ui.set_width(ui.available_width() - 32.0);
        ui.label(RichText::new(tr(text).to_uppercase()).size(11.5).color(accent.lerp_to_gamma(Color32::WHITE, 0.3)).strong());
    });
    ui.add_space(4.0);
}

fn preview_item(ui: &mut Ui, image: &str, title: &str, sub: &str, about: &str, url: &str) {
    let r = Frame::none().fill(Color32::from_white_alpha(12)).rounding(14.0).inner_margin(Margin::same(10.0)).show(ui, |ui| {
        ui.set_width(ui.available_width() - 32.0);
        ui.horizontal(|ui| {
            let (thumb, _) = ui.allocate_exact_size(vec2(54.0, 54.0), Sense::hover());
            if image.trim().starts_with("http") {
                egui::Image::new(image.trim().to_owned()).rounding(10.0).paint_at(ui, thumb);
            } else {
                ui.painter().rect_filled(thumb, 10.0, Color32::from_white_alpha(16));
            }
            ui.vertical(|ui| {
                ui.label(RichText::new(title.trim()).size(14.5).color(Color32::WHITE).strong());
                if !sub.trim().is_empty() {
                    ui.label(RichText::new(sub.trim()).size(12.0).color(Color32::from_rgb(167, 159, 196)));
                }
                if !about.trim().is_empty() {
                    ui.label(RichText::new(about.trim()).size(12.0).color(Color32::from_rgb(178, 171, 201)));
                }
            });
        });
    });
    if r.response.interact(Sense::click()).on_hover_cursor(CursorIcon::PointingHand).clicked() && url.trim().starts_with("http") {
        ui.ctx().open_url(egui::OpenUrl::new_tab(url.trim()));
    }
    ui.add_space(8.0);
}

impl RustCord {
    /// The Profile Builder page: edit on the left, see it on the right.
    pub(crate) fn glass_bio_ui(&mut self, ui: &mut Ui, t: &Theme) {
        let Self { glass, store, .. } = self;
        let me = store.me.clone();
        let badges = glass.look.profile.custom.clone();
        let before = glass.look.bio.clone();
        let bio = &mut glass.look.bio;
        note(ui, t, "Your own profile page, built and kept here on your device. No website, no link — only you see it, in this window.");
        ui.add_space(8.0);
        ui.columns(2, |cols| {
            egui::ScrollArea::vertical().id_salt("bio_edit").auto_shrink([false, false]).show(&mut cols[0], |ui| {
                ui.set_width(ui.available_width() - 10.0);
                edit(ui, t, bio);
            });
            egui::ScrollArea::vertical().id_salt("bio_preview").auto_shrink([false, false]).show(&mut cols[1], |ui| {
                preview(ui, t, bio, me.as_ref(), &badges);
            });
        });
        if glass.look.bio != before {
            glass.changed = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use model::{Game, LinkCard, Social, Work};

    fn sample() -> Bio {
        Bio {
            on: true,
            username: "neko".into(),
            display: "Neko".into(),
            about: "hi <there>".into(),
            status: "online".into(),
            socials: vec![Social { kind: "github".into(), label: "GitHub".into(), url: "https://github.com/x".into() }],
            links: vec![LinkCard { title: "My site".into(), url: "https://x.com".into(), ..Default::default() }],
            games: vec![Game { name: "Valorant".into(), username: "neko#1".into(), ..Default::default() }],
            works: vec![Work { title: "App".into(), url: "https://y.com".into(), ..Default::default() }],
            ..Bio::default()
        }
    }

    #[test]
    fn the_page_is_whole_and_has_each_part() {
        let out = html(&sample(), &[]);
        assert!(out.starts_with("<!DOCTYPE html>") && out.trim_end().ends_with("</html>"));
        for part in ["Neko", "@neko", "github.com/x", "My site", "Valorant", "Portfolio", "online"] {
            assert!(out.contains(part), "missing {part}");
        }
    }

    #[test]
    fn user_text_cannot_break_out_as_html() {
        let out = html(&sample(), &[]);
        // The "<there>" in the bio is escaped, never a live tag.
        assert!(out.contains("hi &lt;there&gt;") && !out.contains("<there>"));
    }

    #[test]
    fn only_real_web_links_are_kept() {
        let bio = Bio { links: vec![LinkCard { title: "bad".into(), url: "javascript:alert(1)".into(), ..Default::default() }], ..Bio::default() };
        let out = html(&bio, &[]);
        assert!(!out.contains("javascript:"), "a non-web link must be dropped");
    }

    #[test]
    #[ignore]
    fn write_a_sample_to_look_at() {
        let badges = vec![
            CustomBadge { id: 1, name: "Developer".into(), icon: "\u{1f4bb}".into(), color: [99, 102, 241], on: true, ..Default::default() },
            CustomBadge { id: 2, name: "VIP".into(), icon: "\u{1f451}".into(), color: [236, 72, 153], on: true, ..Default::default() },
        ];
        let bio = Bio {
            on: true,
            username: "nekomacore".into(),
            display: "Neko".into(),
            about: "digital artist & night owl. monochrome everything.".into(),
            avatar: "https://picsum.photos/seed/neko/200".into(),
            banner: "https://picsum.photos/seed/band/800/300".into(),
            status: "making things".into(),
            accent: [139, 92, 246],
            accent2: [17, 12, 32],
            socials: vec![
                Social { kind: "github".into(), label: "GitHub".into(), url: "https://github.com/x".into() },
                Social { kind: "youtube".into(), label: "YouTube".into(), url: "https://youtube.com/@x".into() },
                Social { kind: "x".into(), label: "X".into(), url: "https://x.com/x".into() },
                Social { kind: "discord".into(), label: "Discord".into(), url: "https://discord.gg/x".into() },
                Social { kind: "spotify".into(), label: "Spotify".into(), url: "https://open.spotify.com/x".into() },
            ],
            links: vec![
                LinkCard { title: "My shop".into(), about: "prints & commissions".into(), url: "https://x.com".into(), icon: "\u{1f6cd}".into() },
                LinkCard { title: "Newsletter".into(), about: "monthly".into(), url: "https://y.com".into(), icon: "\u{2709}".into() },
            ],
            games: vec![
                Game { name: "Valorant".into(), username: "neko#1234".into(), about: "Immortal".into(), image: "https://picsum.photos/seed/val/300".into(), url: "https://x.com".into() },
                Game { name: "osu!".into(), username: "neko".into(), about: String::new(), image: "https://picsum.photos/seed/osu/300".into(), url: "".into() },
            ],
            works: vec![
                Work { title: "Portfolio site".into(), about: "React + three.js".into(), image: "https://picsum.photos/seed/w1/300".into(), url: "https://x.com".into() },
                Work { title: "Album art".into(), about: "2025".into(), image: "https://picsum.photos/seed/w2/300".into(), url: "".into() },
            ],
            ..Bio::default()
        };
        std::fs::write("/tmp/bio_sample.html", html(&bio, &badges)).unwrap();
    }

    #[test]
    fn preset_pictures_and_sites_are_real_web_links() {
        let sites = IMG_SITES.iter().chain(BAN_SITES.iter()).chain(AVA_SITES.iter()).chain(MUSIC_SITES.iter());
        for u in BACKDROPS.iter().chain(BANNERS.iter()).chain(sites.map(|(_, u)| u)) {
            assert!(u.starts_with("https://"), "{u}");
        }
    }

    #[test]
    fn a_hidden_section_is_not_drawn() {
        let bio = Bio { sections: vec![Section::About], ..sample() };
        let out = html(&bio, &[]);
        assert!(!out.contains("github.com/x"), "socials were hidden");
    }
}
