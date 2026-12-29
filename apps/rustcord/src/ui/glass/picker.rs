//! LiquidGlass's colour picker: a field of shades, the hues, red, green and
//! blue, the HEX code, colours used before and many ready ones.

use super::colours::{self, Kind};
use super::{model, rgb, shelf};
use crate::i18n::tr;
use crate::style::{medium, overlay, Theme};
use crate::ui::button::{Button, Size};
use crate::ui::voice_menu::paint_slider_fmt;
use eframe::egui::{self, pos2, vec2, Align2, Color32, CursorIcon, FontId, Id, Mesh, Rect, RichText, Sense, Shape, Stroke, TextEdit, Ui};
use model::Rgb;

/// How many colours used before are shown.
const RECENT: usize = 12;
const WIDTH: f32 = 300.0;

/// `#rrggbb` (or `rrggbb`, `#rgb`) as a colour.
pub fn hex(text: &str) -> Option<Rgb> {
    let s = text.trim().trim_start_matches('#');
    if !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let long: String = match s.len() {
        6 => s.to_owned(),
        3 => s.chars().flat_map(|c| [c, c]).collect(),
        _ => return None,
    };
    let c = crate::style::parse_hex(&long)?;
    Some([c.r(), c.g(), c.b()])
}

fn from_hsv(h: f32, s: f32, v: f32) -> Rgb {
    // (By gamma values, as every picker shows them. egui's Hsva is linear.)
    let part = |n: f32| {
        let k = (n + h * 6.0) % 6.0;
        ((v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)) * 255.0).round() as u8
    };
    [part(5.0), part(3.0), part(1.0)]
}

fn to_hsv([r, g, b]: Rgb) -> (f32, f32, f32) {
    let [r, g, b] = [r, g, b].map(|v| f32::from(v) / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let d = max - min;
    let h = if d <= 0.0 {
        0.0
    } else if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h / 6.0, if max > 0.0 { d / max } else { 0.0 }, max)
}

/// A dot of exactly this colour (small enough that the pass leaves it be).
fn dot(ui: &Ui, at: egui::Pos2, r: f32, c: Rgb, ring: Option<Color32>) {
    let p = ui.painter();
    p.circle_filled(at, r, rgb(c));
    p.circle_stroke(at, r, Stroke::new(1.0_f32, overlay(0.28)));
    if let Some(ring) = ring {
        p.circle_stroke(at, r + 2.5, Stroke::new(2.0_f32, ring));
    }
}

/// Rows of dots to pick from. The one clicked.
fn dots(ui: &mut Ui, t: &Theme, id: &str, colors: &[Rgb], per_row: usize, now: Rgb) -> Option<Rgb> {
    let step = WIDTH / per_row as f32;
    let rows = colors.len().div_ceil(per_row);
    let (rect, _) = ui.allocate_exact_size(vec2(WIDTH, rows as f32 * step), Sense::hover());
    let mut picked = None;
    for (i, c) in colors.iter().enumerate() {
        let at = rect.min + vec2(((i % per_row) as f32 + 0.5) * step, ((i / per_row) as f32 + 0.5) * step);
        let r = ui.interact(Rect::from_center_size(at, vec2(step, step)), ui.id().with((id, i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        dot(ui, at, if r.hovered() { 10.5 } else { 9.0 }, *c, (*c == now).then_some(t.header_primary));
        r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])));
        if r.clicked() {
            picked = Some(*c);
        }
    }
    picked
}

/// Where in `rect` the pointer holds, 0 to 1 each way.
fn held(ui: &Ui, rect: Rect, id: Id) -> Option<egui::Vec2> {
    let r = ui.interact(rect.expand(3.0), id, Sense::click_and_drag()).on_hover_cursor(CursorIcon::Crosshair);
    (r.is_pointer_button_down_on() || r.clicked()).then(|| ui.ctx().pointer_interact_pos()).flatten().map(|p| ((p - rect.min) / rect.size()).clamp(egui::Vec2::ZERO, vec2(1.0, 1.0)))
}

