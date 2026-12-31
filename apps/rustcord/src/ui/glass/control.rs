//! LiquidGlass's control centre: a window over RustCord itself, which changes
//! under it as the sliders move. It is made of the same glass.

use super::badges::{self, Kind};
use super::picker::{asked, colour, moods, palettes, Ask};
use super::{model, rgb, side_panel, stage, stickers, Pulse};
use crate::app::RustCord;
use crate::i18n::{tr, trf};
use crate::style::{bold_font, icon, icon_font, medium, overlay, Theme};
use crate::ui::button::{icon_button, Button, Size};
use crate::ui::badges::BadgeInfo;
use crate::ui::nitro_subscriber::NextBadge;
use crate::ui::settings::{note, toggle_row};
use crate::ui::voice_menu::slider_row_fmt;
use eframe::egui::{self, pos2, vec2, Align2, Color32, CursorIcon, FontId, Frame, Id, Key, Margin, Rect, RichText, Sense, Stroke, TextEdit, Ui, UiBuilder};
use model::{most, Background, CardColors, Dance, Detail, Falling, Frames, Look, Mentions, Part, Piece, Place, Presets, ProfileLook, Scene, Speaks, Tiles, FINISHES, MAX_NAME, MAX_PRESETS};
use rencord::SettingValue;
use std::collections::{BTreeSet, HashMap};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Tab {
    #[default]
    Overview,
    Glass,
    Light,
    Colours,
    Shapes,
    Parts,
    Motion,
    Calls,
    Sound,
    Profile,
    Studio,
    Bio,
    Mentions,
    Presets,
    Themes,
    Performance,
    Updates,
}

impl Tab {
    /// The pages, by what they are about.
    const ALL: [(&'static str, &'static [(Tab, &'static str, &'static str)]); 4] = [
        (
            "Look",
            &[
                (Tab::Overview, "Overview", icon::EYE),
                (Tab::Colours, "Colours", ""),
                (Tab::Glass, "Glass", icon::SHIELD),
                (Tab::Light, "Light", icon::STAR),
                (Tab::Shapes, "Falling shapes", icon::SPROUT),
                (Tab::Parts, "Every part", icon::PLUGIN),
                (Tab::Motion, "Motion", icon::BOLT),
            ],
        ),
        ("You", &[(Tab::Studio, "Profile Studio", icon::IMAGE_PLUS), (Tab::Bio, "Profile Builder", icon::FRIENDS), (Tab::Profile, "Profile and badges", icon::BADGE), (Tab::Mentions, "Mentions", icon::BELL)]),
        ("In calls", &[(Tab::Calls, "Calls and speaking", icon::VOICE), (Tab::Sound, "Sound and echo", icon::MIC)]),
        (
            "LiquidGlass",
            &[
                (Tab::Presets, "Presets", icon::FRIENDS),
                (Tab::Themes, "Download theme", icon::FILE),
                (Tab::Performance, "Performance", icon::SETTINGS),
                (Tab::Updates, "Updates", icon::DOWNLOAD),
            ],
        ),
    ];

    fn name(self) -> &'static str {
        Self::ALL.iter().flat_map(|g| g.1).find(|p| p.0 == self).map_or("", |p| p.1)
    }
}

include!("search.rs");

/// Its name, when it was asked for, and how often it was drawn since.
type Sought = (&'static str, f64, u32);

/// The setting that was searched for, which is lit up for a moment.
fn sought() -> Id {
    Id::new("glass_sought")
}

/// Where the setting `label` is: scrolled to and lit up, if it is the one
/// that was searched for.
pub fn found(ui: &Ui, label: &str, rect: Rect) {
    let Some((name, since, drawn)) = ui.data(|d| d.get_temp::<Sought>(sought())).filter(|s| s.0 == label) else { return };
    let age = ui.input(|i| i.time) - since;
    if age > 2.6 && drawn > 3 {
        ui.data_mut(|d| d.remove::<Sought>(sought()));
        return;
    }
    // (More than once: what is above it may get its height only as it is drawn.)
    if drawn < 4 {
        ui.scroll_to_rect(rect, Some(egui::Align::Center));
    }
    ui.data_mut(|d| d.insert_temp::<Sought>(sought(), (name, since, drawn + 1)));
    let k = (1.0 - (age as f32 / 2.6)).clamp(0.0, 1.0);
    ui.painter().rect_stroke(rect.expand2(vec2(6.0, 3.0)), 8.0, Stroke::new(2.0_f32, Color32::WHITE.gamma_multiply(k)));
    ui.ctx().request_repaint();
}

pub(super) fn subheading(ui: &mut Ui, t: &Theme, title: &str) {
    let top = ui.cursor().min;
    crate::ui::settings::subheading(ui, t, title);
    found(ui, title, Rect::from_min_max(top, pos2(top.x + ui.available_width(), ui.min_rect().bottom())));
}

/// What the page `tab` sets (`part`: the one shown on "Every part"), back to
/// how LiquidGlass comes. The rest of the look stays.
fn reset_page(look: &mut Look, tab: Tab, part: Part) {
    let d = Look::default();
    let part_back = |look: &mut Look, part: Part| match d.parts.get(&part) {
        Some(own) => drop(look.parts.insert(part, own.clone())),
        None => drop(look.parts.remove(&part)),
    };
    macro_rules! back {
        ($($field:ident),+) => {{ $(look.$field = d.$field;)+ }};
    }
    match tab {
        Tab::Overview => back!(reflections, refracts, glows, shadows, follow_pointer, ambient),
        Tab::Glass => back!(tint, opacity, blur, brightness, saturation, radius, shadow, thickness, gloss, tint2, gradient, gradient_angle),
        Tab::Light => back!(reflection, light, refraction, dispersion, border, rainbow, glow_color, glow, glow_size),
        Tab::Colours => back!(accent, text, background, cycle),
        Tab::Shapes => back!(falling),
        Tab::Parts => part_back(look, part),
        Tab::Motion => back!(speed, magnetic, morph, pages, floating),
        Tab::Calls => {
            part_back(look, Part::Calls);
            back!(tiles, tile_colors, tile_strength, people, speaks, speaking, speaks_with, speaks_size, speaks_speed, speaks_stickers, speaks_dance, speaks_words, call_scene, calls);
        }
        Tab::Profile => back!(profile),
        Tab::Bio => back!(bio),
        Tab::Mentions => back!(mentions),
        Tab::Presets | Tab::Themes | Tab::Studio | Tab::Sound | Tab::Updates => {}
        Tab::Performance => back!(detail, frames, smooth, ambient, away),
    }
}

/// The plugin's look as it is now, and its window.
#[derive(Default)]
pub struct ControlCentre {
    pub(super) look: Look,
    pub(super) presets: Presets,
    pub(super) saved_look: String,
    pub(super) saved_presets: String,
    pub(super) loaded: bool,
    /// The look changed: the theme has yet to follow.
    pub(super) changed: bool,
    /// How far round the colours are that change by themselves (0: they don't).
    pub(super) step: u32,
    /// What is typed in the search.
    search: String,
    pub(super) studio: super::studio::Studio,
    pub(super) bio: super::bio::Desk,
    /// Discord's shop was asked for, for its effects.
    pub(super) asked_shop: bool,
    pub(super) updates: super::updates::Updates,
    /// It has yet to be saved, once the pointer lets go.
    unsaved: bool,
    pub(super) open: bool,
    tab: Tab,
    part: Option<Part>,
    /// The control centre's language ([`model::LANGUAGE`]).
    pub(super) language: String,
    /// The look before and after a page was put back, to undo that.
    undo: Option<(Look, Look)>,
    /// Asked to put everything back: once more to do it.
    reset_asked: bool,
    /// Take the colours of the theme that is loaded: with the next
    /// `apply_theme`, or once the rest of it is here.
    pub(crate) wear_theme: bool,
    pub(crate) wear_later: bool,
    /// The link typed on "Download theme"; whether its theme is on its way
    /// (with the source before it), and the themes there are.
    link: String,
    fetching: Option<Option<String>>,
    themes: Option<Vec<crate::theme_files::LocalTheme>>,
    /// A preset being saved: its picture is still to be taken.
    saving: Option<Saving>,
    /// The one saved last, shown big, and the name typed for it.
    saved: Option<(String, String)>,
    /// The presets' pictures, by name; None for one without.
    pictures: HashMap<String, Option<egui::TextureHandle>>,
}

struct Saving {
    name: String,
    since: f64,
    asked: bool,
}

/// How wide a preset's picture is kept.
const PICTURE_PX: u32 = 720;

/// The file of the preset `name`'s picture.
fn picture_file(name: &str) -> Option<std::path::PathBuf> {
    // (A name may have anything in it: FNV-1a makes a file's of it.)
    let id = name.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    Some(crate::ui::person_look::dir()?.join(format!("glass-{id:016x}.png")))
}

/// Keeps `shot`, the window as it is, as the preset's picture.
fn keep_shot(name: &str, shot: &egui::ColorImage) -> Option<()> {
    let [w, h] = shot.size.map(|s| s as u32);
    let bytes: Vec<u8> = shot.pixels.iter().flat_map(|p| [p.r(), p.g(), p.b()]).collect();
    let picture = image::RgbImage::from_raw(w, h, bytes)?;
    let width = PICTURE_PX.min(w);
    let small = image::imageops::thumbnail(&picture, width.max(1), (h * width / w.max(1)).max(1));
    let file = picture_file(name)?;
    std::fs::create_dir_all(file.parent()?).ok()?;
    small.save_with_format(file, image::ImageFormat::Png).map_err(|e| log::warn!("liquid glass: a preset's picture wasn't kept: {e}")).ok()
}

const SIZE: egui::Vec2 = vec2(960.0, 700.0);
const NAV: f32 = 196.0;
const PREVIEW: f32 = 148.0;

pub(super) fn percent(v: f32) -> String {
    format!("{v:.0}%")
}

pub(super) fn pixels(v: f32) -> String {
    format!("{v:.0} px")
}

fn degrees(v: f32) -> String {
    format!("{v:.0}°")
}

/// A slider for one amount. True when it moved.
fn amount(ui: &mut Ui, t: &Theme, label: &str, value: &mut f32, most: f32, text: fn(f32) -> String) -> bool {
    let id = ui.id().with(("glass", label));
    let top = ui.cursor().min;
    let right = top.x + ui.available_width() - 8.0;
    let moved = slider_row_fmt(ui, t, id, label, value, most, text).0;
    found(ui, label, Rect::from_min_max(top, pos2(right + 8.0, ui.min_rect().bottom())));
    ui.painter().text(pos2(right, top.y + 17.0), Align2::RIGHT_CENTER, text(*value), FontId::proportional(13.0), t.text_muted);
    moved
}

/// An amount's name, value, largest value and how it reads.
pub(super) type Amount<'a> = (&'a str, &'a mut f32, f32, fn(f32) -> String);

/// Two columns of amounts.
pub(super) fn amounts(ui: &mut Ui, t: &Theme, rows: &mut [Amount]) -> bool {
    let mut changed = false;
    ui.columns(2, |columns| {
        for (i, (label, value, most, text)) in rows.iter_mut().enumerate() {
            changed |= amount(&mut columns[i % 2], t, label, value, *most, *text);
        }
    });
    changed
}

/// A switch with its description. True when flipped.
pub(super) fn switch(ui: &mut Ui, t: &Theme, title: &str, desc: &str, on: &mut bool) -> bool {
    let top = ui.cursor().min;
    let flipped = toggle_row(ui, t, title, desc, *on).inspect(|v| *on = *v).is_some();
    found(ui, title, Rect::from_min_max(top, pos2(top.x + ui.available_width(), ui.min_rect().bottom())));
    flipped
}

/// One of several in a row. The one picked, if another.
pub(super) fn choice<T: PartialEq + Copy>(ui: &mut Ui, t: &Theme, options: &[(T, &str)], now: T) -> Option<T> {
    let mut picked = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        for (value, label) in options {
            let button = if *value == now { Button::primary(label) } else { Button::secondary(label) };
            if button.size(Size::Sm).show(ui, t).clicked() && *value != now {
                picked = Some(*value);
            }
        }
    });
    picked
}

fn background(ui: &mut Ui, t: &Theme, b: &mut Background, scenes: &[(Scene, &str)]) -> bool {
    let mut changed = false;
    if let Some(scene) = choice(ui, t, scenes, b.scene) {
        b.scene = scene;
        changed = true;
    }
    ui.add_space(6.0);
    let shown = match b.scene {
        Scene::Solid => 1,
        Scene::Picture => 0,
        _ => 4,
    };
    if shown == 4 {
        subheading(ui, t, "Ready palettes");
        if let Some(colors) = palettes(ui, t, &model::PALETTES, b.colors) {
            b.colors = colors;
            changed = true;
        }
        ui.add_space(8.0);
    }
    ui.columns(2, |columns| {
        for (i, label) in ["First colour", "Second colour", "Third colour", "Fourth colour"].into_iter().enumerate().take(shown) {
            changed |= colour(&mut columns[i % 2], t, label, &mut b.colors[i]);
        }
    });
    if shown > 0 {
        changed |= amount(ui, t, "Brightness of the background", &mut b.brightness, most::PERCENT, percent);
    }
    if b.scene == Scene::Gradient {
        changed |= amount(ui, t, "Angle of the background", &mut b.angle, most::DEGREES, degrees);
    }
    changed
}

