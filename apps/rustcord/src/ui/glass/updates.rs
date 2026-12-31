//! LiquidGlass's own updates. (RustCord's own, `crate::updater`, would put the
//! official program back over this one, so this build doesn't install them.)
//!
//! An update is one file: a signature, a line about it, and the program as
//! zstd, either whole or only what differs from the version before. It comes
//! from a file on this computer or from a GitHub repository: its releases, or its
//! branch `updates`, whose `latest.json` lists them as GitHub lists releases.
//! It is installed only when the signature is LiquidGlass's (see [`KEY`]), the
//! program that comes out has the SHA-256 that was signed, and that program
//! starts. The settings are saved before, and the old program stays beside the
//! new one, to go back to. `tools/glass_update.py` makes the files.

use super::net::{self, Answer};
use crate::app::RustCord;
use crate::backend::{Command, Emitter, Event};
use crate::i18n::{tr, trf};
use crate::style::Theme;
use crate::ui::button::{Button, Size};
use super::control::subheading;
use crate::ui::settings::{note, toggle_row};
use eframe::egui::{vec2, Frame, Margin, ProgressBar, RichText, TextEdit, Ui};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

pub const VERSION: &str = "3.5.0";
pub const BUILD: u32 = 20_261_239;
pub const CHANNEL: &str = "stable";
/// Whose updates are genuine. (The other half of the key isn't in the code.)
const KEY: [u8; 32] = [
    0x93, 0xa0, 0x1c, 0xda, 0xce, 0xf1, 0x38, 0x10, 0xf6, 0x0d, 0x55, 0xd7, 0xf2, 0xf1, 0xf2, 0x5a, 0x32, 0xa0, 0x51, 0x45, 0x61, 0x23, 0x59, 0xb5, 0x1e, 0xbc, 0x3e, 0x13, 0x84, 0x89, 0xe7, 0x1b,
];
pub const EXTENSION: &str = "glassupdate";
const SYSTEM: &str = if cfg!(windows) { "windows-x86_64" } else { "linux-x86_64" };
const MOST_FILE: usize = 300 << 20;
const MOST_PROGRAM: u64 = 600 << 20;