/// What a colour picked asks of the whole look (see [`asked`]).
#[derive(Clone)]
pub enum Ask {
    Paint([Rgb; 4]),
    Mood(&'static str),
}

pub fn ask(ui: &Ui, what: Ask) {
    ui.data_mut(|d| d.insert_temp(Id::new("glass_ask"), Some(what)));
}

pub fn asked(ui: &Ui) -> Option<Ask> {
    ui.data_mut(|d| d.remove_temp::<Option<Ask>>(Id::new("glass_ask"))).flatten()
}

/// What goes with `c`: palettes for everything, and shapes to fall.
fn company(ui: &mut Ui, t: &Theme, c: Rgb) {
    ui.set_width(168.0);
    ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
    ui.label(RichText::new(tr("Goes well with it")).size(12.0).color(t.text_muted));
    for (name, colors) in model::matches(c) {
        if strip(ui, t, vec2(168.0, 34.0), name, colors, false) {
            ask(ui, Ask::Paint(colors));
        }
    }
    ui.label(RichText::new(tr("Shapes that match")).size(12.0).color(t.text_muted));
    ui.horizontal_wrapped(|ui| moods(ui, t, c, 3));
}

/// Buttons for the moods that go best with `c`.
pub fn moods(ui: &mut Ui, t: &Theme, c: Rgb, most: usize) {
    for (name, _) in model::moods_for(c).into_iter().take(most) {
        if Button::secondary(name).size(Size::Sm).show(ui, t).clicked() {
            ask(ui, Ask::Mood(name));
        }
    }
}

/// A palette as a row: its colours, then its name. True when clicked.
fn strip(ui: &mut Ui, t: &Theme, size: egui::Vec2, name: &str, colors: [Rgb; 4], now: bool) -> bool {
    let (rect, r) = ui.allocate_exact_size(size, Sense::click());
    ui.painter().rect_filled(rect, 8.0, if r.hovered() || now { t.bg_selected } else { t.bg_hover });
    for (i, c) in colors.into_iter().enumerate() {
        dot(ui, rect.left_center() + vec2(14.0 + 13.0 * i as f32, 0.0), 8.0, c, None);
    }
    ui.painter().with_clip_rect(rect).text(rect.left_center() + vec2(70.0, 0.0), Align2::LEFT_CENTER, tr(name), FontId::proportional(12.5), t.text_normal);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tr(name)));
    r.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tr("Put it on everything")).clicked()
}

/// Which colours the library shows.
#[derive(Clone, Copy, PartialEq, Default)]
enum Shown {
    #[default]
    All,
    Of(Kind),
    Favourites,
}