/// A piece of every kind of glass, over the look's own background.
fn preview(ui: &mut Ui, t: &Theme, look: &Look) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), PREVIEW), Sense::hover());
    let calls = look.speaks.glows();
    stage(ui, rect, &look.background);
    let p = ui.painter_at(rect);
    let glass = |r: Rect, round: f32, part: Part| {
        p.add(side_panel(r, round, part, t));
    };
    let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(rect.min + vec2(x, y), vec2(w, h));
    let text = |at: egui::Pos2, s: &str, size: f32, c: Color32| {
        p.text(at, Align2::LEFT_CENTER, tr(s), medium(size), c);
    };
    let w = rect.width();
    glass(at(10.0, 10.0, 34.0, 128.0), 10.0, Part::Servers);
    for i in 0..3 {
        p.rect_filled(at(17.0, 18.0 + 28.0 * i as f32, 20.0, 20.0), 6.0, [t.accent, rgb(look.background.colors[2]), rgb(look.background.colors[3])][i]);
    }
    glass(at(50.0, 10.0, 118.0, 128.0), 10.0, Part::Channels);
    for (i, name) in ["general", "design", "music"].into_iter().enumerate() {
        let row = at(56.0, 17.0 + 27.0 * i as f32, 106.0, 23.0);
        if i == 1 {
            p.rect_filled(row, 6.0, t.bg_selected);
        }
        text(row.left_center() + vec2(8.0, 0.0), &format!("# {name}"), 12.5, if i == 1 { t.header_primary } else { t.channel_default });
    }
    let chat = at(174.0, 10.0, w - 174.0 - 176.0, 128.0);
    glass(chat, 10.0, Part::Chat);
    text(chat.min + vec2(14.0, 20.0), "Nova", 13.0, t.header_primary);
    text(chat.min + vec2(14.0, 37.0), "Everything behind this is bent and blurred.", 12.5, t.text_normal);
    let button = Rect::from_min_size(chat.min + vec2(14.0, 52.0), vec2(74.0, 26.0));
    p.rect_filled(button, 7.0, t.accent);
    p.text(button.center(), Align2::CENTER_CENTER, tr("Button"), medium(12.5), Color32::WHITE);
    let input = Rect::from_min_max(pos2(chat.left() + 10.0, chat.bottom() - 36.0), chat.max - vec2(10.0, 8.0));
    glass(input, 8.0, Part::MessageBox);
    text(input.left_center() + vec2(10.0, 0.0), "Message #design", 12.5, t.text_muted);
    let tile = at(w - 168.0, 10.0, 158.0, 74.0);
    super::mark(tile, Part::Calls, Pulse::Speaking, if calls { 0.9 } else { 0.0 });
    p.rect_filled(tile, super::tile_corner(8.0), super::tile_color(0, rgb(look.calls.colors[1])));
    p.circle_filled(tile.center() - vec2(0.0, 4.0), 13.0, t.accent);
    text(tile.left_bottom() + vec2(10.0, -12.0), "Speaking", 11.5, Color32::WHITE);
    if look.falling.on {
        super::shower(&p, ui.ctx(), rect);
    }
    let menu = at(w - 168.0, 92.0, 158.0, 46.0);
    glass(menu, 8.0, Part::Menus);
    text(menu.min + vec2(12.0, 14.0), "A menu", 12.5, t.text_normal);
    text(menu.min + vec2(12.0, 32.0), "Delete", 12.5, t.danger);
}

/// The same look, whatever badges are worn with it.
fn same(a: &Look, b: &Look) -> bool {
    a.profile.badges == b.profile.badges && a == b || *a == Look { profile: ProfileLook { badges: a.profile.badges.clone(), ..b.profile.clone() }, ..b.clone() }
}

/// Three dots that open the control centre. True when clicked.
pub fn colours_button(ui: &mut Ui, rect: Rect, tip: &str) -> bool {
    let r = ui.interact(rect, ui.id().with(("glass_colours", tip)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
    let far = if r.hovered() { 5.5 } else { 4.5 };
    for (i, c) in [(250, 90, 140), (90, 150, 255), (90, 220, 150)].into_iter().enumerate() {
        let a = i as f32 * std::f32::consts::TAU / 3.0;
        ui.painter().circle_filled(rect.center() + vec2(a.sin(), -a.cos()) * far, 5.5, Color32::from_rgb(c.0, c.1, c.2));
    }
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tr(tip)));
    r.on_hover_text(tr(tip)).clicked()
}

/// How far the next Nitro badge is: its picture, the time left and a bar.
pub fn countdown(ui: &mut Ui, t: &Theme, next: &NextBadge, color: Color32) {
    // Every badge of Nitro in its colour, as Discord lines them up: those you
    // had, yours alight, and those to come.
    const METALS: [(&str, [u8; 3]); 9] = [("Nitro", [206, 212, 230]), ("Nitro Bronze", [208, 106, 48]), ("Nitro Silver", [168, 178, 184]), ("Nitro Gold", [246, 166, 32]), ("Nitro Platinum", [72, 148, 246]), ("Nitro Diamond", [150, 92, 250]), ("Nitro Emerald", [92, 230, 62]), ("Nitro Ruby", [244, 48, 98]), ("Nitro Opal", [255, 120, 214])];
    let room = ui.available_width() - 20.0;
    let (in_row, side) = if room >= 296.0 { (9, ((room - 48.0) / 9.0).min(34.0)) } else { (6, 32.0) };
    let rows = 9_usize.div_ceil(in_row) as f32;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 80.0 + rows * (side + 6.0)), Sense::hover());
    ui.painter().rect_filled(rect, 10.0, overlay(0.1));
    for (i, (name, [r, g, b])) in METALS.into_iter().enumerate() {
        let at = rect.min + vec2(10.0 + (i % in_row) as f32 * (side + 6.0), 32.0 + (i / in_row) as f32 * (side + 6.0));
        let tile = Rect::from_min_size(at, vec2(side, side));
        let (now, color) = (i == next.index, Color32::from_rgb(r, g, b));
        let p = ui.painter();
        if now {
            for n in 1..=4 {
                p.rect_stroke(tile.expand(n as f32 * 1.2), 8.0 + n as f32 * 1.2, Stroke::new(1.3_f32, color.gamma_multiply(0.4 / n as f32)));
            }
        }
        p.add(super::blend(tile, 8.0.into(), [Color32::from_rgb(44, 47, 58), Color32::from_rgb(34, 36, 45)], vec2(0.0, 1.0)));
        if now {
            p.rect_stroke(tile, 8.0, Stroke::new(1.4_f32, color));
        }
        let there = if i <= next.index { 1.0 } else { 0.4 };
        let sign = tile.shrink(side * 0.2);
        // (Opal is of more than one colour.)
        let halves = if i == 8 { [(0.0, 0.5, Color32::from_rgb(98, 226, 246)), (0.5, 1.0, color)] } else { [(0.0, 1.0, color), (1.0, 1.0, color)] };
        for (from, to, color) in halves.into_iter().filter(|h| h.1 > h.0) {
            let part = Rect::from_min_max(pos2(tile.left() + side * from, tile.top()), pos2(tile.left() + side * to, tile.bottom()));
            crate::ui::paint_icon(&p.with_clip_rect(part.intersect(ui.clip_rect())), sign, icon::NITRO, color.gamma_multiply(there));
        }
        ui.interact(tile, ui.id().with(("nitro_tile", i)), Sense::hover()).on_hover_text(name);
    }
    crate::ui::settings::nav_icon(ui, "nitro", rect.left_top() + vec2(20.0, 17.0), Color32::WHITE);
    ui.painter().text(rect.left_top() + vec2(34.0, 17.0), Align2::LEFT_CENTER, "Nitro", bold_font(13.0), t.header_primary);
    let inside = Rect::from_min_max(pos2(rect.left() + 10.0, rect.bottom() - 42.0), rect.max - vec2(12.0, 8.0));
    let text = trf("{left} to {badge}", &[("left", &next.left), ("badge", &next.name)]);
    bar(&mut ui.new_child(UiBuilder::new().max_rect(inside)), t, badges::ALL[next.index].icon, &text, next.progress, color);
}

fn bar(ui: &mut Ui, t: &Theme, icon: &str, text: &str, progress: f32, color: Color32) {
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::hover());
    crate::ui::paint_contained(ui, Rect::from_center_size(rect.left_center() + vec2(12.0, 0.0), vec2(24.0, 24.0)), egui::Image::new(icon));
    let line = Rect::from_min_max(pos2(rect.left() + 32.0, rect.bottom() - 9.0), pos2(rect.right(), rect.bottom() - 4.0));
    let p = ui.painter();
    p.with_clip_rect(rect).text(rect.left_top() + vec2(32.0, 9.0), Align2::LEFT_CENTER, text, medium(12.5), t.text_normal);
    p.rect_filled(line, 2.5, overlay(0.16));
    p.rect_filled(line.with_max_x(line.left() + line.width() * progress.clamp(0.02, 1.0)), 2.5, color.lerp_to_gamma(Color32::WHITE, 0.45));
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ProgressIndicator, true, text));
}

/// One colour, and everything in colours that go with it.
fn everything(ui: &mut Ui, t: &Theme, look: &Look, picture: Option<[model::Rgb; 4]>) {
    // (First, with what goes with it: the colours most people come here for.)
    subheading(ui, t, "From your picture");
    let mut picked = None;
    match picture {
        Some(own) => {
            let mut all = vec![("Your picture", own)];
            all.extend(model::matches(own[1]).into_iter().take(3));
            all.extend(model::matches(own[2]).into_iter().take(2));
            picked = palettes(ui, t, &all, look.background.colors);
        }
        None => note(ui, t, "Its colours are known once your profile has been open."),
    }
    subheading(ui, t, "One colour for everything");
    note(ui, t, "The glass, its light, the backgrounds, calls, who talks, mentions and your profile all follow. Undo is above.");
    let seed = Id::new("glass_seed");
    let mut c = ui.data(|d| d.get_temp::<model::Rgb>(seed)).unwrap_or(look.background.colors[1]);
    if colour(ui, t, "Your colour", &mut c) {
        ui.data_mut(|d| d.insert_temp(seed, c));
        super::picker::ask(ui, Ask::Paint(model::matches(c)[0].1));
    }
    subheading(ui, t, "Goes well with it");
    picked = picked.or(palettes(ui, t, &model::matches(c), look.background.colors));
    subheading(ui, t, "Shapes that match");
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        moods(ui, t, look.background.colors[1], 4);
    });
    subheading(ui, t, "Ready colours for everything");
    picked = picked.or(palettes(ui, t, &model::PALETTES, look.background.colors));
    subheading(ui, t, "Colour library");
    note(ui, t, "One click puts a colour and what goes with it on everything. A right click keeps it among your favourites.");
    ui.add_space(6.0);
    if let Some(c) = super::picker::library(ui, t, c, true) {
        ui.data_mut(|d| d.insert_temp(seed, c));
        super::picker::ask(ui, Ask::Paint(model::matches(c)[0].1));
    }
    if let Some(colors) = picked {
        ui.data_mut(|d| d.insert_temp(seed, colors[1]));
        super::picker::ask(ui, Ask::Paint(colors));
    }
}

/// A row of the list on the left. True when clicked.
fn nav_row(ui: &mut Ui, t: &Theme, width: f32, glyph: Option<&str>, name: &str, under: Option<&str>, here: bool) -> bool {
    let (row, r) = ui.allocate_exact_size(vec2(width, if under.is_some() { 40.0 } else { 31.0 }), Sense::click());
    if here || r.hovered() {
        ui.painter().rect_filled(row, 8.0, if here { t.bg_selected } else { t.bg_hover });
    }
    if here {
        ui.painter().rect_filled(Rect::from_min_max(row.min + vec2(0.0, 8.0), pos2(row.left() + 3.0, row.bottom() - 8.0)), 1.5, t.accent);
    }
    let c = if here { t.header_primary } else { t.interactive_normal };
    let p = ui.painter().with_clip_rect(row);
    let left = row.left() + if glyph.is_some() { 38.0 } else { 10.0 };
    if let Some(glyph) = glyph {
        let at = row.left_center() + vec2(20.0, 0.0);
        if glyph.is_empty() {
            for (x, y, c) in [(0.0, -3.5, [255, 90, 90]), (-4.0, 3.5, [90, 210, 130]), (4.0, 3.5, [90, 140, 255])] {
                p.circle_filled(at + vec2(x, y), 4.2, rgb(c));
            }
        }
        p.text(at, Align2::CENTER_CENTER, glyph, icon_font(16.0), c);
    }
    let lift = if under.is_some() { 8.0 } else { 0.0 };
    p.text(pos2(left, row.center().y - lift), Align2::LEFT_CENTER, name, medium(14.0), c);
    if let Some(under) = under {
        p.text(pos2(left, row.center().y + lift), Align2::LEFT_CENTER, under, FontId::proportional(11.5), t.text_muted);
    }
    r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, here, name));
    r.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// Emoji to pick as many of as wanted. True when that changed.