const NOTES: [(&str, &[&str]); 20] = [
    (
        "3.1.0",
        &[
            "The Avatar decoration page now carries all three of Discord's cosmetics, the same picker as Profile and badges: a decoration around your picture, an effect that plays over your card, and a nameplate behind your name",
            "A song search: type a name, pick the track, and its cover, title, artist and a 30-second clip fill the music — the clip plays right here",
            "Your avatar can be a face from your own Discord (people you share servers with), not only a web search",
            "More banners to start from",
        ],
    ),
    (
        "3.0.0",
        &[
            "The Profile Builder is laid out like the profile sites: a wide card of real frosted glass, badges beside the name, small boxes for your Discord, the time, games and links, white shining icons, and a player underneath",
            "GIFs and MP4 clips really move on the profile now, as picture, banner or background. Until now they stood still",
            "A link to a page (Tenor, Pinterest and others) works: the picture in it is found and kept, and a link that doesn't work says why",
            "Pictures and GIFs are searched for and picked inside RustCord, or taken from your computer, and you set which part of them shows",
            "All 78 of Discord's badges, old avatar decorations beside the shop's, 30 places to be found on, 12 fonts and 8 effects for the name",
            "The song plays in RustCord when it is a sound file, and the bar shows where it really is",
            "The profile can fill the window",
        ],
    ),
    (
        "2.9.0",
        &[
            "Profile Builder, closer to the website: a glowing name, animated GIF backgrounds, banners and avatars (paste a GIF link), a game picker with popular names (or type your own), and nicer Photos and GIFs buttons to find pictures",
        ],
    ),
    (
        "2.8.0",
        &[
            "The Profile Builder now looks like the website: a full-bleed background behind a frosted glass card, a music player on the card (song, artist, cover, link), ready-made background and banner pictures to pick from (or find one online), and an app picker for socials",
        ],
    ),
    (
        "2.7.0",
        &[
            "A full Profile Builder on its own page: a personal profile with your name, status, bio, avatar, banner and background, social links, games and a portfolio, plus preset themes and your own colours — built with a live preview beside it and kept on your device only, no website and no link",
        ],
    ),
    (
        "2.6.0",
        &[
            "Make your own badges: a Badge Creator on the Profile page, with a custom name, an emoji or picture icon, a colour, a tooltip and a link, worn on your card (only you see them, never real Discord badges), with a live preview",
        ],
    ),
    (
        "2.5.5",
        &[
            "Searches now also pull the best-scored anime art from Safebooru, so a name or a dropped picture brings standout profile pictures (safe-rated only)",
        ],
    ),
    (
        "2.5.4",
        &[
            "Good matches rise to the top straight away by colour, instead of the list waiting for the slower look at every picture to finish",
        ],
    ),
    (
        "2.5.3",
        &[
            "Drag a picture onto the Profile Studio and it crops into a profile and finds images like it",
        ],
    ),
    (
        "2.5.2",
        &[
            "A thing-category (Cars, Football, Space) now brings real photos of the thing, not anime",
            "Every Discord profile effect there is, the removed ones included, is bundled to wear on your own card",
        ],
    ),
    (
        "2.5.1",
        &[
            "A set now pairs your picture with a different but matching banner (its show, or the nearest one found), each cropped to fit, instead of a banner made of the same picture",
        ],
    ),
    (
        "2.5.0",
        &[
            "Every Discord profile effect, past and present, to wear on your own card (only you see it), with a search",
            "Coordinated colours matched to the picture across the banner, the swatches and the theme",
            "A category brings its pictures here at once, instead of opening a website",
            "A smarter studio: it reads what is in a picture to pick, rank and colour by",
        ],
    ),
    (
        "2.4.0",
        &[
            "Shapes look and drift as they did at first, and answer you: the pointer, a click, your voice",
            "Rain that splashes, snow with crystals of its own, and lightning that strikes where you click",
            "RustCord understands pictures: it names what is in them and searches Pinterest, other sites and your computer with it",
            "Discord's effects on yourself: around your picture, over your profile, behind your name. Only you see them",
        ],
    ),
    (
        "2.3.0",
        &[
            "The banner is another picture that goes with yours, never the same one again",
            "Many more pictures inside the Profile Studio, and more with a press, without opening a website",
            "A link loads as soon as it is pasted: a picture's, a theme's",
            "The falling shapes are drawn anew: round, shining, with a comet's tail",
        ],
    ),
    ("2.2.0", &["The settings look as they did before, with everything new still in them"]),
    ("2.1.2", &["The colours of your picture come first on the page of colours, with five sets that go with them"]),
    ("2.1.1", &["Updates arrive without anything to press, and RustCord says so once they are in"]),
    (
        "2.1.0",
        &[
            "Updates come from GitHub by themselves",
            "The echo is made anew: it stays behind your words, with a room around it",
            "A louder voice without its noise, and a button to hear yourself",
            "Sets that belong together: the banner is the show's or made of the picture",
            "Pinterest opens inside, with your own sign-in: press a picture and its set is made",
            "Colours are taken from the picture as the eye sees them",
            "Shapes shine and shoot down like stars, 12 new ones, and a neon style",
            "Every part has its picture",
        ],
    ),
    (
        "2.0.0",
        &[
            "Smart Profile Studio: find pictures by name or by a picture of yours, and whole sets",
            "236 named colours in a library with search, groups and favourites, 60 ready palettes",
            "116 emoji to fall or to circle who talks, and 24 new effects around who talks",
            "Echo and amplifier (ALFADHI) and Fake Deafen are built in",
            "Settings in groups, with a search",
            "Updates that can be checked, undone and seen in a history",
        ],
    ),
    ("1.0.0", &["Glass, colours, falling shapes, profile cards, badges, mentions and presets"]),
];

#[cfg(test)]
pub fn names() -> impl Iterator<Item = &'static str> {
    NOTES.into_iter().flat_map(|n| n.1.iter().copied())
}

#[derive(Clone, Debug)]
pub enum Step {
    Look { repo: String, beta: bool },
    Get(Offer),
    File(PathBuf),
    Back,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    pub version: String,
    pub notes: String,
    pub url: String,
    pub size: u64,
    /// Only what differs from this version.
    pub small: bool,
}

pub enum News {
    Found(Result<Option<Offer>, String>),
    Going(&'static str, f32),
    /// This version is in place, for the next start.
    Done(String),
    Failed(String),
}

#[derive(Clone, Debug, Default, PartialEq)]
enum State {
    #[default]
    Quiet,
    Looking,
    Newest,
    Found(Offer),
    Going(&'static str, f32),
    Done(String),
    Failed(String),
}

#[derive(Default)]
pub struct Updates {
    state: State,
    file: Option<Kept>,
    looked: Option<std::time::Instant>,
}

/// `glass-updates.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    repo: String,
    auto: bool,
    beta: bool,
    history: Vec<(String, String)>,
    /// The version that ran last, to say so when a new one does.
    ran: String,
}

impl Default for Kept {
    fn default() -> Self {
        Self { repo: String::new(), auto: true, beta: false, history: Vec::new(), ran: String::new() }
    }
}

fn file(name: &str) -> Option<PathBuf> {
    Some(crate::paths::config_dir()?.join(name))
}

/// Where updates are looked for unless another place is written down.
const REPO: &str = "aboodzallal8-stack/LiquidGlass";

impl Kept {
    /// The repository to look in. None: what is written there isn't one.
    fn place(&self) -> Option<String> {
        if self.repo.trim().is_empty() { Some(REPO.to_owned()) } else { repo_of(&self.repo) }
    }

