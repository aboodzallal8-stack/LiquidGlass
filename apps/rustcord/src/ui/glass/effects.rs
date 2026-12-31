//! Discord's own effects on yourself, for your eyes only: the frame around your
//! picture, the effect over your profile and the plate behind your name. They
//! are what its shop has now, drawn as RustCord draws those of people who bought
//! them. Nothing is sent to Discord: others see you as before, until you get the
//! thing itself in the shop.

use super::model::Effects;
use crate::app::RustCord;
use crate::i18n::tr;
use crate::style::{medium, Theme};
use crate::ui::button::{Button, Size};
use crate::ui::settings::note;
use discord::commerce::{Shop, ShopProduct};
use discord::looks::Worn;
use discord::model::{AvatarDecoration, Collectibles, Id as Sku, Nameplate, User};
use eframe::egui::{self, pos2, vec2, Align2, CursorIcon, FontId, Rect, RichText, Sense, Stroke, TextEdit, Ui};
use serde_json::Value;
use std::collections::HashSet;
use std::sync::OnceLock;

/// Every profile effect Discord has had, bundled so the ones no longer in the
/// shop can still be worn (built from the community-kept list; see
/// THIRD_PARTY_NOTICES.md). Shaped like a `/collectibles-products` answer.
fn catalog() -> &'static Vec<Value> {
    static ALL: OnceLock<Vec<Value>> = OnceLock::new();
    ALL.get_or_init(|| serde_json::from_str(include_str!("../../../assets/glass/effects.json")).unwrap_or_default())
}

/// Avatar decorations Discord has had, gone ones too: (name, file). Kept by hand
/// by others (see THIRD_PARTY_NOTICES.md); the pictures come from Discord.
pub(super) fn decorations() -> &'static Vec<(String, String)> {
    static ALL: OnceLock<Vec<(String, String)>> = OnceLock::new();
    ALL.get_or_init(|| serde_json::from_str(include_str!("../../../assets/glass/decorations.json")).unwrap_or_default())
}

/// The shop's decorations (name, file), then all others known.
pub(super) fn every_decoration(shop: Option<&Shop>) -> Vec<(String, String)> {
    let shop = shop.map(|s| things(s, Kind::Decoration).iter().map(|t| (t.name.to_owned(), t.asset.to_owned())).collect::<Vec<_>>());
    let mut seen = HashSet::new();
    shop.into_iter().flatten().chain(decorations().iter().cloned()).filter(|d| seen.insert(d.1.clone())).collect()
}

/// The bundled effect `sku` as a product the effect player can read.
pub(crate) fn bundled_product(sku: Sku) -> Option<Value> {
    let want = sku.0.to_string();
    catalog().iter().find(|e| e["sku_id"].as_str() == Some(&want)).cloned()
}

/// As the shop counts them.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Kind {
    #[default]
    Decoration = 0,
    Effect = 1,
    Plate = 2,
}

const KINDS: [(Kind, &str); 3] = [(Kind::Decoration, "Around my picture"), (Kind::Effect, "Over my profile"), (Kind::Plate, "Behind my name")];

struct Thing<'a> {
    sku: Sku,
    name: &'a str,
    asset: &'a str,
    palette: &'a str,
    picture: Option<&'a str>,
}