fn sticker_chips(ui: &mut Ui, t: &Theme, picked: &mut BTreeSet<String>) -> bool {
    let before = picked.len();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for (i, (code, name)) in stickers::ALL.iter().enumerate() {
            let on = picked.contains(*code);
            let (rect, r) = ui.allocate_exact_size(vec2(44.0, 44.0), Sense::click());
            if !ui.is_rect_visible(rect) {
                continue;
            }
            ui.painter().rect_filled(rect, 9.0, if on || r.hovered() { t.bg_selected } else { t.bg_hover });
            if on {
                ui.painter().rect_stroke(rect, 9.0, Stroke::new(2.0_f32, t.accent));
            }
            let (texture, uv) = stickers::on_sheet(ui.ctx(), i);
            ui.painter().image(texture, rect.shrink(if r.hovered() { 6.0 } else { 8.0 }), uv, Color32::WHITE);
            r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, on, tr(name)));
            if r.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tr(name)).clicked() && (picked.remove(*code) || picked.len() < Falling::MOST_STICKERS) && !on {
                picked.insert((*code).to_owned());
            }
        }
    });
    before != picked.len()
}

/// Words to add with a press.
pub(super) const WORDS: [&str; 12] = ["{name} is talking", "Listen!", "🔥 On fire", "👑 The boss speaks", "🎤 Live now", "😂 Here we go again", "🤫 Quiet, {name} is talking", "💬 Blah blah blah", "⚡ Pro player", "🎮 In the zone", "❤️ Love this voice", "👀 Wait, what?"];

/// A small button with emoji in its words, which `Button` doesn't draw.
fn word_chip(ui: &mut Ui, t: &Theme, text: &str, on: bool) -> egui::Response {
    let font = crate::style::medium(13.0);
    let (rect, r) = ui.allocate_exact_size(vec2(crate::ui::text_emoji_width(ui, text, &font) + 24.0, 30.0), Sense::click());
    let back = if on { t.accent } else if r.hovered() { t.bg_selected } else { t.bg_hover };
    ui.painter().rect_filled(rect, 9.0, back);
    crate::ui::paint_text_emoji(ui, ui.painter(), rect.left_center() + vec2(12.0, 0.0), text, font, if on { Color32::WHITE } else { t.header_primary });
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, text));
    r.on_hover_cursor(CursorIcon::PointingHand)
}

/// What is written over who talks: your own words and ready ones.
fn words_ui(ui: &mut Ui, t: &Theme, words: &mut Vec<String>) -> bool {
    let before = words.clone();
    subheading(ui, t, "Words when somebody talks");
    note(ui, t, "They come up over whoever talks in a call, another each time. Write {name} where their name goes. Only you see them.");
    ui.add_space(6.0);
    let id = egui::Id::new("glass_words_new");
    let mut new = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_default();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let r = ui.add(egui::TextEdit::singleline(&mut new).id(id.with("text")).hint_text(tr("Your own words")).desired_width(280.0).char_limit(Look::LONGEST_WORDS).margin(vec2(10.0, 8.0)));
        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let there = !new.trim().is_empty() && words.len() < Look::MOST_WORDS;
        if (Button::primary("Add").size(Size::Sm).enabled(there).show(ui, t).clicked() || enter) && there {
            words.push(std::mem::take(&mut new).trim().to_owned());
        }
    });
    ui.data_mut(|d| d.insert_temp(id, new));
    let mut gone = None;
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for (i, w) in words.iter().enumerate() {
            if word_chip(ui, t, &format!("{}  ✕", tr(w)), true).on_hover_text(tr("Remove")).clicked() {
                gone = Some(i);
            }
        }
        for w in WORDS.iter().filter(|w| before.len() < Look::MOST_WORDS && !before.iter().any(|b| b == *w)) {
            if word_chip(ui, t, &format!("+  {}", tr(w)), false).clicked() {
                words.push((*w).to_owned());
            }
        }
    });
    if let Some(i) = gone {
        words.remove(i);
    }
    *words != before
}

/// The ways to show who talks, each as it looks. The one picked, if another.
fn effects(ui: &mut Ui, t: &Theme, look: &Look) -> Option<Speaks> {
    let mut picked = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        for (speaks, name) in Speaks::ALL {
            let on = look.speaks == speaks;
            let (rect, r) = ui.allocate_exact_size(vec2(108.0, 104.0), Sense::click());
            ui.painter().rect_filled(rect, 10.0, if on || r.hovered() { t.bg_selected } else { t.bg_hover });
            if on {
                ui.painter().rect_stroke(rect, 10.0, Stroke::new(2.0_f32, t.accent));
            }
            let av = Rect::from_center_size(rect.center() - vec2(0.0, 10.0), vec2(40.0, 40.0));
            let p = ui.painter_at(rect);
            if speaks == Speaks::Glow {
                for i in 1..=5 {
                    p.circle_filled(av.center(), 20.0 + 2.6 * i as f32, rgb(look.speaking).gamma_multiply(0.16));
                }
            }
            p.circle_filled(av.center(), 20.0, rgb(look.speaking.map(|c| c / 3)));
            p.text(av.center(), Align2::CENTER_CENTER, icon::VOICE, icon_font(18.0), Color32::WHITE);
            if speaks != Speaks::Nothing {
                p.circle_stroke(av.center(), 21.0, Stroke::new(2.0_f32, rgb(look.speaking)));
            }
            if ui.is_rect_visible(rect) {
                super::voice(&p, av, 1.0, speaks);
            }
            ui.painter().text(rect.center_bottom() - vec2(0.0, 11.0), Align2::CENTER_CENTER, tr(name), FontId::proportional(12.0), t.text_normal);
            r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, on, tr(name)));
            if r.on_hover_cursor(CursorIcon::PointingHand).clicked() && !on {
                picked = Some(speaks);
            }
        }
    });
    picked
}

/// Puts ready colours or ready shapes on a look.
pub(super) fn dress(look: &mut Look, ask: Ask) {
    match ask {
        Ask::Paint(colors) => look.paint(colors),
        Ask::Mood(name) => {
            if let Some((_, mood)) = model::moods().into_iter().find(|m| m.0 == name) {
                let f = &mut look.falling;
                *f = Falling { place: f.place, calls: f.calls, own: std::mem::take(&mut f.own), ..mood };
            }
        }
    }
}

/// How loud your microphone is in a call right now.
fn level_meter(ui: &mut Ui, t: &Theme, connected: bool) {
    let db = if connected { voice::call_input_level_db().clamp(-60.0, 0.0) } else { -60.0 };
    let text = if connected { trf("Your microphone now: {db} dBFS", &[("db", &format!("{db:.0}"))]) } else { tr("Your microphone's level shows here during a call.").to_owned() };
    ui.label(RichText::new(text).size(13.0).color(t.text_normal));
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width().min(420.0), 10.0), Sense::hover());
    ui.painter().rect_filled(rect, 5.0, overlay(0.16));
    let c = if db > -3.0 { t.danger } else { t.accent };
    ui.painter().rect_filled(rect.with_max_x(rect.left() + rect.width() * ((db + 60.0) / 60.0).max(0.01)), 5.0, c);
    if connected {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(80));
    }
    ui.add_space(6.0);
}

/// Your card as the settings have it, with the badges you wear.
fn card_preview(ui: &mut Ui, t: &Theme, look: &ProfileLook, me: Option<&discord::model::User>, picture: Option<[model::Rgb; 4]>) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), PREVIEW), Sense::hover());
    let worn: Vec<&badges::Badge> = badges::ALL.iter().filter(|b| look.badges.contains(b.id)).collect();
    // (Its two colours, as `card_colors` would take them from the picture itself.)
    let colors = super::card_colors(look, picture).map(|c| c.map(rgb));
    ui.painter().add(super::card(ui.ctx(), rect, look.corner.into(), look, colors, t.surface_high, None));
    let top = rect.shrink(2.0).with_max_y(rect.top() + 52.0);
    let corner = (look.corner - 2.0).max(0.0);
    let bright = colors.unwrap_or([t.accent, t.accent]).map(|c| c.lerp_to_gamma(Color32::WHITE, 0.14));
    ui.painter().add(super::banner(top, egui::Rounding { nw: corner, ne: corner, sw: 0.0, se: 0.0 }, bright));
    let av = Rect::from_center_size(rect.left_center() + vec2(62.0, 0.0), vec2(80.0, 80.0));
    let round = 40.0 * look.round / 100.0;
    if look.ring > 0.0 {
        ui.painter().add(super::outline(av, round.into(), look.ring, bright.map(|c| c.lerp_to_gamma(Color32::WHITE, 0.3))));
    }
    let name = me.map(|u| crate::streamer::name(u).into_owned()).unwrap_or_default();
    crate::ui::paint_avatar_round(ui, av, round, me.map(|u| u.avatar_or_default(128)), &name);
    if let Some(frame) = me.and_then(|u| crate::ui::decoration_uri(u, true)) {
        egui::Image::new(frame).paint_at(ui, av.expand(8.0));
    }
    let left = av.right() + 20.0;
    if let Some(me) = me {
        crate::ui::paint_nameplate(ui, Rect::from_min_max(pos2(left - 10.0, rect.top() + 55.0), pos2(rect.right() - 12.0, rect.top() + 89.0)), 8.0, me, crate::ui::Plate::MemberList, false, true, None);
    }
    ui.painter().text(pos2(left, rect.top() + 72.0), Align2::LEFT_CENTER, &name, bold_font(20.0), Color32::WHITE);
    let customs: Vec<&model::CustomBadge> = look.custom.iter().filter(|b| b.on).collect();
    if worn.is_empty() && customs.is_empty() {
        ui.painter().text(pos2(left, rect.top() + 98.0), Align2::LEFT_CENTER, tr("Pick badges below to see them here."), FontId::proportional(13.0), Color32::from_white_alpha(190));
    }
    let across = ((rect.right() - 12.0 - left) / 28.0).max(1.0) as usize;
    for i in 0..(worn.len() + customs.len()).min(across * 2) {
        let at = pos2(left + 12.0 + 28.0 * (i % across) as f32, rect.top() + 100.0 + 26.0 * (i / across) as f32);
        let slot = Rect::from_center_size(at, vec2(24.0, 24.0));
        match worn.get(i) {
            Some(b) => crate::ui::paint_contained(ui, slot, egui::Image::new(b.icon)),
            None => paint_custom_badge(ui, slot, customs[i - worn.len()]),
        }
    }
}

/// One of your own badges, as a chip: its colour, with its emoji or picture.
pub(super) fn paint_custom_badge(ui: &Ui, rect: Rect, b: &model::CustomBadge) {
    let c = b.color;
    ui.painter().rect_filled(rect, 6.0, Color32::from_rgb(c[0], c[1], c[2]));
    let icon = b.icon.trim();
    if icon.starts_with("http") {
        crate::ui::paint_contained(ui, rect.shrink(3.0), egui::Image::new(icon.to_owned()));
    } else if let Some(uri) = crate::ui::emoji_image(None, Some(icon), false).filter(|_| !icon.is_empty()) {
        crate::ui::paint_contained(ui, rect.shrink(3.0), egui::Image::new(uri));
    } else if !icon.is_empty() {
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, icon, FontId::proportional(rect.width() * 0.6), Color32::WHITE);
    }
}

/// The most badges of your own you may make.
const CUSTOM_MAX: usize = 24;

/// The next free number for a new badge of your own.
fn next_custom_id(list: &[model::CustomBadge]) -> u64 {
    list.iter().map(|b| b.id).max().unwrap_or(0) + 1
}

/// Make, change, order and remove your own badges. True when one changed.
fn custom_badges_ui(ui: &mut Ui, t: &Theme, look: &mut ProfileLook) {
    subheading(ui, t, "Badges you make");
    note(ui, t, "Your own badges, worn on your card only — never real Discord badges. An icon is an emoji or a picture's link.");
    ui.add_space(6.0);
    let (mut remove, mut copy, mut up, mut down) = (None, None, None, None);
    let count = look.custom.len();
    for (i, b) in look.custom.iter_mut().enumerate() {
        Frame::none().fill(t.bg_hover).rounding(10.0).inner_margin(Margin::same(10.0)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.checkbox(&mut b.on, "").on_hover_text(tr("Wear it"));
                let (chip, _) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::hover());
                paint_custom_badge(ui, chip, b);
                ui.add(TextEdit::singleline(&mut b.name).hint_text(tr("Name")).char_limit(40).desired_width(150.0));
                if i > 0 && super::bio::up_button(ui, t) {
                    up = Some(i);
                }
                if i + 1 < count && icon_button(ui, t, icon::CHEVRON_DOWN, Size::Sm, "Move down").clicked() {
                    down = Some(i);
                }
                if icon_button(ui, t, icon::COPY, Size::Sm, "Duplicate").clicked() {
                    copy = Some(i);
                }
                if icon_button(ui, t, icon::DELETE, Size::Sm, "Delete").clicked() {
                    remove = Some(i);
                }
            });
            ui.add_space(6.0);
            ui.add(TextEdit::singleline(&mut b.icon).hint_text(tr("An emoji, or a picture's https link")).char_limit(400).desired_width(ui.available_width().min(320.0)));
            colour(ui, t, "Colour behind it", &mut b.color);
            ui.add(TextEdit::singleline(&mut b.tip).hint_text(tr("What it says when hovered (optional)")).char_limit(100).desired_width(ui.available_width().min(320.0)));
            ui.add(TextEdit::singleline(&mut b.link).hint_text(tr("A link to open when clicked (optional)")).char_limit(400).desired_width(ui.available_width().min(320.0)));
        });
        ui.add_space(8.0);
    }
    if let Some(i) = up {
        look.custom.swap(i, i - 1);
    } else if let Some(i) = down {
        look.custom.swap(i, i + 1);
    } else if let Some(i) = copy.filter(|_| look.custom.len() < CUSTOM_MAX) {
        let mut b = look.custom[i].clone();
        b.id = next_custom_id(&look.custom);
        look.custom.insert(i + 1, b);
    } else if let Some(i) = remove {
        look.custom.remove(i);
    }
    if look.custom.len() < CUSTOM_MAX {
        if Button::primary("Add a badge").size(Size::Sm).show(ui, t).clicked() {
            let id = next_custom_id(&look.custom);
            look.custom.push(model::CustomBadge { id, name: tr("My badge").to_owned(), ..Default::default() });
        }
    } else {
        note(ui, t, "That is as many badges of your own as a card holds.");
    }
}