    fn read() -> Self {
        file("glass-updates.json").and_then(|f| std::fs::read(f).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    fn write(&self) {
        let Some(path) = file("glass-updates.json") else { return };
        let written = serde_json::to_vec_pretty(self).map_err(std::io::Error::from).and_then(|b| std::fs::write(&path, b));
        if let Err(e) = written {
            log::warn!("liquid glass: {} wasn't written: {e}", path.display());
        }
    }
}

/// What is signed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Header {
    version: String,
    build: u32,
    system: String,
    /// The SHA-256 of the program this is the difference from ("": whole).
    from: String,
    /// Of the program that comes out, and its length.
    sha256: String,
    size: u64,
}

/// The program that runs, where it was when it started: after an update
/// another one is there.
pub fn program() -> Option<PathBuf> {
    static EXE: OnceLock<Option<PathBuf>> = OnceLock::new();
    EXE.get_or_init(|| std::env::current_exe().ok()).clone()
}

/// What `--glass-check` says: that this program starts, and what it is.
pub fn check_line() -> String {
    format!("LiquidGlass {VERSION} {BUILD}")
}

fn hex_of(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

fn beside(exe: &Path, what: &str) -> PathBuf {
    let mut name = exe.file_stem().unwrap_or_default().to_owned();
    name.push(what);
    if cfg!(windows) {
        name.push(".exe");
    }
    exe.with_file_name(name)
}

/// The program in an update file, if all of it is as it was signed. `old`:
/// the one that is there now.
fn unpack(key: &[u8; 32], update: &[u8], old: &[u8]) -> Result<(Header, Vec<u8>), String> {
    let wrong = || "This isn't a LiquidGlass update.".to_owned();
    let mut parts = update.splitn(3, |b| *b == b'\n');
    let (Some(signature), Some(line), Some(packed)) = (parts.next(), parts.next(), parts.next()) else { return Err(wrong()) };
    let signature = std::str::from_utf8(signature).map_err(|_| wrong())?;
    // (Nothing in it is looked at before this.)
    if !crate::updater::verify(key, line, signature) {
        return Err("Its signature isn't LiquidGlass's, so it wasn't installed.".into());
    }
    let header: Header = serde_json::from_slice(line).map_err(|_| wrong())?;
    if header.system != SYSTEM {
        return Err("This update is for another system.".into());
    }
    if header.size > MOST_PROGRAM {
        return Err(wrong());
    }
    if !header.from.is_empty() && header.from != hex_of(old) {
        return Err("This small update is for another version. Use the full one.".into());
    }
    let mut out = Vec::with_capacity(header.size as usize);
    let prefix: &[u8] = if header.from.is_empty() { &[] } else { old };
    let read = zstd::stream::read::Decoder::with_ref_prefix(packed, prefix).and_then(|mut d| {
        d.window_log_max(30)?;
        d.take(header.size + 1).read_to_end(&mut out)
    });
    if read.is_err() || out.len() as u64 != header.size || hex_of(&out) != header.sha256 {
        return Err("The update is damaged, so it wasn't installed.".into());
    }
    Ok((header, out))
}

/// Whether the program `exe` starts and says it is `header`'s.
fn starts(exe: &Path, header: &Header) -> bool {
    use std::process::{Command, Stdio};
    let Ok(mut child) = Command::new(exe).arg("--glass-check").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else { return false };
    for _ in 0..200 {
        match child.try_wait() {
            Ok(Some(status)) => {
                let mut said = String::new();
                let _ = child.stdout.take().map(|mut o| o.read_to_string(&mut said));
                return status.success() && said.trim() == format!("LiquidGlass {} {}", header.version, header.build);
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(100)),
            Err(_) => break,
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    false
}

/// Puts `new` where `exe` is and keeps that as `old`. `exe` is there all the
/// time or, where the system can't do that, put back if it goes wrong.
fn swap(new: &Path, exe: &Path, old: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        let part = beside(exe, ".old-part");
        std::fs::copy(exe, &part)?;
        std::fs::rename(&part, old)?;
        std::fs::rename(new, exe)
    }
    #[cfg(not(unix))]
    {
        // (A running program can be renamed on Windows, but not replaced.)
        let _ = std::fs::remove_file(old);
        std::fs::rename(exe, old)?;
        std::fs::rename(new, exe).inspect_err(|_| drop(std::fs::rename(old, exe)))
    }
}

fn install(update: &[u8], say: &dyn Fn(&'static str, f32)) -> Result<String, String> {
    let exe = program().ok_or("RustCord doesn't know where it is.")?;
    say("Checking the signature and the file…", 0.0);
    let old = std::fs::read(&exe).map_err(|e| e.to_string())?;
    let (header, new) = unpack(&KEY, update, &old)?;
    if crate::updater::newer(VERSION, &header.version) || (header.version == VERSION && header.build < BUILD) {
        return Err("This is an older version. To go back, use \"Go back to the version before\".".into());
    }
    say("Saving your settings…", 0.0);
    save_settings()?;
    say("Installing…", 0.0);
    let staged = beside(&exe, ".new");
    let denied = |e: std::io::Error| match e.kind() {
        std::io::ErrorKind::PermissionDenied => "RustCord is in a folder it may not change. Install this version with its installer.".to_owned(),
        _ => e.to_string(),
    };
    let done = (|| {
        std::fs::write(&staged, &new).map_err(denied)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(0o755)).map_err(denied)?;
        }
        if !starts(&staged, &header) {
            return Err("The new version doesn't start on this computer. Nothing was changed.".to_owned());
        }
        swap(&staged, &exe, &beside(&exe, ".previous")).map_err(denied)
    })();
    if done.is_err() {
        let _ = std::fs::remove_file(&staged);
    }
    done.map(|()| header.version)
}

fn go_back() -> Result<String, String> {
    let exe = program().ok_or("RustCord doesn't know where it is.")?;
    let (previous, now) = (beside(&exe, ".previous"), beside(&exe, ".new"));
    save_settings()?;
    std::fs::copy(&previous, &now).map_err(|e| e.to_string())?;
    swap(&now, &exe, &previous).map_err(|e| e.to_string())?;
    Ok(tr("the version before").to_owned())
}

/// Copies of the settings before an update: the last five.
fn save_settings() -> Result<(), String> {
    let (Some(dir), Some(to)) = (crate::paths::config_dir(), file("glass-backups")) else { return Ok(()) };
    let failed = |e: std::io::Error| format!("{} ({e})", tr("Your settings couldn't be saved first, so nothing was changed."));
    // (Nothing to save yet.)
    let Some(bytes) = crate::backup::make(&dir) else { return Ok(()) };
    std::fs::create_dir_all(&to).map_err(failed)?;
    std::fs::write(to.join(format!("{}-{VERSION}.json", chrono::Local::now().format("%Y%m%d-%H%M%S"))), bytes).map_err(failed)?;
    let mut all = backups(&to);
    all.reverse();
    all.iter().skip(5).for_each(|f| drop(std::fs::remove_file(f)));
    Ok(())
}

/// The oldest first.
fn backups(dir: &Path) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "json")).collect();
    all.sort();
    all
}