/// The named colours: a search, what kind, and the colours. `big`: with their
/// names under them. The one clicked.
pub fn library(ui: &mut Ui, t: &Theme, now: Rgb, big: bool) -> Option<Rgb> {
    let id = ui.id().with("glass_library");
    let (mut typed, mut shown) = ui.data(|d| d.get_temp::<(String, Shown)>(id)).unwrap_or_default();
    ui.add(TextEdit::singleline(&mut typed).id(id.with("search")).hint_text(tr("Search 236 colours: name, HEX, red, أحمر")).desired_width(if big { 340.0 } else { WIDTH - 16.0 }).char_limit(24).margin(vec2(8.0, 6.0)));
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(5.0, 5.0);
        let kinds = [(Shown::All, "All"), (Shown::Favourites, "★")].into_iter().chain(Kind::ALL.map(|(k, name)| (Shown::Of(k), name)));
        for (kind, name) in kinds {
            let here = shown == kind;
            let g = ui.painter().layout_no_wrap(tr(name).to_owned(), medium(11.5), if here { t.header_primary } else { t.text_muted });
            let (rect, r) = ui.allocate_exact_size(g.size() + vec2(14.0, 8.0), Sense::click());
            ui.painter().rect_filled(rect, rect.height() / 2.0, if here { t.bg_selected } else { t.bg_hover });
            ui.painter().galley(rect.min + vec2(7.0, 4.0), g, t.text_normal);
            r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, here, tr(name)));
            if r.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                shown = kind;
            }
        }
    });
    let found: Vec<(&str, Rgb)> = match shown {
        Shown::Favourites => shelf::get(|s| s.colours.clone()).into_iter().map(|c| (colours::ALL.iter().find(|a| a.1 == c).map_or("", |a| a.0), c)).collect(),
        _ => colours::find(&typed).filter(|c| shown == Shown::All || shown == Shown::Of(c.2)).map(|c| (c.0, c.1)).collect(),
    };
    ui.data_mut(|d| d.insert_temp(id, (typed, shown)));
    if found.is_empty() {
        ui.label(RichText::new(tr(if shown == Shown::Favourites { "The star keeps a colour here." } else { "No colour is called that." })).size(12.5).color(t.text_muted));
        return None;
    }
    let mut picked = None;
    let size = if big { vec2(86.0, 62.0) } else { vec2(25.0, 25.0) };
    let mut grid = |ui: &mut Ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = if big { vec2(6.0, 6.0) } else { egui::Vec2::ZERO };
            for (name, c) in &found {
                let name = &tr(name);
                let (rect, r) = ui.allocate_exact_size(size, Sense::click());
                if !ui.is_rect_visible(rect) {
                    continue;
                }
                let here = *c == now;
                if big {
                    ui.painter().rect_filled(rect, 8.0, if here || r.hovered() { t.bg_selected } else { t.bg_hover });
                    dot(ui, rect.center() - vec2(0.0, 9.0), 15.0, *c, here.then_some(t.header_primary));
                    let mut job = egui::text::LayoutJob::simple_singleline((*name).to_owned(), FontId::proportional(10.5), t.text_normal);
                    job.wrap = egui::text::TextWrapping::truncate_at_width(size.x - 6.0);
                    let g = ui.painter().layout_job(job);
                    ui.painter().galley(pos2(rect.center().x - g.size().x / 2.0, rect.bottom() - 16.0), g, t.text_normal);
                } else {
                    dot(ui, rect.center(), if r.hovered() { 10.5 } else { 9.0 }, *c, here.then_some(t.header_primary));
                }
                let code = format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2]);
                r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("{name} {code}")));
                let r = r.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(format!("{name}  {code}"));
                if r.clicked() {
                    picked = Some(*c);
                }
                if r.secondary_clicked() {
                    shelf::edit(|s| s.star(*c));
                }
            }
        });
    };
    if big {
        grid(ui);
    } else {
        crate::ui::scroll::vertical().id_salt(id.with("scroll")).max_height(128.0).min_scrolled_height(128.0).show(ui, |ui| {
            ui.set_width(WIDTH - 8.0);
            grid(ui);
        });
    }
    picked
}