fn profile_page(ui: &mut Ui, t: &Theme, look: &mut ProfileLook, next: Option<NextBadge>, yours: &[BadgeInfo]) -> bool {
    let before = look.clone();
    note(ui, t, "All of this is on your screen only: others see your profile as Discord has it.");
    switch(ui, t, "Profile cards of my own", "Off, cards look as Discord has them.", &mut look.on);
    if look.on {
        switch(ui, t, "Everybody's cards too", "Off, only yours.", &mut look.everyone);
        subheading(ui, t, "Colours of the card");
        if let Some(colors) = choice(ui, t, &CardColors::ALL, look.colors) {
            look.colors = colors;
        }
        ui.add_space(6.0);
        if look.colors == CardColors::Own {
            colour(ui, t, "First colour", &mut look.own[0]);
            colour(ui, t, "Second colour", &mut look.own[1]);
            let now = look.own;
            if let Some(p) = palettes(ui, t, &model::PALETTES, [[0; 3], now[0], now[1], [0; 3]]) {
                look.own = [p[1], p[2]];
            }
            ui.add_space(8.0);
        }
        subheading(ui, t, "Shape");
        amounts(
            ui,
            t,
            &mut [
                ("Strength of the colours", &mut look.strength, most::PERCENT, percent),
                ("Corners of the card", &mut look.corner, ProfileLook::CORNER, pixels),
                ("Roundness of the picture", &mut look.round, most::PERCENT, percent),
                ("Ring around the picture", &mut look.ring, ProfileLook::RING, pixels),
            ],
        );
        switch(ui, t, "Shapes fall in the card", "Those picked under Falling shapes, small and few.", &mut look.falling);
    }
    subheading(ui, t, "Next badge");
    match &next {
        Some(next) => {
            countdown(ui, t, next, t.accent);
            ui.add_space(6.0);
            let badge = &badges::ALL[next.index];
            let on = look.badges.contains(badge.id);
            if Button::secondary(if on { "Take it off" } else { "Try it now" }).size(Size::Sm).show(ui, t).clicked() {
                badges::toggle(&mut look.badges, badge);
            }
        }
        None => note(ui, t, "Discord gives no Nitro date for this account, or you already have the last badge."),
    }
    for b in yours.iter().filter(|b| b.id != 1) {
        let Some((now, from, to, help)) = b.progress.as_ref().filter(|_| b.next_tier.is_some() || !b.owned) else { continue };
        let tier = b.next_tier.as_deref().and_then(|k| b.tiers.iter().find(|t| t.key == k));
        let name = format!("{} {}", b.name, tier.map_or("", |t| t.name.as_str()));
        let text = if help.is_empty() { format!("{}: {now:.0} / {to:.0}", name.trim()) } else { format!("{}: {help}", name.trim()) };
        let icon = tier.and_then(|t| t.icon.clone()).or_else(|| b.icon.clone()).unwrap_or_default();
        bar(ui, t, &icon, &text, ((now - from) / (to - from).max(1.0)) as f32, t.accent);
    }
    switch(ui, t, "Say it on my card", "How long until your next Nitro badge.", &mut look.countdown);
    subheading(ui, t, "Badges");
    note(ui, t, "Try any of them on your card. Of each kind you wear one; only you see them.");
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        if Button::secondary("Wear All").size(Size::Sm).show(ui, t).clicked() {
            look.badges = badges::every();
        }
        if Button::secondary("Only my own").size(Size::Sm).enabled(!look.badges.is_empty()).show(ui, t).clicked() {
            look.badges.clear();
        }
    });
    for (kind, title) in Kind::ALL {
        subheading(ui, t, title);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            for b in badges::ALL.iter().filter(|b| b.kind == kind) {
                let on = look.badges.contains(b.id);
                let (rect, r) = ui.allocate_exact_size(vec2(108.0, 72.0), Sense::click());
                if !ui.is_rect_visible(rect) {
                    continue;
                }
                ui.painter().rect_filled(rect, 10.0, if on || r.hovered() { t.bg_selected } else { t.bg_hover });
                if on {
                    ui.painter().rect_stroke(rect, 10.0, Stroke::new(2.0_f32, t.accent));
                }
                crate::ui::paint_contained(ui, Rect::from_center_size(rect.center() - vec2(0.0, 11.0), vec2(34.0, 34.0)), egui::Image::new(b.icon));
                // ("Streaming: Star" stands under "Streaming" already.)
                let short = b.name.split(": ").last().unwrap_or(b.name);
                let mut job = egui::text::LayoutJob::simple_singleline(short.to_owned(), FontId::proportional(11.5), t.text_normal);
                job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width() - 8.0);
                let g = ui.painter().layout_job(job);
                ui.painter().galley(pos2(rect.center().x - g.size().x / 2.0, rect.bottom() - 18.0), g, t.text_normal);
                r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, on, b.name));
                if r.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(b.name).clicked() {
                    badges::toggle(&mut look.badges, b);
                }
            }
        });
    }
    ui.add_space(10.0);
    custom_badges_ui(ui, t, look);
    *look != before
}

/// A mention as it comes out, in a chat of two messages.
fn mention_preview(ui: &mut Ui, t: &Theme, m: &Mentions) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), PREVIEW), Sense::hover());
    let p = ui.painter_at(rect);
    p.add(side_panel(rect, 12.0, Part::Chat, t));
    let first = Rect::from_min_size(rect.min + vec2(0.0, 14.0), vec2(rect.width(), 50.0));
    p.circle_filled(first.left_center() + vec2(32.0, 0.0), 15.0, t.interactive_normal);
    p.text(first.left_top() + vec2(58.0, 13.0), Align2::LEFT_CENTER, "Ferris", medium(14.0), t.header_primary);
    p.text(first.left_top() + vec2(58.0, 33.0), Align2::LEFT_CENTER, tr("Everything behind this is bent and blurred."), FontId::proportional(15.0), t.text_normal);
    let row = Rect::from_min_size(rect.min + vec2(0.0, 78.0), vec2(rect.width(), 52.0));
    let of = |c: model::Rgb, a: f32| crate::style::rgba(c[0], c[1], c[2], (a * 2.55) as u8);
    let shown = if m.on { *m } else { Mentions { text: [169, 187, 255], chip: [t.accent.r(), t.accent.g(), t.accent.b()], strength: 24.0, round: 3.0, row: [240, 178, 50], row_strength: 10.0, on: false } };
    p.rect_filled(row, 0.0, of(shown.row, shown.row_strength));
    p.rect_filled(row.with_max_x(row.left() + 3.0), 0.0, rgb(shown.row));
    p.circle_filled(row.left_center() + vec2(32.0, 0.0), 15.0, t.accent);
    p.text(row.left_top() + vec2(58.0, 13.0), Align2::LEFT_CENTER, "Nova", medium(14.0), t.header_primary);
    let g = p.layout_no_wrap("@everyone".into(), medium(15.0), rgb(shown.text));
    let chip = Rect::from_min_size(row.left_top() + vec2(58.0, 24.0), g.size() + vec2(6.0, 0.0));
    p.rect_filled(chip, shown.round, of(shown.chip, shown.strength));
    p.galley(chip.min + vec2(3.0, 0.0), g, rgb(shown.text));
    p.text(chip.right_center() + vec2(6.0, 0.0), Align2::LEFT_CENTER, tr("Come and look at this!"), FontId::proportional(15.0), t.text_normal);
}

fn mentions_page(ui: &mut Ui, t: &Theme, m: &mut Mentions) -> bool {
    let before = *m;
    switch(ui, t, "Mentions in colours of my own", "Off, they follow the accent colour.", &mut m.on);
    subheading(ui, t, "Ready colours");
    if let Some([_, main, second, _]) = palettes(ui, t, &model::PALETTES, if m.on { [[0; 3], m.chip, m.row, [0; 3]] } else { [[0; 3]; 4] }) {
        *m = Mentions { on: true, chip: main, row: second, text: second.map(|c| c / 2 + 127), ..*m };
    }
    if m.on {
        subheading(ui, t, "The name");
        colour(ui, t, "Colour of the name", &mut m.text);
        colour(ui, t, "Colour behind the name", &mut m.chip);
        amounts(ui, t, &mut [("Strength behind the name", &mut m.strength, most::PERCENT, percent), ("Corners", &mut m.round, Mentions::ROUND, pixels)]);
        subheading(ui, t, "Messages that mention you");
        colour(ui, t, "Colour of the message", &mut m.row);
        amount(ui, t, "Strength of the message's colour", &mut m.row_strength, most::PERCENT, percent);
    }
    *m != before
}

impl ControlCentre {
    /// The look changed outside its window: it is worn and kept all the same.
    /// (`changed` alone is taken by the next frame before the window sees it.)
    pub(super) fn touched(&mut self) {
        (self.changed, self.unsaved) = (true, true);
    }

    /// The look as it is worn: with colours that change by themselves, as they
    /// are now.
    pub(super) fn shown(&self) -> Look {
        if self.step == 0 { self.look.clone() } else { self.look.turned(self.step as f32 / 100.0) }
    }

    /// The colours of a theme were put on, over the look `before`.
    pub(super) fn worn(&mut self, before: Look) {
        // (One after the other, all are undone at once.)
        let first = self.undo.take().filter(|(_, after)| *after == before).map_or(before, |(first, _)| first);
        self.undo = Some((first, self.look.clone()));
        self.changed = true;
    }

    /// The picture of the preset `name`, or its colours where it has none.
    fn picture(&mut self, ui: &Ui, t: &Theme, name: &str, look: &Look, rect: Rect) {
        let texture = self.pictures.entry(name.to_owned()).or_insert_with(|| {
            let picture = crate::net_images::decode_limited(&std::fs::read(picture_file(name)?).ok()?).ok()?.to_rgba8();
            let pixels = egui::ColorImage::from_rgba_unmultiplied([picture.width() as usize, picture.height() as usize], picture.as_raw());
            Some(ui.ctx().load_texture("glass-preset", pixels, egui::TextureOptions::LINEAR))
        });
        let p = ui.painter();
        p.rect_filled(rect, 10.0, t.bg_hover);
        match texture {
            Some(texture) => {
                // (As much of it as fits the place, from the middle.)
                let [w, h] = texture.size().map(|s| s as f32);
                let k = (rect.width() / rect.height()) / (w / h.max(1.0));
                let part = if k < 1.0 { vec2(k, 1.0) } else { vec2(1.0, 1.0 / k) };
                let uv = Rect::from_center_size(pos2(0.5, 0.5), part);
                p.add(egui::epaint::RectShape { fill: Color32::WHITE, fill_texture_id: texture.id(), uv, ..egui::epaint::RectShape::filled(rect, 10.0, Color32::WHITE) });
            }
            None => {
                for (i, c) in [look.tint, look.accent].into_iter().chain(look.background.colors).enumerate() {
                    p.circle_filled(rect.center() + vec2((i as f32 - 2.5) * 22.0, 0.0), 9.0, rgb(c));
                }
            }
        }
    }
}

impl RustCord {
    pub(crate) fn open_glass_control(&mut self, ctx: &egui::Context) {
        self.glass.open = true;
        self.close_settings(ctx);
        ctx.move_to_top(egui::LayerId::new(egui::Order::Middle, Id::new("glass_control")));
    }

    /// The same, on its page for calls.
    pub(crate) fn open_glass_calls(&mut self, ctx: &egui::Context) {
        self.glass.tab = Tab::Calls;
        self.open_glass_control(ctx);
    }

    /// And on its page for your profile.
    pub(crate) fn open_glass_profile(&mut self, ctx: &egui::Context) {
        self.glass.tab = Tab::Profile;
        self.open_glass_control(ctx);
    }

    /// Straight to the Profile Builder page (screenshot aid).
    pub(crate) fn open_glass_bio(&mut self, ctx: &egui::Context) {
        self.glass.tab = Tab::Bio;
        self.open_glass_control(ctx);
    }

