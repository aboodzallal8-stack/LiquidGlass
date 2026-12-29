//! Emoji that fall or fly around who talks, besides the shapes the shader
//! draws. The pictures are Twemoji's (CC BY 4.0, see THIRD_PARTY_NOTICES.md),
//! side by side in one file, so that they are there without a network.

use eframe::egui::{self, pos2, Rect};

/// Their code points, as Twemoji names its files, and what they show.
pub const ALL: [(&str, &str); 116] = [
    ("1f98a", "Fox"),
    ("1f43a", "Wolf"),
    ("1f42f", "Tiger"),
    ("1f981", "Lion"),
    ("1f43c", "Panda"),
    ("1f428", "Koala"),
    ("1f438", "Frog"),
    ("1f435", "Monkey"),
    ("1f984", "Unicorn"),
    ("1f409", "Dragon"),
    ("1f996", "T-Rex"),
    ("1f988", "Shark"),
    ("1f42c", "Dolphin"),
    ("1f419", "Octopus"),
    ("1f422", "Turtle"),
    ("1f427", "Penguin"),
    ("1f989", "Owl"),
    ("1f985", "Eagle"),
    ("1f99c", "Parrot"),
    ("1f41d", "Bee"),
    ("1f41e", "Ladybird"),
    ("1f577", "Spider"),
    ("1f982", "Scorpion"),
    ("1f40d", "Snake"),
    ("1f42a", "Camel"),
    ("1f40e", "Horse"),
    ("1f47b", "Ghost"),
    ("1f480", "Skull"),
    ("1f47d", "Alien"),
    ("1f47e", "Space invader"),
    ("1f916", "Robot"),
    ("1f383", "Pumpkin"),
    ("1f608", "Imp"),
    ("1f47a", "Goblin mask"),
    ("1f479", "Ogre mask"),
    ("1f921", "Clown"),
    ("1f60e", "Cool face"),
    ("1f602", "Tears of joy"),
    ("1f62d", "Crying"),
    ("1f621", "Angry"),
    ("1f60d", "Heart eyes"),
    ("1f976", "Freezing"),
    ("1f525", "Fire"),
    ("1f4a5", "Boom"),
    ("1f4a3", "Bomb"),
    ("1f4a8", "Dash"),
    ("1f4a6", "Splash"),
    ("1f4a2", "Anger mark"),
    ("1f4af", "Hundred"),
    ("2728", "Sparkles"),
    ("1f31f", "Glowing star"),
    ("1f320", "Falling star"),
    ("1f319", "Crescent"),
    ("1f31e", "Smiling sun"),
    ("1f30d", "Earth"),
    ("1fa90", "Ringed planet"),
    ("1f680", "Rocket"),
    ("1f6f8", "Flying saucer"),
    ("1f308", "Rainbow"),
    ("1f32a", "Tornado"),
    ("2744", "Ice crystal"),
    ("26c4", "Snowman"),
    ("1f5a4", "Black heart"),
    ("1f499", "Blue heart"),
    ("1f49c", "Purple heart"),
    ("1f49a", "Green heart"),
    ("1f49b", "Yellow heart"),
    ("1f90d", "White heart"),
    ("1f494", "Broken heart"),
    ("1f498", "Heart with arrow"),
    ("1f451", "Royal crown"),
    ("1f48e", "Diamond"),
    ("1f3c6", "Trophy"),
    ("1f947", "Gold medal"),
    ("1f4b0", "Money bag"),
    ("1f4b8", "Flying money"),
    ("1fa99", "Coin"),
    ("2694", "Crossed swords"),
    ("1f6e1", "Shield"),
    ("1f3f9", "Bow and arrow"),
    ("1f52e", "Crystal ball"),
    ("1fa84", "Magic wand"),
    ("1f3ae", "Gamepad"),
    ("1f579", "Joystick"),
    ("1f3b2", "Die"),
    ("1f3af", "Bullseye"),
    ("26bd", "Football"),
    ("1f3c0", "Basketball"),
    ("1f3a7", "Headphones"),
    ("1f3b8", "Guitar"),
    ("1f3b5", "Note"),
    ("1f339", "Red rose"),
    ("1f33b", "Sunflower"),
    ("1f33a", "Hibiscus"),
    ("1f940", "Wilted flower"),
    ("1f344", "Mushroom"),
    ("1f335", "Cactus"),
    ("1f334", "Palm"),
    ("1f340", "Lucky clover"),
    ("1f353", "Strawberry"),
    ("1f349", "Watermelon"),
    ("1f351", "Peach"),
    ("1f34b", "Lemon"),
    ("1f355", "Pizza"),
    ("1f354", "Burger"),
    ("1f369", "Doughnut"),
    ("1f36d", "Lollipop"),
    ("1f9c1", "Cupcake"),
    ("2615", "Coffee"),
    ("1f9cb", "Bubble tea"),
    ("1f381", "Gift"),
    ("1f388", "Party balloon"),
    ("1f389", "Party popper"),
    ("1f3ee", "Red lantern"),
    ("1f38f", "Koi streamer"),
    ("1f5ff", "Moai"),
];