/// `owner/name`, also out of the address of its page.
fn repo_of(typed: &str) -> Option<String> {
    let path = typed.trim().trim_start_matches("https://").trim_start_matches("github.com/");
    let mut parts = path.split('/');
    let (owner, name) = (parts.next()?, parts.next()?.trim_end_matches(".git"));
    let plain = |s: &str| !s.is_empty() && s.len() <= 100 && !s.starts_with('.') && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    (plain(owner) && plain(name)).then(|| format!("{owner}/{name}"))
}

/// The newest of a repository's releases that has a file for this system: the
/// small one, if there is one for the program with the hash `mine`.
fn offer(releases: &serde_json::Value, beta: bool, mine: &str) -> Option<Offer> {
    let mut best: Option<Offer> = None;
    for r in releases.as_array()? {
        if r["draft"] == true || (r["prerelease"] == true && !beta) {
            continue;
        }
        let Some(version) = r["tag_name"].as_str().map(|t| t.trim_start_matches('v').to_owned()) else { continue };
        if !crate::updater::newer(&version, best.as_ref().map_or(VERSION, |b| &b.version)) {
            continue;
        }
        let files: Vec<(&str, &serde_json::Value)> = r["assets"].as_array().into_iter().flatten().filter_map(|a| Some((a["name"].as_str()?, a))).filter(|(n, _)| n.contains(SYSTEM) && n.ends_with(EXTENSION)).collect();
        let small = files.iter().find(|(n, _)| n.contains(&format!("from-{}", &mine[..12.min(mine.len())])));
        let Some((_, asset)) = small.or(files.iter().find(|(n, _)| !n.contains("from-"))) else { continue };
        let Some(url) = asset["browser_download_url"].as_str().filter(|u| u.starts_with("https://github.com/")) else { continue };
        best = Some(Offer { version, notes: r["body"].as_str().unwrap_or_default().chars().take(3000).collect(), url: url.into(), size: asset["size"].as_u64().unwrap_or(0), small: small.is_some() });
    }
    best
}