/// The shop's things of one kind, each once: in bundles and other colours too.
fn things(shop: &Shop, kind: Kind) -> Vec<Thing<'_>> {
    fn add<'a>(p: &'a ShopProduct, kind: Kind, seen: &mut HashSet<Sku>, out: &mut Vec<Thing<'a>>) {
        for i in p.items.iter().filter(|i| i.kind == kind as u8) {
            let asset = i.asset.as_deref().unwrap_or_default();
            if (kind == Kind::Effect || !asset.is_empty()) && i.sku_id.0 != 0 && seen.insert(i.sku_id) {
                out.push(Thing { sku: i.sku_id, name: &p.name, asset, palette: i.palette.as_deref().unwrap_or_default(), picture: i.thumbnail.as_deref() });
            }
        }
        p.variants.iter().for_each(|v| add(v, kind, seen, out));
    }
    let (mut seen, mut out) = (HashSet::new(), Vec::new());
    if kind == Kind::Effect {
        for e in catalog() {
            if let Some(sku) = e["sku_id"].as_str().and_then(|s| s.parse().ok()).map(Sku) {
                if sku.0 != 0 && seen.insert(sku) {
                    out.push(Thing { sku, name: e["title"].as_str().unwrap_or_default(), asset: "", palette: "", picture: e["thumbnailPreviewSrc"].as_str() });
                }
            }
        }
    }
    shop.categories.iter().flat_map(|c| &c.products).for_each(|p| add(p, kind, &mut seen, &mut out));
    if kind == Kind::Decoration {
        let known: HashSet<&str> = out.iter().map(|t| t.asset).collect();
        let gone: Vec<Thing> = decorations().iter().filter(|d| !known.contains(d.1.as_str())).map(|(name, asset)| Thing { sku: Sku(0), name, asset, palette: "", picture: None }).collect();
        out.extend(gone);
    }
    out
}

fn on(e: &Effects, kind: Kind, thing: &Thing) -> bool {
    match kind {
        Kind::Decoration => e.decoration == thing.asset,
        Kind::Effect => e.effect == thing.sku.0,
        Kind::Plate => e.plate == thing.asset,
    }
}

fn put(e: &mut Effects, kind: Kind, thing: Option<&Thing>) {
    let text = |f: fn(&Thing) -> String| thing.map(f).unwrap_or_default();
    match kind {
        Kind::Decoration => e.decoration = text(|t| t.asset.to_owned()),
        Kind::Effect => e.effect = thing.map_or(0, |t| t.sku.0),
        Kind::Plate => (e.plate, e.palette) = (text(|t| t.asset.to_owned()), text(|t| t.palette.to_owned())),
    }
}

impl RustCord {
    /// What was picked, on you wherever you are drawn.
    pub(super) fn wear_effects(&self) {
        let (bio, own) = (&self.glass.look.bio, &self.glass.look.profile.effects);
        let worn = if super::active() {
            // The builder's go first, each where one was picked there.
            let e = if bio.apart { own } else { &bio.effects };
            let plate = if e.plate.is_empty() { own } else { e };
            Worn {
                decoration: if e.decoration.is_empty() { own } else { e }.decoration.clone(),
                plate: plate.plate.clone(),
                palette: plate.palette.clone(),
                effect: Sku(if e.effect == 0 { own.effect } else { e.effect }),
            }
        } else {
            Worn::default()
        };
        discord::looks::wear(self.store.me_id().unwrap_or_default(), &worn);
    }

    /// Your name and picture from the builder, wherever you are drawn. Every
    /// frame: who you are is only known some time after the look is.
    pub(super) fn wear_name(&self) {
        let bio = &self.glass.look.bio;
        let x = (super::active() && !bio.apart).then(|| self.store.me_id()).flatten().map(|me| {
            let name = Some(bio.display.trim().to_owned()).filter(|s| !s.is_empty());
            let pic = Some(bio.avatar.trim().to_owned()).filter(|s| s.starts_with("https://") || s.starts_with(crate::ui::person_look::SCHEME))
                // (Small pictures of people are never clips.)
                .filter(|s| super::net::ending(s) != "mp4");
            (me.0, name, None, pic)
        });
        if crate::ui::person_look::set_self_override(x) {
            crate::ui::person_look::apply(&self.prefs.looks);
        }
    }
}