/// How many are beside each other in the sheet, and how big each is.
const ACROSS: usize = 12;
const PX: u32 = 72;

fn sheet() -> image::RgbaImage {
    image::load_from_memory(include_bytes!("../../../assets/glass/stickers.png")).map(|i| i.to_rgba8()).unwrap_or_default()
}

fn index(code: &str) -> Option<usize> {
    ALL.iter().position(|s| s.0 == code)
}

/// The pictures of `codes` (those there are), `px` wide and high.
pub fn pictures(codes: &[String], px: u32) -> Vec<image::RgbaImage> {
    if codes.is_empty() {
        return Vec::new();
    }
    let sheet = sheet();
    let cut = |i: usize| image::imageops::crop_imm(&sheet, (i % ACROSS) as u32 * PX, (i / ACROSS) as u32 * PX, PX, PX).to_image();
    codes.iter().filter_map(|c| index(c)).map(|i| image::imageops::resize(&cut(i), px, px, image::imageops::FilterType::Triangle)).collect()
}

/// The whole sheet to pick from, and where the `i`th is in it. (Loaded the
/// first time the page is open.)
pub fn on_sheet(ctx: &egui::Context, i: usize) -> (egui::TextureId, Rect) {
    (kept(ctx, "glass-stickers", sheet), cell(i, ACROSS, ALL.len()))
}

/// How big the picture of a part of RustCord is (see [`part`]).
pub const PART: egui::Vec2 = egui::vec2(300.0, 180.0);

/// The picture of the `i`th of `Part::ALL`, for "Every part".
pub fn part(ctx: &egui::Context, i: usize) -> (egui::TextureId, Rect) {
    let load = || image::load_from_memory(include_bytes!("../../../assets/glass/parts.jpg")).map(|i| i.to_rgba8()).unwrap_or_default();
    (kept(ctx, "glass-parts", load), cell(i, 6, 18))
}

/// The texture `name`, made with `load` the first time.
fn kept(ctx: &egui::Context, name: &'static str, load: impl Fn() -> image::RgbaImage) -> egui::TextureId {
    let id = egui::Id::new(name);
    if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return t.id();
    }
    let s = load();
    let pixels = egui::ColorImage::from_rgba_unmultiplied([s.width() as usize, s.height() as usize], s.as_raw());
    let texture = ctx.load_texture(name, pixels, egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, texture.clone()));
    texture.id()
}

/// Where the `i`th of `all` is in a sheet of `across`.
fn cell(i: usize, across: usize, all: usize) -> Rect {
    let (w, h) = (across as f32, all.div_ceil(across) as f32);
    let (x, y) = ((i % across) as f32, (i / across) as f32);
    Rect::from_min_max(pos2(x / w, y / h), pos2((x + 1.0) / w, (y + 1.0) / h))
}

#[test]
fn every_sticker_has_a_picture() {
    let codes: Vec<String> = ALL.iter().map(|s| s.0.to_owned()).collect();
    let pictures = pictures(&codes, 32);
    assert_eq!(pictures.len(), ALL.len());
    for ((code, _), p) in ALL.iter().zip(&pictures) {
        assert!(p.pixels().filter(|p| p.0[3] > 128).count() > 60, "{code} is empty");
    }
}