pub async fn run(client: &reqwest::Client, step: Step, em: &Emitter) {
    let news = |n: News| em.emit(Event::Glass(Box::new(Answer::Update(n))));
    let bytes = match step {
        Step::Look { repo, beta } => {
            let found = async {
                let list = async |url: String| -> Result<Vec<serde_json::Value>, String> {
                    let answer = net::read(net::get(client, &url), 4 << 20, |_| {}).await?;
                    serde_json::from_slice(&answer).map_err(|_| "its answer can't be read".to_owned())
                };
                let branch = list(format!("https://raw.githubusercontent.com/{repo}/updates/latest.json")).await;
                let releases = list(format!("https://api.github.com/repos/{repo}/releases?per_page=15")).await;
                // (Either is enough.)
                let releases = serde_json::Value::Array(match (branch, releases) {
                    (Ok(a), Ok(b)) => [a, b].concat(),
                    (Ok(a), Err(_)) | (Err(_), Ok(a)) => a,
                    (Err(_), Err(e)) => return Err(e),
                });
                let mine = tokio::task::spawn_blocking(|| program().and_then(|p| std::fs::read(p).ok()).map(|b| hex_of(&b)).unwrap_or_default()).await.unwrap_or_default();
                Ok(offer(&releases, beta, &mine))
            };
            return news(News::Found(found.await));
        }
        Step::Get(offer) => {
            let said = std::sync::atomic::AtomicU32::new(0);
            let going = |n: usize| {
                let part = (n as f32 / offer.size.max(1) as f32).min(1.0);
                let now = (part * 50.0) as u32;
                if now > said.swap(now, std::sync::atomic::Ordering::Relaxed) {
                    news(News::Going("Downloading…", part));
                }
            };
            news(News::Going("Downloading…", 0.0));
            net::read(net::get(client, &offer.url).timeout(Duration::from_secs(1800)), MOST_FILE, going).await
        }
        Step::File(path) => match std::fs::metadata(&path) {
            Ok(m) if m.len() > MOST_FILE as u64 => Err("This isn't a LiquidGlass update.".into()),
            Ok(_) => std::fs::read(path).map_err(|e| e.to_string()),
            Err(e) => Err(e.to_string()),
        },
        Step::Back => return news(go_back().map_or_else(News::Failed, News::Done)),
    };
    let done = match bytes {
        Ok(bytes) => {
            let em = em.clone();
            let say = move |what, part| em.emit(Event::Glass(Box::new(Answer::Update(News::Going(what, part)))));
            tokio::task::spawn_blocking(move || install(&bytes, &say)).await.unwrap_or_else(|e| Err(e.to_string()))
        }
        Err(e) => Err(e),
    };
    news(done.map_or_else(News::Failed, News::Done));
}

impl RustCord {
    fn glass_update(&mut self, step: Step) {
        if let (Step::Back, Some(kept)) = (&step, &mut self.glass.updates.file) {
            // (Or the version that was left would come straight back.)
            kept.auto = false;
            kept.write();
        }
        self.glass.updates.state = if matches!(step, Step::Look { .. }) { State::Looking } else { State::Going("Checking the signature and the file…", 0.0) };
        self.backend.send(Command::Glass(Box::new(net::Job::Update(step))));
    }

