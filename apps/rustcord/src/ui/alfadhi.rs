//! Rencord's ALFADHI (الفضي): its silver mic button, beside the mic in the user panel and
//! in the call's controls, and the box it opens with Echo and Voice Amplifier.

use super::button::{Button, Size};
use super::voice_menu::paint_slider_fmt;
use crate::app::RustCord;
use crate::i18n::tr;
use crate::style::{icon, icon_font, Theme};
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Frame, Margin, Order, Rect, RichText, Rounding, Sense, Stroke, Ui};
use rencord::plugins::alfadhi::{Options, ID};

const PINK: Color32 = Color32::from_rgb(0xf2, 0x5c, 0x9e);
const SILVER: Color32 = Color32::from_rgb(0xc9, 0xce, 0xd8);
/// Which button the box is open over.
const OPEN: &str = "alfadhi_open";
/// What a slider is being dragged to, saved once it's let go.
const DRAFT: &str = "alfadhi_draft";

impl RustCord {
    pub(crate) fn alfadhi(&self) -> Option<Options> {
        self.rencord.enabled(ID).map(|p| Options::new(&p.settings))
    }

    /// The button in `rect`: pink while an effect is on.
    pub(super) fn alfadhi_button(&mut self, ui: &mut Ui, t: &Theme, rect: Rect, place: &'static str, hover: Color32) {
        let Some(o) = self.alfadhi() else { return };
        let r = ui.interact(rect, egui::Id::new(("alfadhi", place)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        super::a11y(&r, egui::WidgetType::Button, "ALFADHI");
        let open = ui.data(|d| d.get_temp::<&'static str>(egui::Id::new(OPEN))) == Some(place);
        if r.hovered() || open {
            ui.painter().rect_filled(rect, Rounding::same(8.0), hover);
        }
        let on = o.echo || o.amplifier;
        let color = if on { PINK } else if t.light { t.interactive_normal } else { SILVER };
        let c = rect.center();
        ui.painter().text(c, Align2::CENTER_CENTER, icon::MIC, icon_font(rect.height() * 0.5), color);
        // Sound waves on both sides tell it from the usual mic.
        for (side, reach) in [(-1.0, 0.27), (1.0, 0.27), (-1.0, 0.38), (1.0, 0.38)] {
            let radius = rect.height() * reach;
            let arc = (-3..=3).map(|n| {
                let angle = n as f32 * 0.16;
                c + vec2(side * radius * angle.cos(), radius * angle.sin() - 1.0)
            }).collect();
            ui.painter().add(egui::Shape::line(arc, Stroke::new(1.4_f32, color)));
        }
        let r = if open { r } else { r.on_hover_text("ALFADHI – الفضي") };
        if r.clicked() {
            ui.data_mut(|d| if open { d.remove::<&'static str>(egui::Id::new(OPEN)) } else { d.insert_temp(egui::Id::new(OPEN), place) });
        } else if open {
            self.alfadhi_box(ui.ctx(), t, rect, o);
        }
    }

    /// The same controls on a page of LiquidGlass's.
    pub(super) fn alfadhi_page(&mut self, ui: &mut Ui, t: &Theme) {
        let Some(saved) = self.alfadhi() else { return };
        let before = ui.data(|d| d.get_temp::<Options>(egui::Id::new(DRAFT))).unwrap_or(saved);
        let mut o = before;
        controls(ui, t, &mut o);
        self.alfadhi_hear(ui, t, &o);
        self.alfadhi_keep(ui.ctx(), saved, before, o);
    }

    /// Your own voice as others get it, to set all this without a call.
    fn alfadhi_hear(&mut self, ui: &mut Ui, t: &Theme, o: &Options) {
        ui.add_space(6.0);
        let testing = self.voice_ui.mic_testing();
        if Button::primary(if testing { "Stop listening" } else { "Hear myself" }).size(Size::Sm).show(ui, t).on_hover_text(tr("Plays your voice back as others hear it. Use headphones, or the speakers go round into the microphone.")).clicked() {
            voice::set_alfadhi(Some(alfadhi_sound(o)));
            self.voice_ui.toggle_mic_test();
        }
        // (The test ends by itself once nobody asks for its level.)
        let _ = self.voice_ui.test_meter(ui.input(|i| i.stable_dt));
        if let Some(e) = self.voice_ui.mic_test.as_ref().and_then(|m| m.error()) {
            ui.label(RichText::new(e).size(12.5).color(t.danger));
        }
        if testing {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
        }
    }

    /// `o` is heard, and saved once the pointer lets go.
    fn alfadhi_keep(&mut self, ctx: &egui::Context, saved: Options, before: Options, o: Options) {
        let draft = egui::Id::new(DRAFT);
        if o != before {
            // Heard at once, also while a slider moves.
            voice::set_alfadhi(Some(alfadhi_sound(&o)));
        }
        if o != saved && !ctx.input(|i| i.pointer.any_down()) {
            if let Some(i) = self.rencord.entries().iter().position(|e| e.meta.id == ID) {
                self.rencord.set_settings(i, o.values());
            }
            ctx.data_mut(|d| d.remove::<Options>(draft));
        } else {
            ctx.data_mut(|d| if o == saved { d.remove::<Options>(draft) } else { d.insert_temp(draft, o) });
        }
    }

    fn alfadhi_box(&mut self, ctx: &egui::Context, t: &Theme, button: Rect, saved: Options) {
        let draft = egui::Id::new(DRAFT);
        let before = ctx.data(|d| d.get_temp::<Options>(draft)).unwrap_or(saved);
        let mut o = before;
        let area = egui::Area::new(egui::Id::new("alfadhi_box"))
            .order(Order::Foreground)
            .pivot(Align2::CENTER_BOTTOM)
            .fixed_pos(button.center_top() - vec2(0.0, 8.0))
            .constrain(true)
            .show(ctx, |ui| {
                let shadow = egui::epaint::Shadow { offset: vec2(0.0, 4.0), blur: 12.0, spread: 0.0, color: Color32::from_black_alpha(80) };
                Frame::none().fill(t.bg_floating).rounding(8.0).stroke(Stroke::new(1.0_f32, t.border_subtle)).shadow(shadow).inner_margin(Margin::same(16.0)).show(ui, |ui| {
                    ui.set_width(268.0);
                    ui.spacing_mut().item_spacing.y = 6.0;
                    ui.label(RichText::new("ALFADHI – الفضي").font(crate::style::medium(16.0)).color(t.header_primary));
                    ui.add_space(4.0);
                    controls(ui, t, &mut o);
                    self.alfadhi_hear(ui, t, &o);
                });
            });
        self.alfadhi_keep(ctx, saved, before, o);
        // (A click on the button itself toggles it there.)
        let on_button = ctx.input(|i| i.pointer.interact_pos()).is_some_and(|p| button.contains(p));
        if (area.response.clicked_elsewhere() && !on_button) || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            ctx.data_mut(|d| d.remove::<&'static str>(egui::Id::new(OPEN)));
        }
    }
}

/// The settings as the microphone's sound chain takes them.
pub(crate) fn alfadhi_sound(o: &Options) -> voice::Alfadhi {
    voice::Alfadhi {
        strength: if o.echo { o.strength as u8 } else { 0 },
        delay_ms: o.delay as u16,
        repeats: o.repeats as u8,
        percent: if o.amplifier { o.percent as u16 } else { 100 },
        warmth: o.warmth as u8,
        clarity: o.clarity as u8,
        space: o.space as u8,
    }
}

/// Echoes to start from: strength, delay, repeats, warmth and space.
const ECHOES: [(&str, [f32; 5]); 8] = [
    ("Studio", [30.0, 60.0, 2.0, 40.0, 55.0]),
    ("Room", [35.0, 90.0, 3.0, 55.0, 60.0]),
    ("Hall", [45.0, 160.0, 4.0, 60.0, 75.0]),
    ("Mosque", [55.0, 240.0, 5.0, 65.0, 85.0]),
    ("Stadium", [55.0, 420.0, 4.0, 50.0, 40.0]),
    ("Cave", [65.0, 260.0, 7.0, 80.0, 70.0]),
    ("Canyon", [60.0, 700.0, 3.0, 40.0, 15.0]),
    ("Classic", [50.0, 280.0, 4.0, 35.0, 0.0]),
];

/// How loud: what somebody wants, rather than a number.
const LOUD: [(&str, f32); 4] = [("A little louder", 200.0), ("Loud", 350.0), ("Very loud", 600.0), ("The loudest", 1000.0)];

fn controls(ui: &mut Ui, t: &Theme, o: &mut Options) {
    switch(ui, t, "Echo – الصدى", &mut o.echo);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for (name, values) in ECHOES {
            let here = o.echo && [o.strength, o.delay, o.repeats, o.warmth, o.space] == values;
            let button = if here { Button::primary(name) } else { Button::secondary(name) };
            if button.size(Size::Sm).show(ui, t).clicked() {
                o.echo = true;
                [o.strength, o.delay, o.repeats, o.warmth, o.space] = values;
            }
        }
    });
    ui.add_enabled_ui(o.echo, |ui| {
        slider(ui, t, "القوة", &mut o.strength, 1.0, 100.0, "%");
        slider(ui, t, "المدة", &mut o.delay, 50.0, 1000.0, " ms");
        slider(ui, t, "التكرار", &mut o.repeats, 1.0, 10.0, "×");
        slider(ui, t, "الدفء", &mut o.warmth, 0.0, 100.0, "%");
        slider(ui, t, "المكان", &mut o.space, 0.0, 100.0, "%");
    });
    ui.add_space(4.0);
    ui.separator();
    ui.add_space(4.0);
    switch(ui, t, "Voice Amplifier – رفع الصوت", &mut o.amplifier);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for (name, percent) in LOUD {
            let button = if o.amplifier && o.percent == percent { Button::primary(name) } else { Button::secondary(name) };
            if button.size(Size::Sm).show(ui, t).clicked() {
                (o.amplifier, o.percent) = (true, percent);
            }
        }
    });
    ui.add_enabled_ui(o.amplifier, |ui| slider(ui, t, "المستوى", &mut o.percent, 100.0, 1000.0, "%"));
    slider(ui, t, "الوضوح", &mut o.clarity, 0.0, 100.0, "%");
}

fn switch(ui: &mut Ui, t: &Theme, label: &str, on: &mut bool) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).font(crate::style::medium(14.0)).color(t.header_primary));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let r = super::toggle_switch(ui, on, t);
            super::a11y(&r, egui::WidgetType::Checkbox, label);
        });
    });
}

/// A name, a slider, and the number to type yourself.
fn slider(ui: &mut Ui, t: &Theme, label: &str, value: &mut f32, min: f32, max: f32, unit: &'static str) {
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
    ui.painter().text(row.left_center(), Align2::LEFT_CENTER, label, FontId::proportional(13.0), if ui.is_enabled() { t.text_normal } else { t.text_muted });
    let track = Rect::from_min_max(pos2(row.left() + 54.0, row.top() + 1.0), pos2(row.right() - 74.0, row.bottom() - 1.0));
    let mut above = *value - min;
    if paint_slider_fmt(ui, t, ui.id().with(label), track, &mut above, max - min, |v| format!("{:.0}{unit}", v + min)).0 {
        *value = above + min;
    }
    let number = Rect::from_min_max(pos2(row.right() - 62.0, row.top()), row.max);
    let r = ui.put(number, egui::DragValue::new(value).range(min..=max).speed(0.0).fixed_decimals(0).suffix(unit));
    super::a11y(&r, egui::WidgetType::DragValue, label);
}