/// Whether something was put on or off, and whether the shop is to be asked for.
pub(super) fn page(ui: &mut Ui, t: &Theme, e: &mut Effects, shop: &Option<Result<Shop, String>>, me: Option<&User>) -> (bool, bool) {
    let before = e.clone();
    super::control::subheading(ui, t, "Discord's effects on me");
    note(ui, t, "Try on anything from Discord's shop. Only you see it, on this computer: others see you as before. Every profile effect is here, past and present; frames are what the shop has now and older ones, nameplates what it has now.");
    ui.add_space(6.0);
    let qid = egui::Id::new("glass_effects_query");
    let mut query: String = ui.data(|d| d.get_temp(qid).unwrap_or_default());
    if ui.add(TextEdit::singleline(&mut query).hint_text(tr("Search")).desired_width(260.0).char_limit(40).margin(vec2(10.0, 7.0))).changed() {
        ui.data_mut(|d| d.insert_temp(qid, query.clone()));
    }
    ui.add_space(6.0);
    let id = egui::Id::new("glass_effects_kind");
    let mut kind = ui.data(|d| d.get_temp::<u8>(id)).map_or(Kind::default(), |k| KINDS[usize::from(k) % KINDS.len()].0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for (one, name) in KINDS {
            let b = if one == kind { Button::primary(name) } else { Button::secondary(name) };
            if b.size(Size::Sm).show(ui, t).clicked() {
                kind = one;
                ui.data_mut(|d| d.insert_temp(id, one as u8));
            }
        }
        let any = match kind {
            Kind::Decoration => !e.decoration.is_empty(),
            Kind::Effect => e.effect != 0,
            Kind::Plate => !e.plate.is_empty(),
        };
        if Button::secondary("Take it off").size(Size::Sm).enabled(any).show(ui, t).clicked() {
            put(e, kind, None);
        }
    });
    ui.add_space(8.0);
    match shop {
        Some(Ok(shop)) => {
            let q = query.trim().to_lowercase();
            let all: Vec<Thing> = things(shop, kind).into_iter().filter(|th| q.is_empty() || th.name.to_lowercase().contains(&q)).collect();
            grid(ui, t, e, kind, &all, me);
        }
        Some(Err(why)) => drop(ui.label(RichText::new(tr(why)).size(12.5).color(t.danger))),
        None => note(ui, t, "Getting Discord's shop…"),
    }
    ui.add_space(8.0);
    (*e != before, !matches!(shop, Some(Ok(_))))
}