    /// Pictures dropped while the Profile Studio is open: take the first one as
    /// "find images like this" (crop it into a profile and search for its like).
    /// True when the studio is the one that owns the drop.
    pub(crate) fn studio_take_drop(&mut self, ctx: &egui::Context, dropped: &[egui::DroppedFile]) -> bool {
        if !(self.glass.open && matches!(self.glass.tab, Tab::Studio)) {
            return false;
        }
        let is_image = |n: &str| {
            let n = n.to_ascii_lowercase();
            [".png", ".jpg", ".jpeg", ".webp", ".gif"].iter().any(|e| n.ends_with(e))
        };
        let bytes = dropped.iter().find_map(|f| match (&f.path, &f.bytes) {
            (Some(p), _) if is_image(&p.to_string_lossy()) => std::fs::read(p).ok(),
            (None, Some(b)) if is_image(&f.name) => Some(b.to_vec()),
            _ => None,
        });
        if let Some(bytes) = bytes {
            match self.glass.studio.take_mine(ctx, bytes) {
                Ok(jobs) => self.studio_send(jobs),
                Err(e) => self.glass.studio.errors.push(tr(&e).into()),
            }
        }
        true
    }

    /// The control centre, while it's open.
    pub(crate) fn glass_control_ui(&mut self, ctx: &egui::Context) {
        if !self.glass.open {
            self.glass.pictures.clear();
            return;
        }
        if self.glass.bio.full {
            return self.glass_bio_full(ctx);
        }
        if self.glass_saves(ctx) {
            return;
        }
        let language = if self.glass.language.is_empty() { crate::i18n::locale().to_owned() } else { self.glass.language.clone() };
        crate::i18n::within(&language, || self.glass_window(ctx, &language));
    }