    /// A minute after the start, and every six hours after that.
    pub(super) fn glass_look_for_updates(&mut self) {
        let u = &mut self.glass.updates;
        let kept = u.file.get_or_insert_with(Kept::read);
        if kept.ran != VERSION {
            let new = !std::mem::replace(&mut kept.ran, VERSION.to_owned()).is_empty();
            kept.write();
            if new {
                self.toast(trf("LiquidGlass was updated to {version}. What is new: LiquidGlass → Updates.", &[("version", &VERSION)]), false);
                return;
            }
        }
        let last = *u.looked.get_or_insert_with(std::time::Instant::now);
        let due = last.elapsed() > Duration::from_secs(if matches!(u.state, State::Quiet) { 60 } else { 6 * 3600 });
        if !due || !kept.auto || !matches!(u.state, State::Quiet | State::Newest | State::Failed(_)) {
            return;
        }
        u.looked = Some(std::time::Instant::now());
        if let Some(repo) = kept.place() {
            let beta = kept.beta;
            self.glass_update(Step::Look { repo, beta });
        }
    }

    pub(super) fn update_news(&mut self, news: News) {
        let u = &mut self.glass.updates;
        let kept = u.file.get_or_insert_with(Kept::read);
        let mut log = |what: String| {
            kept.history.insert(0, (chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(), what));
            kept.history.truncate(40);
            kept.write();
        };
        u.state = match news {
            News::Found(Ok(None)) => State::Newest,
            News::Found(Ok(Some(offer))) => State::Found(offer),
            // (GitHub's answer where there is no such repository.)
            News::Found(Err(e)) if e == "it isn't there any more" => State::Failed("No update was put on GitHub yet.".into()),
            News::Found(Err(e)) => State::Failed(e),
            News::Going(what, part) => State::Going(what, part),
            News::Done(version) => {
                log(trf("Installed {version}, over {old}", &[("version", &version), ("old", &VERSION)]));
                State::Done(version)
            }
            News::Failed(e) => {
                log(trf("Not installed: {error}", &[("error", &tr(&e))]));
                State::Failed(e)
            }
        };
        match &u.state {
            State::Found(offer) if u.file.as_ref().is_some_and(|k| k.auto) => {
                let offer = offer.clone();
                self.glass_update(Step::Get(offer));
            }
            State::Done(version) => {
                let text = trf("LiquidGlass {version} is ready: restart RustCord to use it.", &[("version", version)]);
                self.toast(text, false);
            }
            _ => {}
        }
    }