fn grid(ui: &mut Ui, t: &Theme, e: &mut Effects, kind: Kind, all: &[Thing], me: Option<&User>) {
    if all.is_empty() {
        return note(ui, t, "The shop has none of these now.");
    }
    let size = match kind {
        Kind::Decoration => vec2(96.0, 104.0),
        Kind::Effect => vec2(112.0, 168.0),
        Kind::Plate => vec2(214.0, 62.0),
    };
    egui::ScrollArea::vertical().id_salt(("glass_effects", kind as u8)).max_height(360.0).auto_shrink([false, true]).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            for thing in all {
                let (rect, r) = ui.allocate_exact_size(size, Sense::click());
                if !ui.is_rect_visible(rect) {
                    continue;
                }
                let worn = on(e, kind, thing);
                ui.painter().rect_filled(rect, 10.0, if worn || r.hovered() { t.bg_selected } else { t.bg_hover });
                let inside = rect.shrink(6.0).with_max_y(rect.bottom() - 22.0);
                match kind {
                    Kind::Decoration => {
                        // (Someone without an id: nothing put on here is on them.)
                        let model = User { avatar_decoration_data: Some(AvatarDecoration { asset: thing.asset.into(), sku_id: None }), ..User::default() };
                        let round = Rect::from_center_size(inside.center(), vec2(54.0, 54.0));
                        if let Some(me) = me {
                            crate::ui::paint_avatar_round(ui, round, 27.0, Some(me.avatar_or_default(80)), "");
                        }
                        if let Some(uri) = crate::ui::decoration_uri(&model, r.hovered()) {
                            egui::Image::new(uri).paint_at(ui, round.expand(54.0 * 0.1));
                        }
                    }
                    Kind::Effect => {
                        if let Some(uri) = thing.picture.filter(|p| p.starts_with("https://")) {
                            crate::ui::paint_contained(ui, inside, egui::Image::new(uri));
                        }
                    }
                    Kind::Plate => {
                        let plate = Nameplate { asset: thing.asset.into(), palette: Some(thing.palette.into()), label: None, sku_id: None };
                        let model = User { collectibles: Some(Box::new(Collectibles { nameplate: Some(plate) })), ..User::default() };
                        crate::ui::paint_nameplate(ui, inside, 8.0, &model, crate::ui::Plate::MemberList, r.hovered(), worn, None);
                        let name = me.map_or("", |m| m.display_name());
                        ui.painter_at(inside).text(inside.left_center() + vec2(10.0, 0.0), Align2::LEFT_CENTER, name, medium(14.0), t.header_primary);
                    }
                }
                let mut job = egui::text::LayoutJob::simple_singleline(thing.name.to_owned(), FontId::proportional(11.5), t.text_normal);
                job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width() - 10.0);
                let g = ui.painter().layout_job(job);
                ui.painter().galley(pos2(rect.center().x - g.size().x / 2.0, rect.bottom() - 18.0), g, t.text_normal);
                if worn {
                    ui.painter().rect_stroke(rect, 10.0, Stroke::new(2.0_f32, t.accent));
                }
                r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, worn, thing.name));
                if r.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(thing.name).clicked() {
                    put(e, kind, Some(thing).filter(|_| !worn));
                }
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_shops_things_are_found_once_each_and_go_on_and_off() {
        let shop: Shop = serde_json::from_value(json!({ "categories": [
            { "products": [{ "name": "Fox", "type": 0, "items": [{ "type": 0, "sku_id": "5", "asset": "a_fox" }] }] },
            { "products": [{ "name": "All of it", "type": 1000, "items": [{ "type": 0, "sku_id": "5", "asset": "a_fox" }, { "type": 1, "sku_id": "6", "thumbnailPreviewSrc": "https://x" }, { "type": 0, "sku_id": "9" }],
                "variants": [{ "name": "Blue", "items": [{ "type": 2, "sku_id": "7", "asset": "nameplates/a/", "palette": "sky" }] }] }] },
        ] })).unwrap();
        let of = |k| things(&shop, k).iter().map(|t| t.sku.0).collect::<Vec<_>>();
        assert_eq!(of(Kind::Plate), vec![7]);
        // The shop's decorations first, then those that are gone from it, each once.
        let frames: Vec<_> = things(&shop, Kind::Decoration).iter().map(|t| t.asset.to_owned()).collect();
        assert!(frames[0] == "a_fox" && frames.len() == decorations().len() + 1 && frames.len() > 120);
        assert_eq!(frames.iter().collect::<HashSet<_>>().len(), frames.len());
        assert_eq!(every_decoration(Some(&shop)).len(), frames.len());
        // Effects are the whole bundled catalogue, with the shop's own added.
        let effects = of(Kind::Effect);
        assert!(effects.len() > 60 && effects.contains(&6) && !bundled_product(Sku(6)).is_some());
        assert!(bundled_product(Sku(effects[0])).is_some());
        let mut e = Effects::default();
        for kind in [Kind::Decoration, Kind::Effect, Kind::Plate] {
            let all = things(&shop, kind);
            put(&mut e, kind, all.first());
            assert!(on(&e, kind, &all[0]));
        }
        assert_eq!((e.decoration.as_str(), e.effect, e.plate.as_str(), e.palette.as_str()), ("a_fox", effects[0], "nameplates/a/", "sky"));
        put(&mut e, Kind::Plate, None);
        assert!(e.plate.is_empty() && e.palette.is_empty() && e.effect == effects[0]);
    }
}