    fn glass_window(&mut self, ctx: &egui::Context, language: &str) {
        let Some((index, on)) = self.glass_index().map(|i| (i, self.rencord.entries()[i].on())) else { return };
        let t = self.theme.clone();
        let screen = ctx.screen_rect();
        let size = SIZE.min(screen.size() - vec2(32.0, 64.0));
        let mut close = !ctx.memory(|m| m.any_popup_open() || m.focused().is_some()) && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape));
        let mut master = on;
        let frame = Frame::none().fill(t.surface_high).rounding(14.0).stroke(Stroke::new(1.0_f32, t.border_subtle)).shadow(crate::style::POPOUT_SHADOW);
        egui::Window::new("glass_control").id(Id::new("glass_control")).title_bar(false).resizable(false).fixed_size(size).default_pos(screen.center() - size / 2.0).constrain_to(screen.shrink(4.0)).frame(frame).show(ctx, |ui| {
            let (area, _) = ui.allocate_exact_size(size, Sense::hover());
            let head = area.with_max_y(area.top() + 56.0);
            ui.painter().text(head.left_center() + vec2(20.0, 0.0), Align2::LEFT_CENTER, "LiquidGlass", bold_font(19.0), t.header_primary);
            let x = Rect::from_center_size(pos2(head.right() - 28.0, head.center().y), vec2(28.0, 28.0));
            close |= icon_button(&mut ui.new_child(UiBuilder::new().max_rect(x)), &t, icon::CLOSE, Size::Sm, "Close").clicked();
            let s = Rect::from_center_size(pos2(x.left() - 36.0, head.center().y), vec2(40.0, 24.0));
            crate::ui::toggle_switch(&mut ui.new_child(UiBuilder::new().max_rect(s)), &mut master, &t);
            ui.painter().text(s.left_center() - vec2(10.0, 0.0), Align2::RIGHT_CENTER, tr(if master { "On" } else { "Off" }), medium(14.0), t.header_secondary);

            // The search, the pages, and the language.
            let nav = Rect::from_min_max(pos2(area.left() + 12.0, head.bottom()), pos2(area.left() + NAV, area.bottom() - 12.0));
            let field = nav.with_max_y(nav.top() + 32.0);
            ui.put(field, TextEdit::singleline(&mut self.glass.search).id(Id::new("glass_search")).hint_text(tr("Search the settings")).char_limit(40).margin(vec2(10.0, 7.0)));
            let list = Rect::from_min_max(pos2(nav.left(), field.bottom() + 8.0), pos2(nav.right(), nav.bottom() - 36.0));
            let mut go = None;
            crate::ui::scroll::vertical().id_salt("glass_nav").max_height(list.height()).auto_shrink([false, false]).show(&mut ui.new_child(UiBuilder::new().max_rect(list)), |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.set_width(list.width());
                let typed = self.glass.search.trim().to_lowercase();
                if typed.is_empty() {
                    for (group, pages) in Tab::ALL {
                        let (row, _) = ui.allocate_exact_size(vec2(list.width() - 8.0, 26.0), Sense::hover());
                        ui.painter().text(row.left_bottom() + vec2(8.0, -5.0), Align2::LEFT_BOTTOM, tr(group), medium(11.5), t.text_muted);
                        for (tab, name, glyph) in pages {
                            if nav_row(ui, &t, list.width() - 8.0, Some(glyph), tr(name), None, self.glass.tab == *tab) {
                                go = Some((*tab, None));
                            }
                        }
                    }
                } else {
                    let hits: Vec<_> = search(&typed).collect();
                    if hits.is_empty() {
                        note(ui, &t, "Nothing is called that.");
                    }
                    for (label, tab) in hits {
                        if nav_row(ui, &t, list.width() - 8.0, None, tr(label), Some(tr(tab.name())), false) {
                            go = Some((tab, Some(label)));
                        }
                    }
                }
            });
            if let Some((tab, label)) = go {
                self.glass.tab = tab;
                self.glass.reset_asked = false;
                if let Some(label) = label {
                    let now = ui.input(|i| i.time);
                    ui.data_mut(|d| d.insert_temp::<Sought>(sought(), (label, now, 0)));
                }
            }
            let row = Rect::from_min_max(pos2(nav.left() + 4.0, nav.bottom() - 28.0), nav.max);
            if let Some(l) = choice(&mut ui.new_child(UiBuilder::new().max_rect(row)), &t, &[("ar", "العربية"), ("en-US", "English")], language) {
                self.rencord.set_setting(index, model::LANGUAGE, SettingValue::Text(l.to_owned()));
            }

            let page = Rect::from_min_max(pos2(nav.right() + 16.0, head.bottom()), area.max - vec2(16.0, 12.0));
            let mut ui = ui.new_child(UiBuilder::new().max_rect(page));
            if super::active() {
                match self.glass.tab {
                    Tab::Profile => card_preview(&mut ui, &t, &self.glass.look.profile, self.store.me.as_ref(), self.my_palette()),
                    Tab::Mentions => mention_preview(&mut ui, &t, &self.glass.look.mentions),
                    // (These need the room, and set nothing of the look.)
                    Tab::Bio => self.glass_bio_stage(&mut ui, &t),
                    Tab::Studio | Tab::Sound | Tab::Updates => {}
                    _ => preview(&mut ui, &t, &self.glass.look),
                }
            } else {
                let why = if !super::gpu::usable() {
                    "LiquidGlass needs RustCord to draw with OpenGL 3.1 or newer. On Windows it does from the next start, once LiquidGlass is on."
                } else if self.rencord.paused() {
                    "Safe Mode is on: LiquidGlass comes back when RustCord restarts."
                } else {
                    "LiquidGlass is off. Turn it on above: everything set here then shows right away, in all of RustCord."
                };
                note(&mut ui, &t, why);
                if cfg!(windows) && on && !super::gpu::usable() && Button::primary("Restart RustCord").size(Size::Sm).show(&mut ui, &t).clicked() {
                    self.restart(ctx);
                }
            }
            if !matches!(self.glass.tab, Tab::Studio | Tab::Sound | Tab::Updates) && (self.glass.tab != Tab::Bio || self.glass.bio.at_order()) {
                ui.add_space(8.0);
                self.glass_page_reset(&mut ui, &t);
                ui.add_space(4.0);
            }
            let height = ui.available_height();
            crate::ui::scroll::vertical().id_salt(("glass_page", self.glass.tab as u8, if self.glass.tab == Tab::Bio { self.glass.bio.page_number() } else { 0 })).max_height(height).auto_shrink([false, false]).show(&mut ui, |ui| {
                Frame::none().inner_margin(Margin { left: 0.0, right: 12.0, top: 0.0, bottom: 16.0 }).show(ui, |ui| self.glass_page(ui, &t));
            });
        });
        if master != on {
            self.switch_plugin(index, master);
        }
        if self.glass.changed {
            self.glass.unsaved = true;
            ctx.request_repaint();
        }
        // (A slider changes the look on every frame of a drag.)
        if self.glass.unsaved && (close || !ctx.input(|i| i.pointer.any_down())) {
            self.glass.unsaved = false;
            self.glass.saved_look = self.glass.look.to_json();
            self.rencord.set_setting(index, model::LOOK, SettingValue::Text(self.glass.saved_look.clone()));
        }
        if close {
            self.glass.open = false;
        }
    }

    /// "Reset This Page", then its undo, for as long as nothing else changes.
    fn glass_page_reset(&mut self, ui: &mut Ui, t: &Theme) {
        if self.glass.undo.as_ref().is_some_and(|(_, after)| *after != self.glass.look) {
            self.glass.undo = None;
        }
        let mut back = self.glass.look.clone();
        reset_page(&mut back, self.glass.tab, self.glass.part.unwrap_or(Part::Chat));
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let room = self.glass.presets.len() < MAX_PRESETS;
            if Button::primary("Save").size(Size::Sm).enabled(room && super::active()).show(ui, t).on_hover_text(tr("Keeps everything you set, with a picture of it")).clicked() {
                let name = (1..).map(|n| trf("My look {n}", &[("n", &n)]).replace('\u{202b}', "")).find(|n| !self.glass.presets.contains_key(n)).unwrap_or_default();
                self.glass.saving = Some(Saving { name, since: ui.input(|i| i.time), asked: false });
            }
            if Button::secondary("Reset This Page").size(Size::Sm).enabled(back != self.glass.look).show(ui, t).clicked() {
                self.glass.undo = Some((self.glass.look.clone(), back.clone()));
                self.glass.look = back;
                self.glass.changed = true;
            }
            if self.glass.undo.is_some() && Button::secondary("Undo").size(Size::Sm).show(ui, t).clicked() {
                if let Some((before, _)) = self.glass.undo.take() {
                    self.glass.look = before;
                    self.glass.changed = true;
                }
            }
        });
    }

    /// Colours out of your avatar, once it has loaded.
    fn my_palette(&self) -> Option<[model::Rgb; 4]> {
        self.picture_colors(self.store.me_id()?)
    }

    fn glass_page(&mut self, ui: &mut Ui, t: &Theme) {
        let people = if self.glass.tab == Tab::Calls { self.voice.as_ref().map(|v| self.call_people(v.channel)).unwrap_or_default() } else { Vec::new() };
        let me = self.store.me.clone();
        let picture = self.my_palette();
        let next = self.next_nitro_badge();
        let others = me.as_ref().filter(|_| self.glass.tab == Tab::Profile).and_then(|m| self.badges_of(m.id)).unwrap_or_default();
        let look = &mut self.glass.look;
        let before = look.clone();
        let mut changed = false;
        match self.glass.tab {
            Tab::Overview => {
                subheading(ui, t, "Features");
                changed |= switch(ui, t, "Reflections", "Light along the edges and the sky on the upper part of the glass.", &mut look.reflections);
                changed |= switch(ui, t, "Refraction", "The edges bend what lies behind them, like a lens.", &mut look.refracts);
                changed |= switch(ui, t, "Glow", "A soft light around what floats.", &mut look.glows);
                changed |= switch(ui, t, "Shadows", "Depth under menus, dialogs and cards.", &mut look.shadows);
                changed |= switch(ui, t, "Light follows the pointer", "Edges light up as the pointer comes near.", &mut look.follow_pointer);
                changed |= switch(ui, t, "Moving light", "The background drifts, and now and then a gleam crosses the glass.", &mut look.ambient);
                subheading(ui, t, "Start again");
                note(ui, t, "Puts every setting back to how LiquidGlass comes. Your saved presets stay.");
                ui.add_space(6.0);
                if self.glass.reset_asked {
                    ui.horizontal(|ui| {
                        if Button::critical("Reset Everything").size(Size::Sm).show(ui, t).clicked() {
                            *look = Look::default();
                            changed = true;
                            self.glass.reset_asked = false;
                        }
                        if Button::secondary("Cancel").size(Size::Sm).show(ui, t).clicked() {
                            self.glass.reset_asked = false;
                        }
                    });
                } else if Button::secondary("Reset to Default…").size(Size::Sm).show(ui, t).clicked() {
                    self.glass.reset_asked = true;
                }
            }
            Tab::Glass => {
                subheading(ui, t, "How clear");
                note(ui, t, "Sets everything below in one go; the colours stay.");
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    for f in &FINISHES {
                        let mut with = look.clone();
                        with.finish(f);
                        let button = if with == *look { Button::primary(f.name) } else { Button::secondary(f.name) };
                        if button.size(Size::Sm).show(ui, t).clicked() {
                            *look = with;
                            changed = true;
                        }
                    }
                });
                subheading(ui, t, "Fine tuning");
                changed |= colour(ui, t, "Tint", &mut look.tint);
                changed |= amounts(
                    ui,
                    t,
                    &mut [
                        ("Tint strength (100% is solid)", &mut look.opacity, most::PERCENT, percent),
                        ("Blur", &mut look.blur, most::BLUR, pixels),
                        ("Brightness", &mut look.brightness, most::BRIGHTNESS, percent),
                        ("Saturation", &mut look.saturation, most::SATURATION, percent),
                        ("Corner radius", &mut look.radius, most::RADIUS, percent),
                        ("Shadow", &mut look.shadow, most::PERCENT, percent),
                        ("Thickness", &mut look.thickness, most::PERCENT, percent),
                        ("Gloss", &mut look.gloss, most::PERCENT, percent),
                    ],
                );
                subheading(ui, t, "Gradient");
                note(ui, t, "A second tint that grows across each surface.");
                changed |= colour(ui, t, "Second tint", &mut look.tint2);
                changed |= amounts(ui, t, &mut [("Gradient strength", &mut look.gradient, most::PERCENT, percent), ("Gradient angle", &mut look.gradient_angle, most::DEGREES, degrees)]);
            }
            Tab::Light => {
                changed |= amounts(
                    ui,
                    t,
                    &mut [
                        ("Reflection", &mut look.reflection, most::PERCENT, percent),
                        ("Light comes from", &mut look.light, most::DEGREES, degrees),
                        ("Refraction", &mut look.refraction, most::PERCENT, percent),
                        ("Colour fringes", &mut look.dispersion, most::PERCENT, percent),
                        ("Bright edge", &mut look.border, most::PERCENT, percent),
                        ("Rainbow edges", &mut look.rainbow, most::PERCENT, percent),
                    ],
                );
                subheading(ui, t, "Glow");
                changed |= colour(ui, t, "Glow colour", &mut look.glow_color);
                changed |= amounts(ui, t, &mut [("Glow strength", &mut look.glow, most::PERCENT, percent), ("Glow size", &mut look.glow_size, most::GLOW_SIZE, pixels)]);
            }
            Tab::Colours => {
                everything(ui, t, look, picture);
                subheading(ui, t, "Interface");
                changed |= colour(ui, t, "Accent (buttons, switches, links to act on)", &mut look.accent);
                changed |= colour(ui, t, "Text", &mut look.text);
                changed |= amount(ui, t, "Colours that change by themselves", &mut look.cycle, most::PERCENT, |v| if v < 1.0 { tr("Off").to_owned() } else { percent(v) });
                subheading(ui, t, "Behind the glass");
                changed |= background(ui, t, &mut look.background, &Scene::ALL);
                if look.background.scene == Scene::Picture {
                    self.background_ui(ui, t);
                }
            }
            Tab::Shapes => {
                let mut error = None;
                subheading(ui, t, "Match your colours");
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                    moods(ui, t, look.background.colors[1], 4);
                });
                ui.add_space(10.0);
                changed |= shapes_ui(ui, t, &mut look.falling, &mut error);
                if let Some(e) = error {
                    self.toast(e, true);
                }
            }
            Tab::Parts => {
                note(ui, t, "Each part follows the whole look until you give it values of its own. A dot marks those that have some.");
                ui.add_space(8.0);
                let part = self.glass.part.unwrap_or(Part::Chat);
                if let Some(p) = part_pictures(ui, t, look, part) {
                    self.glass.part = Some(p);
                    // (What it has of its own is under the pictures.)
                    let now = ui.input(|i| i.time);
                    ui.data_mut(|d| d.insert_temp::<Sought>(sought(), (p.name(), now, 0)));
                }
                subheading(ui, t, part.name());
                changed |= part_ui(ui, t, look, part);
            }
            Tab::Motion => {
                changed |= amount(ui, t, "Animation speed (0% stands still)", &mut look.speed, most::SPEED, percent);
                ui.add_space(6.0);
                changed |= switch(ui, t, "Magnetic buttons", "Buttons lean toward the pointer and spring back.", &mut look.magnetic);
                changed |= switch(ui, t, "Flowing highlight", "The highlight under the pointer glides from one row to the next.", &mut look.morph);
                changed |= switch(ui, t, "Page transitions", "Channels and settings pages rise into place.", &mut look.pages);
                changed |= switch(ui, t, "Floating panel", "Your panel hovers very slightly. Keeps RustCord drawing 30 times a second while its window is active.", &mut look.floating);
                ui.add_space(6.0);
                note(ui, t, "Menus and dialogs open and close on springs at the speed above. Reduced Motion and \"Open and close animations\" (Settings → Accessibility) switch motion off here too.");
            }
            Tab::Calls => {
                changed |= words_ui(ui, t, &mut look.speaks_words);
                subheading(ui, t, "Colour of people's tiles");
                if let Some(tiles) = choice(ui, t, &Tiles::ALL, look.tiles) {
                    look.tiles = tiles;
                    changed = true;
                }
                ui.add_space(6.0);
                match look.tiles {
                    Tiles::Theirs => {}
                    Tiles::One => changed |= colour(ui, t, "Colour of every tile", &mut look.tile_colors[0]),
                    Tiles::Four => {
                        if let Some(colors) = palettes(ui, t, &model::PALETTES, look.tile_colors) {
                            look.tile_colors = colors;
                            changed = true;
                        }
                        ui.columns(2, |columns| {
                            for (i, label) in ["First tile colour", "Second tile colour", "Third tile colour", "Fourth tile colour"].into_iter().enumerate() {
                                changed |= colour(&mut columns[i % 2], t, label, &mut look.tile_colors[i]);
                            }
                        });
                    }
                }
                changed |= amount(ui, t, "Strength of the tiles' colour (less is clearer)", &mut look.tile_strength, most::PERCENT, percent);
                subheading(ui, t, "In this call");
                if people.is_empty() {
                    note(ui, t, "While you are in a call, everybody in it can get a colour of their own here. Only you see it.");
                }
                for (id, name, theirs) in &people {
                    ui.push_id(id, |ui| {
                        ui.horizontal(|ui| {
                            let was = super::tile_color(*id, *theirs);
                            let mut c = [was.r(), was.g(), was.b()];
                            if colour(ui, t, name, &mut c) {
                                look.people.insert(*id, c);
                                changed = true;
                            }
                            if look.people.contains_key(id) && icon_button(ui, t, icon::X_SMALL, Size::Sm, "Back to the usual colour").clicked() {
                                look.people.remove(id);
                                changed = true;
                            }
                        });
                    });
                }
                subheading(ui, t, "Speaking");
                note(ui, t, "How people who talk stand out, everywhere in RustCord.");
                ui.add_space(6.0);
                if let Some(speaks) = effects(ui, t, look) {
                    look.speaks = speaks;
                    changed = true;
                }
                ui.add_space(6.0);
                if look.speaks != Speaks::Nothing {
                    changed |= colour(ui, t, "Colour of talking and of the call", &mut look.speaking);
                }
                if look.speaks == Speaks::Shapes || look.speaks.effect().is_some() {
                    changed |= amounts(ui, t, &mut [("Size of the effect", &mut look.speaks_size, 200.0, percent), ("Speed of the effect", &mut look.speaks_speed, most::SPEED, percent)]);
                }
                if look.speaks == Speaks::Shapes {
                    note(ui, t, "The shapes that fly around who talks. Your own pictures are added under Falling shapes.");
                    ui.add_space(6.0);
                    if let Some(dance) = choice(ui, t, &Dance::ALL, look.speaks_dance) {
                        look.speaks_dance = dance;
                        changed = true;
                    }
                    ui.add_space(8.0);
                    changed |= chips(ui, t, &mut look.speaks_with, None, look.falling.style, false);
                }
                subheading(ui, t, "Emoji around who talks");
                if sticker_chips(ui, t, &mut look.speaks_stickers) {
                    look.speaks = Speaks::Shapes;
                    changed = true;
                }
                subheading(ui, t, "Background");
                changed |= switch(ui, t, "Call background", "A background of its own behind calls, instead of black.", &mut look.call_scene);
                if look.call_scene {
                    ui.add_space(8.0);
                    changed |= background(ui, t, &mut look.calls, &Scene::ALL[..Scene::ALL.len() - 1]);
                }
                subheading(ui, t, "Glass in calls");
                changed |= part_ui(ui, t, look, Part::Calls);
            }
            Tab::Sound => return self.glass_sound_ui(ui, t),
            Tab::Studio => return self.studio_ui(ui, t),
            Tab::Bio => return self.glass_bio_ui(ui, t),
            Tab::Updates => return self.glass_updates_ui(ui, t),
            Tab::Profile => {
                let (put_on, wants) = super::effects::page(ui, t, &mut look.profile.effects, &self.shop, me.as_ref());
                changed |= put_on;
                changed |= profile_page(ui, t, &mut look.profile, next, &others);
                if wants && !std::mem::replace(&mut self.glass.asked_shop, true) {
                    self.shop = None;
                    self.backend.send(crate::backend::Command::FetchShop);
                }
            }
            Tab::Mentions => changed |= mentions_page(ui, t, &mut look.mentions),
            Tab::Presets => return self.glass_presets_ui(ui, t),
            Tab::Themes => return self.glass_themes_ui(ui, t),
            Tab::Performance => {
                subheading(ui, t, "Detail behind the glass");
                note(ui, t, "How finely the picture behind the glass is kept before it is blurred. Finest matters only with little blur; Lightest needs a sixteenth of its memory.");
                ui.add_space(6.0);
                if let Some(detail) = choice(ui, t, &Detail::ALL, look.detail) {
                    look.detail = detail;
                    changed = true;
                }
                subheading(ui, t, "Smoothness of falling shapes");
                note(ui, t, "How often they are drawn. More looks smoother, and works the graphics card more.");
                ui.add_space(6.0);
                if let Some(frames) = choice(ui, t, &Frames::ALL, look.frames) {
                    look.frames = frames;
                    changed = true;
                }
                ui.add_space(10.0);
                changed |= switch(ui, t, "Pointer light at full frame rate", "Off, light that moves is drawn 30 times a second without RustCord working out its interface again.", &mut look.smooth);
                changed |= switch(ui, t, "Moving light", "Off, nothing is drawn while nothing happens.", &mut look.ambient);
                changed |= switch(ui, t, "Keep moving behind other windows", "Off, light and shapes stand still while another window is the active one.", &mut look.away);
            }
        }
        self.glass.changed |= changed;
        if let Some(ask) = asked(ui) {
            dress(&mut self.glass.look, ask);
            self.glass.worn(before);
        }
    }

    /// ALFADHI's echo and amplifier, and FakeDeafen.
    fn glass_sound_ui(&mut self, ui: &mut Ui, t: &Theme) {
        let plugin = |s: &mut Self, ui: &mut Ui, id: &str, title: &str, desc: &str| {
            let Some(i) = s.rencord.entries().iter().position(|e| e.meta.id == id) else { return false };
            let mut on = s.rencord.entries()[i].on();
            if switch(ui, t, title, desc, &mut on) {
                s.switch_plugin(i, on);
            }
            on
        };
        subheading(ui, t, "Echo and amplifier (ALFADHI)");
        if plugin(self, ui, rencord::plugins::alfadhi::ID, "Echo and amplifier for my microphone", "Adds a silver microphone button beside the usual one.") {
            ui.add_space(8.0);
            Frame::none().fill(t.bg_hover).rounding(10.0).inner_margin(Margin::same(14.0)).show(ui, |ui| self.alfadhi_page(ui, t));
            ui.add_space(8.0);
            level_meter(ui, t, self.voice.as_ref().is_some_and(|v| v.connected));
            note(ui, t, "Why not 100 dB: a program can't set decibels in a room. A call carries at most 0 dBFS (its loudest possible sound), and how loud that is depends on the other person's speakers and their volume. At 1000% your voice is lifted by 20 dB towards that limit, and held 1 dB under it so that it stays clear and hurts nobody's ears.");
        }
        subheading(ui, t, "Deafen");
        plugin(self, ui, rencord::plugins::fake_deafen::ID, "Fake Deafen button", "A button beside \"Voice Connected\": others see you deafened and your microphone is muted, while you still hear them. Discord has no such state, so use it with people who take it as a joke.");
    }

    fn glass_set_presets(&mut self, presets: Presets) {
        if presets == self.glass.presets {
            return;
        }
        if let (Ok(json), Some(i)) = (serde_json::to_string(&presets), self.glass_index()) {
            self.rencord.set_setting(i, model::PRESETS, SettingValue::Text(json));
            self.glass.presets = presets;
        }
    }

    /// While a preset is being saved: the window as it is, without the
    /// control centre, becomes its picture. True as long as that takes.
    fn glass_saves(&mut self, ctx: &egui::Context) -> bool {
        let Some(saving) = &mut self.glass.saving else { return false };
        let shot = ctx.input(|i| i.events.iter().find_map(|e| if let egui::Event::Screenshot { image, .. } = e { Some(image.clone()) } else { None })).filter(|_| saving.asked);
        let waited = ctx.input(|i| i.time) - saving.since;
        ctx.request_repaint();
        // (Once what closes with it has faded; and no picture is no reason to lose the rest.)
        if shot.is_none() && waited < 3.0 {
            if waited > 0.35 && !saving.asked {
                saving.asked = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
            }
            return true;
        }
        let Some(Saving { name, .. }) = self.glass.saving.take() else { return false };
        if let Some(shot) = shot {
            keep_shot(&name, &shot);
        }
        self.glass.pictures.remove(&name);
        let mut presets = self.glass.presets.clone();
        presets.insert(name.clone(), self.glass.look.clone());
        self.glass_set_presets(presets);
        self.glass.saved = Some((name.clone(), name));
        self.glass.tab = Tab::Presets;
        false
    }

    /// What was just saved: its picture, big, and a name for it.
    fn glass_saved_ui(&mut self, ui: &mut Ui, t: &Theme, presets: &mut Presets) {
        let Some((name, mut typed)) = self.glass.saved.clone() else { return };
        let Some(look) = presets.get(&name).cloned() else {
            self.glass.saved = None;
            return;
        };
        subheading(ui, t, "Saved");
        let width = ui.available_width().min(400.0);
        let (rect, _) = ui.allocate_exact_size(vec2(width, width * 0.625), Sense::hover());
        self.glass.picture(ui, t, &name, &look, rect);
        ui.add_space(8.0);
        let mut done = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.add(TextEdit::singleline(&mut typed).desired_width(230.0).char_limit(MAX_NAME).margin(vec2(8.0, 7.0)));
            let to = typed.trim().to_owned();
            let free = !to.is_empty() && !presets.contains_key(&to);
            if Button::primary("Rename").size(Size::Sm).enabled(free).show(ui, t).clicked() {
                presets.remove(&name);
                presets.insert(to.clone(), look);
                if let (Some(a), Some(b)) = (picture_file(&name), picture_file(&to)) {
                    let _ = std::fs::rename(a, b);
                }
                self.glass.pictures.clear();
                done = true;
            }
            done |= Button::secondary("Done").size(Size::Sm).show(ui, t).clicked();
        });
        self.glass.saved = (!done).then_some((name, typed));
    }

    /// Keeps a theme that was just downloaded as a file of RustCord's own, so
    /// that it stays when its site goes.
    pub(crate) fn glass_keeps_theme(&mut self, link: &str) {
        if self.glass.fetching.take().is_none() {
            return;
        }
        match crate::theme_files::keep(&self.theme_css, link) {
            Ok(path) => {
                self.rencord.theme.source = Some(path.to_string_lossy().into_owned());
                self.rencord.save();
                self.glass.link.clear();
            }
            Err(e) => log::warn!("liquid glass: the theme wasn't kept: {e}"),
        }
        self.glass.themes = None;
        self.theme_extra.local = None;
    }

    /// The theme before it stays.
    pub(crate) fn glass_theme_failed(&mut self) {
        self.glass.wear_later = false;
        if let Some(before) = self.glass.fetching.take() {
            self.rencord.theme.source = before;
            self.rencord.save();
        }
    }

    fn glass_themes_ui(&mut self, ui: &mut Ui, t: &Theme) {
        subheading(ui, t, "Download theme");
        note(ui, t, "Paste the link of a BetterDiscord or Vencord theme: its page or its .css file, from any site. Its colours and picture go onto the glass; its layout can't, RustCord draws its own.");
        ui.add_space(8.0);
        let busy = self.glass.fetching.is_some();
        let mut load = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let field = ui.add(TextEdit::singleline(&mut self.glass.link).hint_text("https://betterdiscord.app/theme/…").desired_width((ui.available_width() - 150.0).max(120.0)).margin(vec2(8.0, 7.0)));
            let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            // (A link that was pasted needs no press.)
            let enter = enter || super::studio::pasted(ui, &field) && self.glass.link.trim().starts_with("https://");
            let ready = !busy && !self.glass.link.trim().is_empty();
            if (Button::primary(if busy { "Downloading…" } else { "Download" }).size(Size::Sm).enabled(ready).show(ui, t).clicked() || enter) && ready {
                load = Some(self.glass.link.trim().to_owned());
            }
        });
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            if Button::secondary("Open a Theme File…").size(Size::Sm).show(ui, t).clicked() {
                if let Some(path) = rfd::FileDialog::new().set_title(tr("Open a Theme File…")).add_filter(tr("Themes"), &["css"]).pick_file() {
                    self.add_theme_file(&path);
                    self.glass.themes = None;
                }
            }
            if Button::secondary("Find Themes").size(Size::Sm).show(ui, t).clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab("https://betterdiscord.app/themes"));
            }
            if self.rencord.theme.source.is_some() && Button::secondary("Stop Using the Theme").size(Size::Sm).show(ui, t).clicked() {
                self.clear_theme();
            }
        });
        if !self.theme_status.is_empty() {
            ui.add_space(6.0);
            note(ui, t, &self.theme_status);
        }
        if let Some(e) = &self.theme_extra.wallpaper_error {
            note(ui, t, &trf("Couldn't load the theme's wallpaper: {e}", &[("e", e)]));
        }

        subheading(ui, t, "Your themes");
        let themes = self.glass.themes.take().unwrap_or_else(crate::theme_files::list);
        if themes.is_empty() {
            note(ui, t, "Themes you download stay here, also when their site is gone.");
        }
        let mut gone = false;
        for theme in &themes {
            let path = theme.path.to_string_lossy();
            let on = self.rencord.theme.source.as_deref() == Some(path.as_ref());
            ui.horizontal(|ui| {
                ui.set_height(38.0);
                ui.spacing_mut().item_spacing.x = 8.0;
                if Button::secondary(if on { "Use Again" } else { "Use" }).size(Size::Sm).show(ui, t).clicked() {
                    load = Some(path.to_string());
                }
                if icon_button(ui, t, icon::X_SMALL, Size::Sm, "Delete").clicked() && std::fs::remove_file(&theme.path).is_ok() {
                    gone = true;
                    if on {
                        self.clear_theme();
                    }
                }
                let by = theme.meta.author.as_ref().map(|a| trf("by {authors}", &[("authors", a)])).unwrap_or_default();
                ui.add(egui::Label::new(RichText::new(theme.name()).font(medium(14.5)).color(if on { t.accent } else { t.header_primary })).truncate());
                ui.add(egui::Label::new(RichText::new(by).size(12.5).color(t.text_muted)).truncate());
            });
        }
        self.glass.themes = (!gone).then_some(themes);
        if let Some(source) = load {
            let before = self.rencord.theme.source.clone();
            self.load_theme_source(source);
            // (Only a link's theme is on its way; a file's is here.)
            if self.glass.wear_later && self.rencord.theme.source.as_deref().is_some_and(|s| s.starts_with("https://")) {
                self.glass.fetching = Some(before);
            }
        }
    }

    fn glass_presets_ui(&mut self, ui: &mut Ui, t: &Theme) {
        let mut picked: Option<Look> = None;
        let mut presets = self.glass.presets.clone();
        self.glass_saved_ui(ui, t, &mut presets);

        subheading(ui, t, "Yours");
        if presets.is_empty() {
            note(ui, t, "Press Save above, on any page: everything you set is kept here, with a picture of it.");
        }
        let (mut removed, mut again) = (None, None);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(12.0, 14.0);
            for (name, look) in &presets {
                let (whole, _) = ui.allocate_exact_size(vec2(184.0, 158.0), Sense::hover());
                let picture = Rect::from_min_size(whole.min, vec2(184.0, 115.0));
                let r = ui.interact(picture, ui.id().with(("glass_preset", name)), Sense::click());
                self.glass.picture(ui, t, name, look, picture);
                if same(look, &self.glass.look) || r.hovered() {
                    ui.painter().rect_stroke(picture, 10.0, Stroke::new(2.0_f32, if r.hovered() { t.header_primary } else { t.accent }));
                }
                r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, name));
                if r.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tr("Use")).clicked() {
                    picked = Some(look.clone());
                }
                let row = Rect::from_min_max(picture.left_bottom() + vec2(0.0, 6.0), whole.max);
                let mut ui = ui.new_child(UiBuilder::new().max_rect(row).layout(egui::Layout::right_to_left(egui::Align::Center)));
                ui.spacing_mut().item_spacing.x = 4.0;
                if icon_button(&mut ui, t, icon::X_SMALL, Size::Sm, "Delete").clicked() {
                    removed = Some(name.clone());
                }
                if icon_button(&mut ui, t, icon::SAVE_MEDIA, Size::Sm, "Save the look of now under this name").clicked() {
                    again = Some(name.clone());
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.add(egui::Label::new(RichText::new(name.as_str()).font(medium(14.0)).color(t.header_primary)).truncate());
                });
            }
        });
        if let Some(name) = removed {
            presets.remove(&name);
            self.glass.pictures.remove(&name);
            if let Some(file) = picture_file(&name) {
                let _ = std::fs::remove_file(file);
            }
        }
        if let Some(name) = again {
            self.glass.saving = Some(Saving { name, since: ui.input(|i| i.time), asked: false });
        }
        subheading(ui, t, "Built in");
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
            for (name, look) in &model::built_in() {
                if preset_card(ui, t, tr(name), look, same(look, &self.glass.look)).clicked() {
                    picked = Some(look.clone());
                }
            }
        });
        self.glass_set_presets(presets);

        subheading(ui, t, "Share");
        note(ui, t, "The look as one line of text to send to somebody, or as a file.");
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            if Button::secondary("Copy Look").size(Size::Sm).show(ui, t).clicked() {
                ui.ctx().copy_text(self.glass.look.to_text());
                self.toast_success(tr("Copied. Paste it into a message."));
            }
            if Button::secondary("Paste Look").size(Size::Sm).show(ui, t).clicked() {
                picked = self.glass_look_from(crate::clipboard::read_text());
            }
            if Button::secondary("Save to a File…").size(Size::Sm).show(ui, t).clicked() {
                if let Some(path) = rfd::FileDialog::new().set_title(tr("Save to a File…")).set_file_name("look.rustcord-glass").save_file() {
                    match std::fs::write(&path, self.glass.look.to_text()) {
                        Ok(()) => self.toast_success(tr("Saved.")),
                        Err(e) => self.toast(trf("Couldn't save {file}: {e}", &[("file", &path.display()), ("e", &e)]), true),
                    }
                }
            }
            if Button::secondary("Open a File…").size(Size::Sm).show(ui, t).clicked() {
                if let Some(path) = rfd::FileDialog::new().set_title(tr("Open a File…")).pick_file() {
                    picked = self.glass_look_from(read_small(&path));
                }
            }
        });
        if let Some(mut look) = picked {
            // (Badges are yours, not a look's.)
            look.profile.badges = std::mem::take(&mut self.glass.look.profile.badges);
            self.glass.look = look;
            self.glass.changed = true;
        }
    }

    fn glass_look_from(&mut self, text: Option<String>) -> Option<Look> {
        let look = text.as_deref().and_then(Look::from_text);
        if look.is_none() {
            self.toast(tr("That isn't a LiquidGlass look. One begins with \"rustcord-glass:\"."), true);
        }
        look
    }
}