    pub(super) fn glass_updates_ui(&mut self, ui: &mut Ui, t: &Theme) {
        let mut step = None;
        let mut restart = false;
        let mut failed = None;
        let u = &mut self.glass.updates;
        let kept = u.file.get_or_insert_with(Kept::read);
        let before = kept.clone();

        subheading(ui, t, "Updates");
        Frame::none().fill(t.bg_hover).rounding(12.0).inner_margin(Margin::same(14.0)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(format!("LiquidGlass {VERSION}")).font(crate::style::bold_font(18.0)).color(t.header_primary));
            let what = [("build", BUILD.to_string()), ("channel", tr(if CHANNEL == "beta" { "Beta" } else { "Stable" }).to_owned()), ("base", env!("CARGO_PKG_VERSION").to_owned())];
            let what: Vec<(&str, &dyn std::fmt::Display)> = what.iter().map(|(k, v)| (*k, v as &dyn std::fmt::Display)).collect();
            ui.label(RichText::new(trf("Build {build} · {channel} · on RustCord {base}", &what)).size(13.0).color(t.text_muted));
            ui.add_space(8.0);
            let busy = matches!(u.state, State::Looking | State::Going(..));
            match &u.state {
                State::Quiet => {}
                State::Looking => note(ui, t, "Looking for a new version…"),
                State::Newest => note(ui, t, "You have the newest version."),
                State::Found(o) => {
                    let mb = format!("{:.1}", o.size as f64 / 1e6);
                    ui.label(RichText::new(trf("Version {version} is there ({size} MB)", &[("version", &o.version), ("size", &mb)])).size(14.5).color(t.header_primary));
                    if o.small {
                        note(ui, t, "Only what changed is downloaded.");
                    }
                    if !o.notes.is_empty() {
                        ui.label(RichText::new(&o.notes).size(13.0).color(t.text_normal));
                    }
                }
                State::Going(what, part) => {
                    ui.label(RichText::new(tr(what)).size(13.5).color(t.text_normal));
                    let bar = if *part > 0.0 { ProgressBar::new(*part).show_percentage() } else { ProgressBar::new(1.0).animate(true) };
                    ui.add(bar.desired_width(ui.available_width().min(420.0)).fill(t.accent));
                }
                State::Done(v) => drop(ui.label(RichText::new(trf("LiquidGlass {version} is ready: restart RustCord to use it.", &[("version", v)])).size(14.0).color(t.accent))),
                State::Failed(e) => drop(ui.label(RichText::new(tr(e)).size(13.5).color(t.danger))),
            }
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                if matches!(u.state, State::Done(_)) {
                    restart = Button::primary("Restart now").size(Size::Sm).show(ui, t).clicked();
                }
                if let State::Found(offer) = &u.state {
                    if Button::primary("Update now").size(Size::Sm).show(ui, t).clicked() {
                        step = Some(Step::Get(offer.clone()));
                    }
                }
                if Button::secondary("Check for updates").size(Size::Sm).enabled(!busy && kept.place().is_some()).show(ui, t).clicked() {
                    step = kept.place().map(|repo| Step::Look { repo, beta: kept.beta });
                }
                if Button::secondary("Update from a file…").size(Size::Sm).enabled(!busy).show(ui, t).clicked() {
                    step = rfd::FileDialog::new().set_title(tr("Update from a file…")).add_filter("LiquidGlass", &[EXTENSION]).pick_file().map(Step::File);
                }
                let previous = program().map(|p| beside(&p, ".previous")).filter(|p| p.is_file());
                if previous.is_some() && Button::secondary("Go back to the version before").size(Size::Sm).enabled(!busy).show(ui, t).clicked() {
                    step = Some(Step::Back);
                }
            });
        });
        ui.add_space(8.0);
        note(ui, t, "An update is installed only if it has LiquidGlass's signature, arrived whole and starts on this computer. Your settings, colours, favourites and sets are copied first and never deleted.");

        subheading(ui, t, "Where updates come from");
        let place = kept.place().unwrap_or_default();
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("github.com/{place}")).size(14.0).color(t.text_normal));
            if !place.is_empty() && Button::secondary("Open").size(Size::Sm).show(ui, t).clicked() {
                ui.ctx().open_url(eframe::egui::OpenUrl::new_tab(format!("https://github.com/{place}/releases")));
            }
        });
        ui.add_space(6.0);
        let typed = ui.add(TextEdit::singleline(&mut kept.repo).hint_text(tr("Another repository: name/repository")).desired_width(330.0).char_limit(200).margin(vec2(10.0, 8.0)));
        // (A link that was pasted needs no press.)
        if super::studio::pasted(ui, &typed) && !matches!(u.state, State::Looking | State::Going(..)) {
            step = kept.place().map(|repo| Step::Look { repo, beta: kept.beta });
        }
        if kept.place().is_none() {
            ui.label(RichText::new(tr("Write it as name/repository.")).size(12.5).color(t.danger));
        }
        note(ui, t, "RustCord looks there by itself, downloads what is new, and has it ready the next time it starts. Nothing to download by hand.");
        if let Some(on) = toggle_row(ui, t, "Update by itself", "Looks a minute after the start and every six hours, and installs what it finds for the next start.", kept.auto) {
            kept.auto = on;
        }
        if let Some(on) = toggle_row(ui, t, "Beta versions too", "New things earlier, and less tested.", kept.beta) {
            kept.beta = on;
        }

        subheading(ui, t, "What is new");
        for (version, lines) in NOTES {
            ui.label(RichText::new(version).font(crate::style::medium(14.0)).color(t.header_primary));
            for line in lines {
                ui.label(RichText::new(format!("• {}", tr(line))).size(13.5).color(t.text_normal));
            }
            ui.add_space(6.0);
        }
        subheading(ui, t, "History");
        if kept.history.is_empty() {
            note(ui, t, "Nothing here yet.");
        }
        for (when, what) in &kept.history {
            ui.label(RichText::new(format!("{when}  {what}")).size(13.0).color(t.text_muted));
        }
        let copies = file("glass-backups").map(|d| backups(&d)).unwrap_or_default();
        if let Some(last) = copies.last() {
            ui.add_space(8.0);
            let r = Button::secondary("Put back the settings from before the last update").size(Size::Sm).show(ui, t);
            if r.on_hover_text(last.file_name().unwrap_or_default().to_string_lossy()).clicked() {
                match crate::paths::config_dir().ok_or_else(String::new).and_then(|dir| crate::backup::leave(&dir, &crate::backup::read(last)?).map_err(|e| e.to_string())) {
                    Ok(()) => restart = true,
                    Err(e) => failed = Some(e),
                }
            }
        }
        if *kept != before {
            kept.write();
        }
        if let Some(e) = failed {
            self.toast(e, true);
        }
        if let Some(step) = step {
            self.glass_update(step);
        }
        if restart {
            self.restart(ui.ctx());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};
    use std::io::Write;

    /// An update file like `tools/glass_update.py`'s.
    fn update(key: &SigningKey, from: &[u8], new: &[u8], system: &str) -> Vec<u8> {
        let header = Header { version: "9.0.0".into(), build: 1, system: system.into(), from: if from.is_empty() { String::new() } else { hex_of(from) }, sha256: hex_of(new), size: new.len() as u64 };
        let line = serde_json::to_vec(&header).unwrap();
        let signature: String = key.sign(&line).to_bytes().iter().map(|b| format!("{b:02x}")).collect();
        let mut packed = zstd::stream::write::Encoder::with_ref_prefix(Vec::new(), 3, from).unwrap();
        packed.write_all(new).unwrap();
        [signature.as_bytes(), b"\n", &line, b"\n", &packed.finish().unwrap()].concat()
    }

    #[test]
    fn only_a_whole_and_genuine_update_comes_out() {
        let key = SigningKey::from_bytes(&[7; 32]);
        let public = key.verifying_key().to_bytes();
        let mut x = 1u32;
        let old: Vec<u8> = (0..200_000).map(|_| { x = x.wrapping_mul(1_103_515_245).wrapping_add(12345); (x >> 16) as u8 }).collect();
        let mut new = old.clone();
        new[100_000..100_010].copy_from_slice(b"0123456789");
        let whole = update(&key, &[], &new, SYSTEM);
        let small = update(&key, &old, &new, SYSTEM);
        assert_eq!(unpack(&public, &whole, &old).unwrap().1, new);
        assert_eq!(unpack(&public, &small, &old).unwrap().1, new);
        assert!(small.len() < whole.len() / 50, "{} of {}", small.len(), whole.len());
        // For another version, another system, by somebody else.
        assert!(unpack(&public, &small, &new).is_err());
        assert!(unpack(&public, &update(&key, &[], &new, "other"), &old).is_err());
        assert!(unpack(&[3; 32], &whole, &old).is_err());
        // Changed anywhere: the line, or the program.
        for at in [140, whole.len() / 2] {
            let mut bad = whole.clone();
            bad[at] ^= 1;
            assert!(unpack(&public, &bad, &old).is_err(), "{at}");
        }
        assert!(unpack(&public, &whole[..whole.len() - 9], &old).is_err());
        assert!(unpack(&public, b"", &old).is_err());
    }

    #[test]
    fn the_program_is_swapped_and_the_old_one_kept() {
        let dir = std::env::temp_dir().join(format!("glass-swap-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (exe, new) = (dir.join("rustcord"), dir.join("n"));
        std::fs::write(&exe, "one").unwrap();
        std::fs::write(&new, "two").unwrap();
        let old = beside(&exe, ".previous");
        swap(&new, &exe, &old).unwrap();
        let read = |p: &Path| std::fs::read_to_string(p).unwrap();
        assert_eq!((read(&exe), read(&old)), ("two".into(), "one".into()));
        // Without a new one, what is there stays.
        assert!(swap(&new, &exe, &old).is_err());
        assert_eq!(read(&exe), "two");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_newest_release_for_this_system_is_offered() {
        let asset = |n: &str| serde_json::json!({ "name": n, "size": 5, "browser_download_url": format!("https://github.com/a/b/releases/download/x/{n}") });
        let full = |v: &str| asset(&format!("LiquidGlass-{v}-{SYSTEM}.glassupdate"));
        let r = serde_json::json!([
            { "tag_name": "v9.1.0", "prerelease": true, "assets": [full("9.1.0")] },
            { "tag_name": "v9.0.0", "assets": [full("9.0.0"), asset(&format!("LiquidGlass-9.0.0-{SYSTEM}-from-abcdefabcdef.glassupdate"))] },
            { "tag_name": "v9.5.0", "assets": [asset("LiquidGlass-9.5.0-other.glassupdate")] },
            { "tag_name": "v1.0.0", "assets": [full("1.0.0")] },
        ]);
        let one = offer(&r, false, "abcdefabcdef0000").unwrap();
        assert_eq!((one.version.as_str(), one.small), ("9.0.0", true));
        assert!(!offer(&r, false, "ffffffffffff0000").unwrap().small);
        assert_eq!(offer(&r, true, "").unwrap().version, "9.1.0");
        assert_eq!(offer(&serde_json::json!({ "message": "Not Found" }), true, ""), None);
        assert_eq!(repo_of("https://github.com/me/glass.git").as_deref(), Some("me/glass"));
        assert_eq!(repo_of("me/glass").as_deref(), Some("me/glass"));
        for bad in ["", "me", "../x", "me/a?b", "a b/c"] {
            assert_eq!(repo_of(bad), None, "{bad}");
        }
    }
}