/// The picker's inside. True when the colour changed.
fn inside(ui: &mut Ui, t: &Theme, id: Id, value: &mut Rgb) -> bool {
    let before = *value;
    ui.set_width(WIDTH);
    ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
    // (Grey and black have no hue of their own: the last one stays.)
    let (mut h, mut s, mut v) = ui.data(|d| d.get_temp::<(f32, f32, f32)>(id)).filter(|k| from_hsv(k.0, k.1, k.2) == *value).unwrap_or_else(|| {
        let hsv = to_hsv(*value);
        (if hsv.1 == 0.0 { ui.data(|d| d.get_temp::<(f32, f32, f32)>(id)).map_or(0.0, |k| k.0) } else { hsv.0 }, hsv.1, hsv.2)
    });

    // Shades of the hue: whiter to the left, darker down.
    let (field, _) = ui.allocate_exact_size(vec2(WIDTH, 150.0), Sense::hover());
    if let Some(at) = held(ui, field, id.with("field")) {
        (s, v) = (at.x, 1.0 - at.y);
        *value = from_hsv(h, s, v);
    }
    const N: u32 = 14;
    let mut mesh = Mesh::default();
    for y in 0..=N {
        for x in 0..=N {
            let at = vec2(x as f32, y as f32) / N as f32;
            mesh.colored_vertex(field.min + at * field.size(), rgb(from_hsv(h, at.x, 1.0 - at.y)));
        }
    }
    for i in 0..N * (N + 1) {
        if i % (N + 1) < N {
            mesh.add_triangle(i, i + 1, i + N + 1);
            mesh.add_triangle(i + 1, i + N + 1, i + N + 2);
        }
    }
    ui.painter().add(Shape::mesh(mesh));
    ui.painter().rect_stroke(field, 0.0, Stroke::new(1.0_f32, overlay(0.25)));
    dot(ui, field.min + vec2(s, 1.0 - v) * field.size(), 7.0, *value, Some(Color32::WHITE));

    let (bar, _) = ui.allocate_exact_size(vec2(WIDTH, 14.0), Sense::hover());
    if let Some(at) = held(ui, bar, id.with("hue")) {
        h = at.x.min(0.9999);
        *value = from_hsv(h, s, v);
    }
    let mut mesh = Mesh::default();
    for i in 0..=24_u32 {
        let k = i as f32 / 24.0;
        let c = rgb(from_hsv(k % 1.0, 1.0, 1.0));
        mesh.colored_vertex(pos2(bar.left() + k * bar.width(), bar.top()), c);
        mesh.colored_vertex(pos2(bar.left() + k * bar.width(), bar.bottom()), c);
        if i > 0 {
            mesh.add_triangle(2 * i - 2, 2 * i - 1, 2 * i);
            mesh.add_triangle(2 * i - 1, 2 * i, 2 * i + 1);
        }
    }
    ui.painter().add(Shape::mesh(mesh));
    dot(ui, pos2(bar.left() + h * bar.width(), bar.center().y), 8.0, from_hsv(h, 1.0, 1.0), Some(Color32::WHITE));

    for (i, name) in ["R", "G", "B"].into_iter().enumerate() {
        let (row, _) = ui.allocate_exact_size(vec2(WIDTH, 24.0), Sense::hover());
        ui.painter().text(row.left_center(), Align2::LEFT_CENTER, name, medium(13.0), t.text_muted);
        ui.painter().text(row.right_center(), Align2::RIGHT_CENTER, value[i].to_string(), FontId::monospace(13.0), t.text_normal);
        let mut amount = f32::from(value[i]);
        if paint_slider_fmt(ui, t, id.with(name), Rect::from_min_max(row.min + vec2(16.0, 0.0), row.max - vec2(34.0, 0.0)), &mut amount, 255.0, |v| format!("{v:.0}")).0 {
            value[i] = amount as u8;
        }
    }
    if *value != from_hsv(h, s, v) {
        let hsv = to_hsv(*value);
        (h, s, v) = (if hsv.1 == 0.0 { h } else { hsv.0 }, hsv.1, hsv.2);
    }
    ui.data_mut(|d| d.insert_temp(id, (h, s, v)));

    let recent = Id::new("glass_recent_colours");
    let used = ui.data(|d| d.get_temp::<Vec<Rgb>>(recent)).unwrap_or_default();
    if !used.is_empty() {
        ui.label(RichText::new(tr("Used before")).size(12.0).color(t.text_muted));
        if let Some(c) = dots(ui, t, "used", &used, RECENT, *value) {
            *value = c;
        }
    }
    if let Some(c) = library(ui, t, *value, false) {
        *value = c;
    }
    ui.horizontal(|ui| {
        if Button::secondary("Surprise Me").size(Size::Sm).show(ui, t).clicked() {
            // (Any moment is random enough for a colour.)
            let k = super::hash(&ui.input(|i| i.time.to_bits()));
            *value = from_hsv((k % 997) as f32 / 997.0, 0.45 + (k / 997 % 101) as f32 / 200.0, 0.7 + (k / 100_000 % 101) as f32 / 340.0);
        }
        let kept = shelf::get(|s| s.colours.contains(value));
        if Button::secondary(if kept { "★ Favourite" } else { "☆ Favourite" }).size(Size::Sm).show(ui, t).clicked() {
            shelf::edit(|s| s.star(*value));
        }
        if Button::secondary("Copy HEX").size(Size::Sm).show(ui, t).clicked() {
            ui.ctx().copy_text(format!("#{:02X}{:02X}{:02X}", value[0], value[1], value[2]));
        }
    });
    *value != before
}