/// Shapes to pick, as many as one likes. True when that changed.
fn chips(ui: &mut Ui, t: &Theme, pieces: &mut BTreeSet<Piece>, color: Option<Color32>, style: model::Style, trail: bool) -> bool {
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        // (Shooting stars and the newest first.)
        let (old, new) = Piece::ALL.split_at(Piece::Nova as usize);
        let first = |p: &&(Piece, &str)| matches!(p.0, Piece::Comet | Piece::Star);
        for &(piece, name) in old.iter().filter(first).chain(new).chain(old.iter().filter(|p| !first(p))) {
            if piece == Piece::Own && super::own_picture(0).is_none() {
                continue;
            }
            let on = pieces.contains(&piece);
            let (rect, r) = ui.allocate_exact_size(vec2(100.0, 104.0), Sense::click());
            // (Dark, as light shows best on.)
            ui.painter().rect_filled(rect, 12.0, Color32::from_rgb(20, 21, 34).gamma_multiply(if on || r.hovered() { 0.95 } else { 0.70 }));
            if on {
                ui.painter().rect_stroke(rect, 12.0, Stroke::new(2.0_f32, t.accent));
            }
            super::sample(ui, Rect::from_center_size(rect.center() - vec2(0.0, 9.0), vec2(78.0, 78.0)), piece, color, style, trail);
            ui.painter().text(rect.center_bottom() - vec2(0.0, 11.0), Align2::CENTER_CENTER, tr(name), FontId::proportional(12.0), Color32::from_white_alpha(225));
            r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, on, tr(name)));
            if r.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                if !pieces.remove(&piece) {
                    pieces.insert(piece);
                }
                changed = true;
            }
        }
    });
    changed
}

/// Pictures of your own that fall: those there are, and one more.
fn own_pictures(ui: &mut Ui, t: &Theme, f: &mut Falling, error: &mut Option<String>) {
    let mut gone = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        for i in 0..f.own.len() {
            let (rect, r) = ui.allocate_exact_size(vec2(64.0, 64.0), Sense::click());
            ui.painter().rect_filled(rect, 10.0, if r.hovered() { t.bg_selected } else { t.bg_hover });
            if let Some((texture, uv)) = super::own_picture(i) {
                ui.painter().image(texture, rect.shrink(8.0), uv, Color32::WHITE);
            }
            if r.hovered() {
                ui.painter().text(rect.right_top() + vec2(-10.0, 10.0), Align2::CENTER_CENTER, icon::X_SMALL, crate::style::icon_font(14.0), t.danger);
            }
            r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tr("Remove")));
            if r.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tr("Remove")).clicked() {
                gone = Some(i);
            }
        }
        if Button::secondary("Add a Picture…").size(Size::Sm).enabled(f.own.len() < Falling::MOST_OWN).show(ui, t).clicked() {
            let picked = rfd::FileDialog::new().set_title(tr("Choose a Picture")).add_filter(tr("Pictures"), &["png", "jpg", "jpeg", "webp", "gif"]).pick_file();
            match picked.map(|p| super::add_own(&p)) {
                Some(Ok(name)) => {
                    f.own.push(name);
                    f.pieces.insert(Piece::Own);
                    f.on = true;
                }
                Some(Err(e)) => *error = Some(trf("Couldn't use this picture: {error}", &[("error", &e)])),
                None => {}
            }
        }
    });
    // (Its file stays: a saved look may still use it.)
    if let Some(i) = gone {
        f.own.remove(i);
        if f.own.is_empty() {
            f.pieces.remove(&Piece::Own);
        }
    }
}