/// A colour: its dot, which opens the picker, its HEX code to type, and its
/// name. True when it changed.
pub fn colour(ui: &mut Ui, t: &Theme, label: &str, value: &mut Rgb) -> bool {
    let id = ui.id().with(("glass_colour", label));
    let before = *value;
    ui.horizontal(|ui| {
        ui.set_height(40.0);
        ui.spacing_mut().item_spacing.x = 10.0;
        let (at, button) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::click());
        let popup = id.with("picker");
        let open = ui.memory(|m| m.is_popup_open(popup));
        dot(ui, at.center(), if button.hovered() { 14.5 } else { 13.5 }, *value, open.then_some(t.header_primary));
        button.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ColorButton, true, tr(label)));
        let button = button.on_hover_cursor(CursorIcon::PointingHand);
        if button.clicked() {
            ui.memory_mut(|m| m.toggle_popup(popup));
        }
        // (Up where there is no room below.)
        let side = if at.bottom() + 480.0 > ui.ctx().screen_rect().bottom() { egui::AboveOrBelow::Above } else { egui::AboveOrBelow::Below };
        egui::popup_above_or_below_widget(ui, popup, &button, side, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                ui.vertical(|ui| inside(ui, t, id.with("hsv"), value));
                ui.vertical(|ui| company(ui, t, *value));
            });
        });
        let still_open = ui.memory(|m| m.is_popup_open(popup));
        if open && !still_open {
            let recent = Id::new("glass_recent_colours");
            ui.data_mut(|d| {
                let used = d.get_temp_mut_or_default::<Vec<Rgb>>(recent);
                used.retain(|c| c != value);
                used.insert(0, *value);
                used.truncate(RECENT);
            });
        }

        let [r, g, b] = *value;
        // (What is being typed stays as typed, until it is left.)
        let mut text = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_else(|| format!("#{r:02X}{g:02X}{b:02X}"));
        let field = ui.add(TextEdit::singleline(&mut text).id(id.with("field")).desired_width(74.0).char_limit(7).font(FontId::monospace(13.0)));
        if let Some(c) = hex(&text).filter(|_| field.changed()) {
            *value = c;
        }
        if field.has_focus() {
            ui.data_mut(|d| d.insert_temp(id, text));
        } else {
            ui.data_mut(|d| d.remove::<String>(id));
        }
        let name = ui.add(egui::Label::new(RichText::new(tr(label)).size(14.0).color(t.text_normal)).truncate());
        super::control::found(ui, label, name.rect);
    });
    *value != before
}

/// Palettes to pick from. The four colours of the one clicked.
pub fn palettes(ui: &mut Ui, t: &Theme, all: &[(&str, [Rgb; 4])], now: [Rgb; 4]) -> Option<[Rgb; 4]> {
    let mut picked = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
        for &(name, colors) in all {
            // (Where only the middle two are used, those tell.)
            let here = colors == now || (now[0] == [0; 3] && now[3] == [0; 3] && colors[1..3] == now[1..3]);
            let (rect, r) = ui.allocate_exact_size(vec2(92.0, 46.0), Sense::click());
            let p = ui.painter();
            p.rect_filled(rect, 8.0, if r.hovered() || here { t.bg_selected } else { t.bg_hover });
            if here {
                p.rect_stroke(rect, 8.0, Stroke::new(2.0_f32, t.accent));
            }
            for (i, c) in colors.into_iter().enumerate() {
                dot(ui, rect.min + vec2(16.0 + 20.0 * i as f32, 15.0), 8.0, c, None);
            }
            ui.painter().text(rect.center_bottom() - vec2(0.0, 11.0), Align2::CENTER_CENTER, tr(name), FontId::proportional(12.0), t.text_normal);
            r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, here, tr(name)));
            if r.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                picked = Some(colors);
            }
        }
    });
    picked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_codes_are_read_as_people_write_them() {
        assert_eq!(hex("#5865F2"), Some([0x58, 0x65, 0xf2]));
        assert_eq!(hex(" 5865f2 "), Some([0x58, 0x65, 0xf2]));
        assert_eq!(hex("#fa0"), Some([0xff, 0xaa, 0x00]));
        for wrong in ["", "#", "#12", "#12345", "#gggggg", "+12345", "#1234567"] {
            assert_eq!(hex(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn colours_come_back_from_hue_and_shade() {
        assert_eq!(from_hsv(0.0, 1.0, 1.0), [255, 0, 0]);
        assert_eq!(from_hsv(1.0 / 3.0, 1.0, 1.0), [0, 255, 0]);
        assert_eq!(from_hsv(2.0 / 3.0, 1.0, 1.0), [0, 0, 255]);
        for c in [[0, 0, 0], [255, 255, 255], [128, 128, 128], [88, 101, 242], [250, 3, 77], [1, 200, 199], [255, 170, 0]] {
            let (h, s, v) = to_hsv(c);
            assert_eq!(from_hsv(h, s, v), c);
        }
    }
}