/// Petals, leaves, snow and the rest: what falls, and how.
fn shapes_ui(ui: &mut Ui, t: &Theme, f: &mut Falling, error: &mut Option<String>) -> bool {
    let before = f.clone();
    switch(ui, t, "Falling shapes", "Petals, leaves, snow and more drift through RustCord.", &mut f.on);
    subheading(ui, t, "Ready moods");
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        for (name, mood) in model::moods() {
            let here = f.on && mood.pieces == f.pieces && f.stickers.is_empty();
            let button = if here { Button::primary(name) } else { Button::secondary(name) };
            if button.size(Size::Sm).show(ui, t).clicked() {
                *f = Falling { place: f.place, calls: f.calls, own: std::mem::take(&mut f.own), ..mood };
            }
        }
    });
    subheading(ui, t, "How they look");
    if let Some(style) = choice(ui, t, &model::Style::ALL, f.style) {
        f.style = style;
    }
    ui.add_space(8.0);
    switch(ui, t, "Fall like shooting stars", "Each with a tail of light and sparks behind it. Off, they drift down.", &mut f.trail);
    subheading(ui, t, "Shapes");
    note(ui, t, "Pick as many as you like.");
    ui.add_space(6.0);
    let (tint, style, trail) = (f.tinted.then(|| rgb(f.color)), f.style, f.trail);
    if chips(ui, t, &mut f.pieces, tint, style, trail) && !f.pieces.is_empty() {
        f.on = true;
    }
    subheading(ui, t, "Emoji");
    note(ui, t, "Up to 24 at once, on their own or with the shapes above. They shine and leave a tail too.");
    ui.add_space(6.0);
    if sticker_chips(ui, t, &mut f.stickers) && !f.stickers.is_empty() {
        f.on = true;
    }
    subheading(ui, t, "Your pictures");
    note(ui, t, "Any picture can fall too: a PNG without a background looks best.");
    ui.add_space(6.0);
    own_pictures(ui, t, f, error);
    subheading(ui, t, "Where");
    if let Some(place) = choice(ui, t, &Place::ALL, f.place) {
        f.place = place;
    }
    ui.add_space(10.0);
    switch(ui, t, "Behind calls too", "Off, calls stay calm.", &mut f.calls);
    switch(ui, t, "Clicks throw shapes", "Each click sends a few flying from the pointer.", &mut f.burst);
    switch(ui, t, "Rise instead of fall", "Everything floats up; rain and shooting stars still fall.", &mut f.rise);
    subheading(ui, t, "How");
    let wind = |v: f32| if v == 100.0 { tr("Still").to_owned() } else { format!("{} {:.0}%", if v < 100.0 { "←" } else { "→" }, (v - 100.0).abs()) };
    amounts(
        ui,
        t,
        &mut [
            ("How many", &mut f.amount, most::PERCENT, percent),
            ("Size", &mut f.size, most::SPEED, percent),
            ("Falling speed", &mut f.speed, most::SPEED, percent),
            ("Wind", &mut f.wind, most::BRIGHTNESS, wind),
            ("Turning", &mut f.spin, most::SPEED, percent),
            ("Visibility", &mut f.opacity, most::PERCENT, percent),
            ("Pointer pushes them", &mut f.push, most::PERCENT, percent),
            ("Gusts of wind", &mut f.gusts, most::PERCENT, percent),
            ("Depth", &mut f.depth, most::PERCENT, percent),
        ],
    );
    switch(ui, t, "One colour for all", "Off, each shape has its own colours.", &mut f.tinted);
    if f.tinted {
        colour(ui, t, "Colour of the shapes", &mut f.color);
    }
    *f != before
}

/// A file's text, unless it is far too long for a look.
fn read_small(path: &std::path::Path) -> Option<String> {
    use std::io::Read;
    let mut text = String::new();
    std::fs::File::open(path).ok()?.take(64 * 1024).read_to_string(&mut text).ok()?;
    Some(text)
}

/// The parts of RustCord, each as it looks; the one clicked.
fn part_pictures(ui: &mut Ui, t: &Theme, look: &Look, now: Part) -> Option<Part> {
    let mut picked = None;
    let across = ((ui.available_width() + 10.0) / 170.0).floor().max(1.0);
    let size = vec2((ui.available_width() - 10.0 * (across - 1.0)) / across - 0.5, 132.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(10.0, 10.0);
        for (i, part) in Part::ALL.into_iter().enumerate() {
            let here = part == now;
            let (rect, r) = ui.allocate_exact_size(size, Sense::click());
            if !ui.is_rect_visible(rect) {
                continue;
            }
            let p = ui.painter();
            p.rect_filled(rect, 12.0, if here || r.hovered() { t.bg_selected } else { t.bg_hover });
            let (texture, uv) = stickers::part(ui.ctx(), i);
            let shown = Rect::from_min_max(rect.min + vec2(6.0, 6.0), rect.max - vec2(6.0, 30.0));
            // (Cut to the card's shape, from its middle.)
            let k = (shown.width() / shown.height()) / (stickers::PART.x / stickers::PART.y);
            let uv = Rect::from_center_size(uv.center(), if k < 1.0 { vec2(uv.width() * k, uv.height()) } else { vec2(uv.width(), uv.height() / k) });
            p.add(egui::epaint::RectShape { fill_texture_id: texture, uv, ..egui::epaint::RectShape::filled(shown, 8.0, Color32::WHITE) });
            p.text(pos2(rect.center().x, rect.bottom() - 15.0), Align2::CENTER_CENTER, tr(part.name()), medium(12.5), if here { t.header_primary } else { t.text_normal });
            if look.parts.get(&part).is_some_and(|o| *o != model::Own::default()) {
                p.circle_filled(rect.right_top() + vec2(-14.0, 14.0), 5.0, t.accent);
            }
            if here {
                p.rect_stroke(rect, 12.0, Stroke::new(2.0_f32, t.accent));
            }
            r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, here, tr(part.name())));
            if r.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                picked = Some(part);
            }
        }
    });
    picked
}

/// What `part` has of its own.
fn part_ui(ui: &mut Ui, t: &Theme, look: &mut Look, part: Part) -> bool {
    let whole = look.clone();
    let mut own = look.parts.get(&part).cloned().unwrap_or_default();
    let before = own.clone();
    let mut glass = !own.off;
    if switch(ui, t, "Glass", "Off, this part is drawn plain, in the look's colours.", &mut glass) {
        own.off = !glass;
    }
    let mut tint = own.tint.unwrap_or(whole.tint);
    if colour(ui, t, "Tint", &mut tint) {
        own.tint = Some(tint);
    }
    ui.columns(2, |columns| {
        type Row<'a> = (&'a str, &'a mut Option<f32>, f32, f32, fn(f32) -> String);
        let rows: [Row; 7] = [
            ("Tint strength", &mut own.opacity, whole.opacity, most::PERCENT, percent),
            ("Blur", &mut own.blur, whole.blur, most::BLUR, pixels),
            ("Reflection", &mut own.reflection, whole.reflection, most::PERCENT, percent),
            ("Brightness", &mut own.brightness, whole.brightness, most::BRIGHTNESS, percent),
            ("Glow", &mut own.glow, whole.glow, most::PERCENT, percent),
            ("Shadow", &mut own.shadow, whole.shadow, most::PERCENT, percent),
            ("Corner radius", &mut own.radius, whole.radius, most::RADIUS, percent),
        ];
        for (i, (label, value, all, most, text)) in rows.into_iter().enumerate() {
            let mut v = value.unwrap_or(all);
            if amount(&mut columns[i % 2], t, label, &mut v, most, text) {
                *value = Some(v);
            }
        }
    });
    if own != model::Own::default() && Button::secondary("Follow the Whole Look").size(Size::Sm).show(ui, t).clicked() {
        own = model::Own::default();
    }
    if own == before {
        return false;
    }
    if own == model::Own::default() {
        look.parts.remove(&part);
    } else {
        look.parts.insert(part, own);
    }
    true
}

fn preset_card(ui: &mut Ui, t: &Theme, name: &str, look: &Look, here: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(138.0, 58.0), Sense::click());
    let p = ui.painter();
    p.rect_filled(rect, 10.0, if resp.hovered() || here { t.bg_selected } else { t.bg_hover });
    if here {
        p.rect_stroke(rect, 10.0, Stroke::new(2.0_f32, t.accent));
    } else {
        p.rect_stroke(rect, 10.0, Stroke::new(1.0_f32, overlay(0.2)));
    }
    p.text(rect.min + vec2(12.0, 18.0), Align2::LEFT_CENTER, name, medium(14.0), t.header_primary);
    for (i, c) in look.background.colors.into_iter().enumerate() {
        p.circle_filled(rect.min + vec2(19.0 + 14.0 * i as f32, 40.0), 7.0, rgb(c));
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, here, name));
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_badge_of_your_own_gets_a_number_not_used_yet() {
        let b = |id| model::CustomBadge { id, ..Default::default() };
        assert_eq!(next_custom_id(&[]), 1);
        assert_eq!(next_custom_id(&[b(1), b(5), b(3)]), 6);
        // A duplicate keeps every field but takes a fresh number.
        let mut list = vec![model::CustomBadge { id: 2, name: "VIP".into(), ..Default::default() }];
        let mut copy = list[0].clone();
        copy.id = next_custom_id(&list);
        list.insert(1, copy);
        assert_eq!((list[1].id, list[1].name.as_str()), (3, "VIP"));
    }

    #[test]
    fn the_pages_together_put_everything_back() {
        // Every field another value than it comes with.
        let changed = |v: &serde_json::Value| -> serde_json::Value {
            use serde_json::{json, Value};
            fn go(v: &Value) -> Value {
                match v {
                    Value::Bool(b) => json!(!b),
                    Value::Number(n) => json!(if n.as_f64() == Some(1.0) { 2 } else { 1 }),
                    Value::Array(a) => a.iter().map(go).collect(),
                    Value::Object(o) => o.iter().map(|(k, v)| (k.clone(), go(v))).collect(),
                    other => other.clone(),
                }
            }
            go(v)
        };
        let d = Look::default();
        let mut look: Look = serde_json::from_value(changed(&serde_json::to_value(&d).unwrap())).unwrap();
        look.people.insert(5, [1, 2, 3]);
        (look.tiles, look.detail, look.frames) = (Tiles::Four, Detail::Low, Frames::Calm);
        for part in Part::ALL {
            look.parts.entry(part).or_default().glow = Some(3.0);
        }

        // One page leaves the others' alone.
        let mut one = look.clone();
        reset_page(&mut one, Tab::Parts, Part::Chat);
        assert_eq!(one.parts[&Part::Chat], d.parts[&Part::Chat]);
        one.parts.insert(Part::Chat, look.parts[&Part::Chat].clone());
        assert!(one == look);

        for (tab, ..) in Tab::ALL.into_iter().flat_map(|g| g.1).copied() {
            reset_page(&mut look, tab, Part::Chat);
        }
        for part in Part::ALL {
            reset_page(&mut look, Tab::Parts, part);
        }
        assert_eq!(serde_json::to_value(&look).unwrap(), serde_json::to_value(&d).unwrap());
    }

    #[test]
    fn everything_named_has_an_arabic_name() {
        // (The file itself: other tests read the language in use.)
        let arabic: serde_json::Value = serde_json::from_str(include_str!("../../../i18n/ar.json")).unwrap();
        let pages = Tab::ALL.into_iter().flat_map(|g| std::iter::once(g.0).chain(g.1.iter().map(|p| p.1)));
        let names = pages.chain(SETTINGS.map(|s| s.0)).chain(Part::ALL.map(|p| p.name())).chain(Piece::ALL.map(|p| p.1)).chain(Scene::ALL.map(|s| s.1));
        let names = names.chain(Place::ALL.map(|p| p.1)).chain(Tiles::ALL.map(|p| p.1)).chain(Detail::ALL.map(|p| p.1)).chain(Frames::ALL.map(|p| p.1)).chain(FINISHES.iter().map(|f| f.name));
        let names = names.chain(model::moods().into_iter().map(|m| m.0)).chain(model::built_in().into_iter().map(|p| p.0)).chain(model::PALETTES.map(|p| p.0));
        let names = names.chain(Speaks::ALL.map(|p| p.1)).chain(CardColors::ALL.map(|p| p.1)).chain(Kind::ALL.map(|p| p.1)).chain(model::matches([90, 90, 200]).map(|p| p.0));
        let names = names.chain(stickers::ALL.map(|s| s.1)).chain(super::super::colours::ALL.iter().map(|c| c.0)).chain(super::super::studio::names()).chain(super::super::eyes::names()).chain(super::super::updates::names()).chain(Dance::ALL.map(|d| d.1));
        for name in names {
            assert!(arabic[name].is_string(), "{name}");
        }
    }
}
