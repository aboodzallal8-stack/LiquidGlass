//! LiquidGlass: every surface of RustCord drawn as polished glass. RustCord's
//! own, no Vencord plugin.
//!
//! Like Dock, the client does the drawing (`ui::glass`); this holds the switch
//! and the look: what can be set, its limits, the built-in presets, and a look
//! as a line of text to share. The look is kept as JSON in one setting, so
//! that plugin profiles and backups carry it like any other setting.

use crate::{Category, Plugin, PluginMeta, SettingDef};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const ID: &str = "LiquidGlass";
/// The setting the look in use is kept in, and the one for saved presets.
pub const LOOK: &str = "look";
pub const PRESETS: &str = "presets";
/// The control centre's language: a locale, or nothing for RustCord's.
pub const LANGUAGE: &str = "language";
/// Presets of your own there can be.
pub const MAX_PRESETS: usize = 50;
/// People with a colour of their own there can be.
const MAX_PEOPLE: usize = 200;
/// The longest name a preset can have.
pub const MAX_NAME: usize = 40;

pub struct LiquidGlass;

impl Plugin for LiquidGlass {
    fn meta(&self) -> PluginMeta {
        PluginMeta {
            id: ID,
            name: "LiquidGlass",
            description: "Draws all of RustCord as liquid glass: real blur, refraction and light on every surface, menu and call. Opens its own control centre.",
            authors: &["RustCord"],
            vencord_equivalent: None,
            default_enabled: false,
            category: Category::Appearance,
        }
    }

    fn settings(&self) -> Vec<SettingDef> {
        vec![
            SettingDef::text(LOOK, "Look", "The glass, its light, colours and motion. Set in the control centre.", "", true),
            SettingDef::text(PRESETS, "Saved presets", "Your own presets. Managed in the control centre.", "", true),
            SettingDef::text(LANGUAGE, "Language", "The control centre's language.", "", true),
        ]
    }
}

pub type Rgb = [u8; 3];

/// The parts of RustCord that can be set by themselves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Part {
    TitleBar,
    Servers,
    Channels,
    Chat,
    Messages,
    MessageBox,
    UserPanel,
    Members,
    Controls,
    Menus,
    Dialogs,
    Profiles,
    Tooltips,
    Notifications,
    Pickers,
    Search,
    Settings,
    Calls,
}

impl Part {
    pub const ALL: [Part; 18] = [
        Part::TitleBar,
        Part::Servers,
        Part::Channels,
        Part::Chat,
        Part::Messages,
        Part::MessageBox,
        Part::UserPanel,
        Part::Members,
        Part::Controls,
        Part::Menus,
        Part::Dialogs,
        Part::Profiles,
        Part::Tooltips,
        Part::Notifications,
        Part::Pickers,
        Part::Search,
        Part::Settings,
        Part::Calls,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Part::TitleBar => "Title bar",
            Part::Servers => "Server list",
            Part::Channels => "Channel and DM list",
            Part::Chat => "Chat and pages",
            Part::Messages => "Cards in messages",
            Part::MessageBox => "Message box",
            Part::UserPanel => "Your panel",
            Part::Members => "Member list",
            Part::Controls => "Buttons and fields",
            Part::Menus => "Menus",
            Part::Dialogs => "Windows and dialogs",
            Part::Profiles => "Profiles",
            Part::Tooltips => "Tooltips",
            Part::Notifications => "Notifications",
            Part::Pickers => "Emoji, GIFs and stickers",
            Part::Search => "Search",
            Part::Settings => "Settings and plugins",
            Part::Calls => "Calls and screen sharing",
        }
    }
}

/// What one part has of its own; what is `None` follows the rest.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Own {
    /// Drawn plain, without glass.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub off: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tint: Option<Rgb>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opacity: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blur: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reflection: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub brightness: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub glow: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shadow: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub radius: Option<f32>,
}

/// What lies behind the glass.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Scene {
    /// Soft lights in four colours that drift.
    #[default]
    Aurora,
    /// The four colours in a line, at an angle.
    Gradient,
    /// The first colour.
    Solid,
    /// Slow waves, one before the other.
    Waves,
    /// A night sky with a nebula.
    Space,
    /// Blobs that melt into each other.
    Lava,
    /// Beams of light from above.
    Rays,
    /// Folds of cloth.
    Silk,
    /// The picture picked under Appearance, or a theme's wallpaper.
    Picture,
}

impl Scene {
    /// (The picture last: calls don't have it.)
    pub const ALL: [(Scene, &'static str); 9] = [
        (Scene::Aurora, "Aurora"),
        (Scene::Waves, "Waves"),
        (Scene::Space, "Space"),
        (Scene::Lava, "Lava lamp"),
        (Scene::Rays, "Light rays"),
        (Scene::Silk, "Silk"),
        (Scene::Gradient, "Gradient"),
        (Scene::Solid, "One colour"),
        (Scene::Picture, "Picture"),
    ];
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Background {
    pub scene: Scene,
    pub colors: [Rgb; 4],
    /// Degrees, 0 to 360.
    pub angle: f32,
    /// Percent.
    pub brightness: f32,
}

impl Default for Background {
    fn default() -> Self {
        Self { scene: Scene::Aurora, colors: [[22, 28, 64], [92, 72, 214], [24, 140, 190], [196, 74, 158]], angle: 135.0, brightness: 70.0 }
    }
}

/// What can fall (or rise) through RustCord. The shader draws them in this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Piece {
    Petal,
    Blossom,
    Leaf,
    Maple,
    Snow,
    Rain,
    Heart,
    Star,
    Sparkle,
    Bubble,
    Firefly,
    Ember,
    Confetti,
    Feather,
    Clover,
    Butterfly,
    Moon,
    Diamond,
    Note,
    Ghost,
    Balloon,
    Lantern,
    Fish,
    Planet,
    Paw,
    Crown,
    Bolt,
    Comet,
    Cat,
    Strawberry,
    Candy,
    Gift,
    Skull,
    Rocket,
    Dandelion,
    Sunflower,
    /// Pictures of your own ([`Falling::own`]).
    Own,
    Gem,
    Cherry,
    Sun,
    Cloud,
    Sword,
    Flame,
    Bat,
    Rose,
    Nova,
    Galaxy,
    Orb,
    Crystal,
    Ring,
    Wings,
    MoonStar,
    Atom,
    Plume,
    Infinity,
    Shuriken,
    Lotus,
}

impl Piece {
    pub const ALL: [(Piece, &'static str); 57] = [
        (Piece::Petal, "Sakura petals"),
        (Piece::Blossom, "Blossoms"),
        (Piece::Leaf, "Leaves"),
        (Piece::Maple, "Maple leaves"),
        (Piece::Snow, "Snow"),
        (Piece::Rain, "Rain"),
        (Piece::Heart, "Hearts"),
        (Piece::Star, "Stars"),
        (Piece::Sparkle, "Sparkles"),
        (Piece::Bubble, "Bubbles"),
        (Piece::Firefly, "Fireflies"),
        (Piece::Ember, "Embers"),
        (Piece::Confetti, "Confetti"),
        (Piece::Feather, "Feathers"),
        (Piece::Clover, "Clover"),
        (Piece::Butterfly, "Butterflies"),
        (Piece::Moon, "Moons"),
        (Piece::Diamond, "Diamonds"),
        (Piece::Note, "Music notes"),
        (Piece::Ghost, "Ghosts"),
        (Piece::Balloon, "Balloons"),
        (Piece::Lantern, "Lanterns"),
        (Piece::Fish, "Fish"),
        (Piece::Planet, "Planets"),
        (Piece::Paw, "Paw prints"),
        (Piece::Crown, "Crowns"),
        (Piece::Bolt, "Lightning"),
        (Piece::Comet, "Shooting stars"),
        (Piece::Cat, "Cats"),
        (Piece::Strawberry, "Strawberries"),
        (Piece::Candy, "Candy"),
        (Piece::Gift, "Gifts"),
        (Piece::Skull, "Skulls"),
        (Piece::Rocket, "Rockets"),
        (Piece::Dandelion, "Dandelions"),
        (Piece::Sunflower, "Sunflowers"),
        (Piece::Own, "Your pictures"),
        (Piece::Gem, "Gems"),
        (Piece::Cherry, "Cherries"),
        (Piece::Sun, "Suns"),
        (Piece::Cloud, "Clouds"),
        (Piece::Sword, "Swords"),
        (Piece::Flame, "Flames"),
        (Piece::Bat, "Bats"),
        (Piece::Rose, "Roses"),
        (Piece::Nova, "Novas"),
        (Piece::Galaxy, "Galaxies"),
        (Piece::Orb, "Magic orbs"),
        (Piece::Crystal, "Crystals"),
        (Piece::Ring, "Rune rings"),
        (Piece::Wings, "Angel wings"),
        (Piece::MoonStar, "Moon and star"),
        (Piece::Atom, "Atoms"),
        (Piece::Plume, "Phoenix feathers"),
        (Piece::Infinity, "Infinity"),
        (Piece::Shuriken, "Shuriken"),
        (Piece::Lotus, "Lotus"),
    ];
}

/// How the pieces are drawn. The shader counts them in this order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Style {
    /// As they are, without light of their own.
    #[default]
    Painted,
    /// Shining, with a halo.
    Glow,
    /// Only their outline, as a neon tube.
    Neon,
}

impl Style {
    pub const ALL: [(Style, &'static str); 3] = [(Style::Painted, "Plain"), (Style::Glow, "Shining"), (Style::Neon, "Neon")];
}

/// Where the pieces fall.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Place {
    /// Behind the glass, which blurs them.
    Behind,
    /// On the panels, under text and buttons.
    #[default]
    Inside,
    /// Over everything.
    Over,
}

impl Place {
    pub const ALL: [(Place, &'static str); 3] = [(Place::Inside, "In the glass, under text"), (Place::Behind, "Behind the glass, blurred"), (Place::Over, "Over everything")];
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Falling {
    pub on: bool,
    pub pieces: BTreeSet<Piece>,
    pub place: Place,
    /// Also behind calls.
    pub calls: bool,
    /// How many, in percent of [`Falling::MOST`].
    pub amount: f32,
    /// Percent; 100 is the usual.
    pub size: f32,
    pub speed: f32,
    /// 100 is still air; less blows left, more right.
    pub wind: f32,
    pub spin: f32,
    pub opacity: f32,
    /// How far the pointer pushes them out of its way.
    pub push: f32,
    /// How much the wind changes.
    pub gusts: f32,
    /// How much smaller, slower and fainter the far ones are.
    pub depth: f32,
    /// Everything goes up instead of down.
    pub rise: bool,
    /// (Not `style` in the file, nor `trail`: versions 2.1 to 2.3 wrote those for
    /// everybody, with what isn't the usual any more.)
    #[serde(rename = "drawn")]
    pub style: Style,
    /// They shoot down like stars, each with a tail of light.
    #[serde(rename = "tails")]
    pub trail: bool,
    /// A click throws some of them around.
    pub burst: bool,
    /// The pictures of your own among them: files in RustCord's `looks`
    /// folder. (Not shared with a look.)
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub own: Vec<String>,
    /// Emoji among them, by their code points.
    pub stickers: BTreeSet<String>,
    /// One colour for all instead of their own.
    pub tinted: bool,
    pub color: Rgb,
}

impl Falling {
    pub const MOST: f32 = 160.0;
    pub const MOST_OWN: usize = 8;
    pub const MOST_STICKERS: usize = 24;

    /// Nothing is picked to fall.
    pub fn is_empty(&self) -> bool {
        self.pieces.is_empty() && self.stickers.is_empty()
    }
}

impl Default for Falling {
    fn default() -> Self {
        Self { on: false, pieces: BTreeSet::from([Piece::Petal]), place: Place::Inside, calls: true, amount: 25.0, size: 100.0, speed: 100.0, wind: 130.0, spin: 100.0, opacity: 80.0, push: 50.0, gusts: 35.0, depth: 60.0, rise: false, style: Style::Painted, trail: false, burst: true, own: Vec::new(), stickers: BTreeSet::new(), tinted: false, color: [255, 170, 205] }
    }
}

/// The colour of people's tiles in calls.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Tiles {
    /// Their profile's.
    #[default]
    Theirs,
    /// The first colour, for all.
    One,
    /// One of the four, the same for the same person.
    Four,
}

impl Tiles {
    pub const ALL: [(Tiles, &'static str); 3] = [(Tiles::Theirs, "Their profile's"), (Tiles::One, "One for all"), (Tiles::Four, "Shared out of four")];
}

/// How somebody who talks stands out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Speaks {
    /// Their tile glows.
    #[default]
    Glow,
    /// It glows, and shapes fly around them.
    Shapes,
    /// It glows, and around their picture: rings that widen,
    Waves,
    /// a sound's bars,
    Bars,
    /// flames,
    Fire,
    /// lightning,
    Electric,
    /// a ring of all colours that turns,
    Rainbow,
    /// sparks that fly off,
    Sparks,
    /// a heartbeat,
    Pulse,
    /// a halo,
    Halo,
    /// a spiral,
    Spiral,
    /// dots on their ways round,
    Satellites,
    /// plasma,
    Plasma,
    /// smoke,
    Smoke,
    /// spikes of ice,
    Frost,
    /// a vortex,
    Vortex,
    /// a radar's beam,
    Radar,
    /// a sound's line,
    Wire,
    /// a comet and its tail,
    Comet,
    /// two strands,
    Dna,
    /// a shield of hexagons,
    Shield,
    /// water,
    Water,
    /// rays of the sun,
    Sun,
    /// pixels,
    Pixels,
    /// ink,
    Ink,
    /// stars,
    Stars,
    /// petals that open,
    Blossom,
    /// a broken picture,
    Glitch,
    /// lasers,
    Lasers,
    /// bubbles,
    Bubbles,
    /// runes,
    Chain,
    /// northern lights,
    Aurora,
    /// Only a ring.
    Ring,
    Nothing,
}

impl Speaks {
    pub const ALL: [(Speaks, &'static str); 34] = [
        (Speaks::Glow, "Glow"),
        (Speaks::Shapes, "Your shapes"),
        (Speaks::Waves, "Waves"),
        (Speaks::Bars, "Sound bars"),
        (Speaks::Fire, "Fire"),
        (Speaks::Electric, "Electric"),
        (Speaks::Rainbow, "Rainbow"),
        (Speaks::Sparks, "Sparks"),
        (Speaks::Pulse, "Heartbeat"),
        (Speaks::Halo, "Halo"),
        (Speaks::Spiral, "Spiral"),
        (Speaks::Satellites, "Satellites"),
        (Speaks::Plasma, "Plasma"),
        (Speaks::Smoke, "Smoke"),
        (Speaks::Frost, "Ice"),
        (Speaks::Vortex, "Vortex"),
        (Speaks::Radar, "Radar"),
        (Speaks::Wire, "Sound wave"),
        (Speaks::Comet, "Comet"),
        (Speaks::Dna, "Double helix"),
        (Speaks::Shield, "Energy shield"),
        (Speaks::Water, "Water"),
        (Speaks::Sun, "Sunrays"),
        (Speaks::Pixels, "Pixels"),
        (Speaks::Ink, "Ink"),
        (Speaks::Stars, "Twinkling stars"),
        (Speaks::Blossom, "Blossom"),
        (Speaks::Glitch, "Glitch"),
        (Speaks::Lasers, "Lasers"),
        (Speaks::Bubbles, "Bubbles"),
        (Speaks::Chain, "Rune ring"),
        (Speaks::Aurora, "Aurora ring"),
        (Speaks::Ring, "Only a ring"),
        (Speaks::Nothing, "No sign"),
    ];

    pub fn glows(self) -> bool {
        !matches!(self, Speaks::Ring | Speaks::Nothing)
    }

    /// The effect around the picture, as the shader counts them.
    pub fn effect(self) -> Option<u8> {
// (All but the two before them and the two after.)
        Self::ALL[2..Self::ALL.len() - 2].iter().position(|s| s.0 == self).map(|i| i as u8)
    }
}

/// Where a profile card's two colours come from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CardColors {
    /// The person's picture.
    #[default]
    Picture,
    /// The look.
    Look,
    /// [`ProfileLook::own`].
    Own,
    /// What the person picked on Discord.
    Theirs,
}

impl CardColors {
    pub const ALL: [(CardColors, &'static str); 4] = [(CardColors::Picture, "From the picture"), (CardColors::Look, "The look's colours"), (CardColors::Own, "Colours of your own"), (CardColors::Theirs, "As on Discord")];
}

/// A badge you make yourself, worn on your own card only (never a real Discord
/// badge). Its icon is an emoji or the https link of a picture.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomBadge {
    pub id: u64,
    pub name: String,
    pub icon: String,
    pub color: Rgb,
    pub tip: String,
    pub link: String,
    pub on: bool,
}

impl Default for CustomBadge {
    fn default() -> Self {
        Self { id: 0, name: String::new(), icon: "\u{2b50}".into(), color: [120, 110, 240], tip: String::new(), link: String::new(), on: true }
    }
}

/// A social link on the bio page: a known kind (youtube, github…) for its icon,
/// a label, and where it goes.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Social {
    pub kind: String,
    pub label: String,
    pub url: String,
}

/// A game on the bio page.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Game {
    pub name: String,
    pub image: String,
    pub username: String,
    pub url: String,
    pub about: String,
}

/// A project in the portfolio.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Work {
    pub title: String,
    pub image: String,
    pub about: String,
    pub url: String,
}

/// A link card on the bio page.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LinkCard {
    pub title: String,
    pub about: String,
    pub url: String,
    pub icon: String,
}

/// The parts of the bio page, in the order they are shown; leave one out to hide it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Section {
    About,
    Socials,
    Links,
    Games,
    Portfolio,
    Badges,
}

impl Section {
    pub const ALL: [(Section, &'static str); 6] = [
        (Section::About, "About"),
        (Section::Socials, "Socials"),
        (Section::Links, "Links"),
        (Section::Games, "Games"),
        (Section::Portfolio, "Portfolio"),
        (Section::Badges, "Badges"),
    ];
}

/// How the bio's card is laid out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BioLayout {
    /// The picture on the left, the name beside it.
    #[default]
    Side,
    /// The picture over the card's edge, all in the middle.
    Middle,
    /// No card at all: a large name on the background, the picture at the right.
    Open,
}

/// A widget of your own on your profile's Board: an application of yours at
/// Discord, whose data is this.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Board {
    /// The application's number.
    pub app: String,
    pub head: String,
    pub title: String,
    pub sub: String,
    pub text: String,
    pub picture: String,
    pub items: Vec<BoardItem>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BoardItem {
    pub title: String,
    pub text: String,
    pub icon: String,
}

impl Board {
    /// As many as Discord's grid has.
    pub const ITEMS: usize = 6;
}

/// What your small Discord cards (the account card and the popout) can do without.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CardPart {
    Banner,
    Status,
    Chips,
    About,
    Nitro,
    Clock,
    Bits,
    Song,
    Socials,
    Edit,
    Look,
    Presence,
    Badges,
    Orbs,
    Switch,
    CopyId,
}

/// The shape of those cards, in pixels. As it starts, they are Discord's.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Card {
    pub width: f32,
    pub banner: f32,
    pub picture: f32,
    /// How dark it is over the background (percent).
    pub dark: f32,
    /// Everything in the middle, not at the side.
    pub middle: bool,
    /// The rows of the account card as one row of icons.
    pub icons: bool,
    pub hidden: BTreeSet<CardPart>,
}

impl Card {
    pub const WIDTH: [f32; 2] = [260.0, 440.0];
    pub const BANNER: [f32; 2] = [50.0, 320.0];
    pub const PICTURE: [f32; 2] = [48.0, 140.0];

    fn checked(mut self) -> Self {
        let usual = Self::default();
        for (v, [least, most], or) in [(&mut self.width, Self::WIDTH, usual.width), (&mut self.banner, Self::BANNER, usual.banner), (&mut self.picture, Self::PICTURE, usual.picture), (&mut self.dark, [0.0, 100.0], usual.dark)] {
            *v = if v.is_finite() { v.clamp(least, most) } else { or };
        }
        self
    }

    pub fn shows(&self, part: CardPart) -> bool {
        !self.hidden.contains(&part)
    }
}

impl Default for Card {
    fn default() -> Self {
        Self { width: 300.0, banner: 105.0, picture: 80.0, dark: 50.0, middle: false, icons: false, hidden: BTreeSet::new() }
    }
}

/// How a clock shows the time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClockFace {
    #[default]
    Hands,
    Digits,
    Flip,
    Ring,
}

/// One of the clocks on the bio: its face, and the city it is of (empty: here).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClockLook {
    pub face: ClockFace,
    pub place: String,
}

/// What a small box on the bio is of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BitKind {
    #[default]
    Rank,
    Note,
    Countdown,
    Playing,
    Friends,
    Servers,
    Since,
}

/// A small box beside the clocks: a rank in a game, a note, days until something…
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bit {
    pub kind: BitKind,
    /// The game, the note's heading, or what is counted down to.
    pub title: String,
    /// The rank, the note, or the day (2027-01-31).
    pub text: String,
    /// An emoji or a picture's link.
    pub picture: String,
    /// How far within the rank (percent).
    pub points: f32,
}

/// What moves over the bio's background.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BioEffect {
    #[default]
    None,
    Snow,
    Rain,
    Stars,
}

/// Your own bio page, in the style of a one-link profile: edited here, saved on
/// this device, and exported as a standalone web page you host and share.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bio {
    pub username: String,
    pub display: String,
    pub about: String,
    pub avatar: String,
    pub banner: String,
    pub status: String,
    /// A picture's link for the page background, or empty for a colour wash.
    pub background: String,
    /// A song shown on the card, like the website's music player.
    pub song: String,
    pub artist: String,
    pub cover: String,
    /// The song itself (a sound file, here or on the web), or a page it is on.
    pub music: String,
    /// A clip of it that plays here when `music` is only a page, and of which song.
    pub clip: String,
    pub clip_of: String,
    /// Its words are shown while it plays.
    pub lyrics: bool,
    /// How loud the song is, in percent: its own, not another player's.
    pub volume: f32,
    pub accent: Rgb,
    pub accent2: Rgb,
    /// Discord's avatar decoration, profile effect and nameplate (only you see them).
    pub effects: Effects,
    /// Keep this profile in the builder: your Discord cards stay as they are.
    pub apart: bool,
    /// The shape of your Discord cards.
    pub card: Card,
    /// Discord's badges beside the name, by their ids.
    pub badges: BTreeSet<String>,
    /// Where you are, as you like to say it.
    pub place: String,
    /// What the card shows of itself: your Discord, and your time.
    pub discord: bool,
    pub clock: bool,
    pub clocks: Vec<ClockLook>,
    pub clock_24: bool,
    pub clock_date: bool,
    /// What stands beside the clocks.
    pub bits: Vec<Bit>,
    /// Servers you are in, to be shown.
    pub servers: Vec<u64>,
    pub boards: Vec<Board>,
    pub layout: BioLayout,
    pub effect: BioEffect,
    /// The name's font and effect, by Discord's numbers for them.
    pub font: u32,
    pub name_effect: u32,
    /// The line under the name is typed out, again and again.
    pub typing: bool,
    /// How solid the card is, how round, and how strong its edge (percent, px, percent).
    pub solid: f32,
    pub round: f32,
    pub edge: f32,
    /// Which part of a picture shows: from 0 to 100 across and down, and how
    /// near (100: all that fits).
    pub avatar_at: [f32; 3],
    pub banner_at: [f32; 3],
    pub background_at: [f32; 3],
    pub socials: Vec<Social>,
    pub games: Vec<Game>,
    pub works: Vec<Work>,
    pub links: Vec<LinkCard>,
    pub sections: Vec<Section>,
}

impl Bio {
    pub const MOST: usize = 24;
    pub const MIDDLE: [f32; 3] = [50.0, 50.0, 100.0];
    pub const ROUND: f32 = 40.0;
    pub const NEAR: f32 = 400.0;
    pub const CLOCKS: usize = 4;
    pub const BITS: usize = 8;
    pub const SERVERS: usize = 5;
    pub const BOARDS: usize = 4;
    /// With every amount within its limits (a look can be edited by hand).
    fn checked(mut self) -> Self {
        let within = |v: &mut f32, least: f32, most: f32, or: f32| *v = if v.is_finite() { v.clamp(least, most) } else { or };
        within(&mut self.solid, 0.0, 100.0, 45.0);
        within(&mut self.round, 0.0, Self::ROUND, 18.0);
        within(&mut self.edge, 0.0, 100.0, 60.0);
        for at in [&mut self.avatar_at, &mut self.banner_at, &mut self.background_at] {
            within(&mut at[0], 0.0, 100.0, 50.0);
            within(&mut at[1], 0.0, 100.0, 50.0);
            within(&mut at[2], 100.0, Self::NEAR, 100.0);
        }
        self.card = self.card.checked();
        self.clocks.truncate(Self::CLOCKS);
        self.bits.truncate(Self::BITS);
        self.servers.truncate(Self::SERVERS);
        self.boards.truncate(Self::BOARDS);
        self.boards.iter_mut().for_each(|b| b.items.truncate(Board::ITEMS));
        for bit in &mut self.bits {
            within(&mut bit.points, 0.0, 100.0, 0.0);
        }
        self
    }
    pub fn shows(&self, s: Section) -> bool {
        self.sections.contains(&s)
    }
}

impl Default for Bio {
    fn default() -> Self {
        Self {
            username: String::new(),
            display: String::new(),
            about: String::new(),
            avatar: String::new(),
            banner: String::new(),
            status: String::new(),
            background: String::new(),
            song: String::new(),
            artist: String::new(),
            cover: String::new(),
            music: String::new(),
            clip: String::new(),
            clip_of: String::new(),
            lyrics: true,
            volume: 80.0,
            accent: [255, 255, 255],
            accent2: [14, 14, 18],
            effects: Effects::default(),
            apart: false,
            card: Card::default(),
            badges: BTreeSet::new(),
            place: String::new(),
            discord: true,
            clock: true,
            clocks: vec![ClockLook::default()],
            clock_24: false,
            clock_date: true,
            bits: Vec::new(),
            servers: Vec::new(),
            boards: Vec::new(),
            layout: BioLayout::Side,
            effect: BioEffect::None,
            font: 11,
            name_effect: 6,
            typing: true,
            solid: 45.0,
            round: 18.0,
            edge: 60.0,
            avatar_at: Self::MIDDLE,
            banner_at: Self::MIDDLE,
            background_at: Self::MIDDLE,
            socials: Vec::new(),
            games: Vec::new(),
            works: Vec::new(),
            links: Vec::new(),
            sections: Section::ALL.iter().map(|s| s.0).collect(),
        }
    }
}

/// Profile cards. (Only you see them so.)
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProfileLook {
    pub on: bool,
    /// Other people's too, not only yours.
    pub everyone: bool,
    pub colors: CardColors,
    pub own: [Rgb; 2],
    /// How much of them the card shows.
    pub strength: f32,
    /// Pixels.
    pub corner: f32,
    /// The picture: 100 is a circle, 0 a square.
    pub round: f32,
    /// The ring around it, in pixels.
    pub ring: f32,
    pub falling: bool,
    /// Your own card says how far the next Nitro badge is.
    pub countdown: bool,
    /// Badges you wear on your own card, by their names in the app's list.
    /// (Not shared with a look.)
    pub badges: BTreeSet<String>,
    /// Badges you made yourself, worn on your own card. (Not shared.)
    pub custom: Vec<CustomBadge>,
    /// Discord's effects that you see on yourself. (Not shared either.)
    pub effects: Effects,
}

/// Things of Discord's shop, tried on for this computer only: each by its file
/// or its number there, empty or 0 for one's own.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Effects {
    pub decoration: String,
    pub plate: String,
    pub palette: String,
    pub effect: u64,
}

impl ProfileLook {
    pub const CORNER: f32 = 28.0;
    pub const RING: f32 = 8.0;
    const BADGES: usize = 64;
}

impl Default for ProfileLook {
    fn default() -> Self {
        Self { on: true, everyone: false, colors: CardColors::Picture, own: [[96, 84, 230], [220, 80, 160]], strength: 45.0, corner: 16.0, round: 100.0, ring: 3.0, falling: true, countdown: true, badges: BTreeSet::new(), custom: Vec::new(), effects: Effects::default() }
    }
}

/// Mentions in chat, where they have colours of their own.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mentions {
    pub on: bool,
    /// The name with its @, and what lies under it.
    pub text: Rgb,
    pub chip: Rgb,
    pub strength: f32,
    /// Pixels.
    pub round: f32,
    /// The message that mentions you.
    pub row: Rgb,
    pub row_strength: f32,
}

impl Mentions {
    pub const ROUND: f32 = 10.0;
}

impl Default for Mentions {
    fn default() -> Self {
        Self { on: false, text: [214, 220, 255], chip: [110, 120, 255], strength: 34.0, round: 5.0, row: [240, 177, 50], row_strength: 14.0 }
    }
}

/// How shapes go around who talks, as the shader counts them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Dance {
    #[default]
    Round,
    Out,
    Spiral,
    Rise,
    Bounce,
    Swing,
}

impl Dance {
    pub const ALL: [(Dance, &'static str); 6] = [(Dance::Round, "Round them"), (Dance::Out, "Flying off"), (Dance::Spiral, "In a spiral"), (Dance::Rise, "Rising"), (Dance::Bounce, "Bouncing"), (Dance::Swing, "Swinging")];
}

/// How often what falls is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Frames {
    Calm,
    #[default]
    Smooth,
    /// As often as the display takes one.
    Full,
}

impl Frames {
    pub const ALL: [(Frames, &'static str); 3] = [(Frames::Calm, "30 a second"), (Frames::Smooth, "60 a second"), (Frames::Full, "All the display can")];

    /// Milliseconds from one to the next.
    pub fn every(self) -> u64 {
        match self {
            Frames::Calm => 33,
            Frames::Smooth => 16,
            Frames::Full => 4,
        }
    }
}

/// How finely what lies behind the glass is kept.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Detail {
    Low,
    #[default]
    Balanced,
    Full,
}

impl Detail {
    pub const ALL: [(Detail, &'static str); 3] = [(Detail::Low, "Lightest"), (Detail::Balanced, "Balanced"), (Detail::Full, "Finest")];

    /// One pixel kept for this many of the window's, each way.
    pub fn divisor(self) -> u32 {
        match self {
            Detail::Low => 4,
            Detail::Balanced => 2,
            Detail::Full => 1,
        }
    }
}

/// A theme's colours, for [`Look::wear`].
#[derive(Clone, Copy, Debug)]
pub struct Worn {
    pub chat: Rgb,
    pub side: Rgb,
    pub text: Rgb,
    pub accent: Rgb,
    pub link: Rgb,
    /// It brings a picture to lie behind everything.
    pub picture: bool,
}

/// The whole look. Amounts are percent unless they say otherwise.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    // Glass
    pub tint: Rgb,
    /// How much of the tint covers what lies behind (100 is solid).
    pub opacity: f32,
    /// Pixels.
    pub blur: f32,
    pub brightness: f32,
    pub saturation: f32,
    /// A second tint across each surface, how much of it, and its angle.
    pub tint2: Rgb,
    pub gradient: f32,
    pub gradient_angle: f32,
    /// How round corners are, in percent of what they are without the plugin.
    pub radius: f32,
    // Light
    pub reflection: f32,
    pub refraction: f32,
    /// Colours come apart at the edges.
    pub dispersion: f32,
    /// The bright line around glass.
    pub border: f32,
    /// How far in from its edge the glass is rounded: 50 is the usual.
    pub thickness: f32,
    /// The shine on its upper half.
    pub gloss: f32,
    /// Where the light comes from, in degrees.
    pub light: f32,
    /// How much the edges and the glow run through all colours.
    pub rainbow: f32,
    pub glow_color: Rgb,
    pub glow: f32,
    /// Pixels.
    pub glow_size: f32,
    pub shadow: f32,
    // Colours
    pub accent: Rgb,
    pub text: Rgb,
    pub background: Background,
    pub calls: Background,
    pub tiles: Tiles,
    pub tile_colors: [Rgb; 4],
    /// How much of its colour a tile has.
    pub tile_strength: f32,
    pub speaks: Speaks,
    pub speaking: Rgb,
    /// The shapes that fly around who talks.
    pub speaks_with: BTreeSet<Piece>,
    /// How far the effect around who talks reaches, in percent.
    pub speaks_size: f32,
    pub speaks_speed: f32,
    pub speaks_stickers: BTreeSet<String>,
    /// What is written over who talks, one after another; `{name}` is theirs.
    pub speaks_words: Vec<String>,
    pub speaks_dance: Dance,
    /// How fast the accent and the light go through all colours; 0: not.
    pub cycle: f32,
    pub profile: ProfileLook,
    /// Your own bio page (a one-link profile), device-only.
    pub bio: Bio,
    pub mentions: Mentions,
    /// Colours picked for people, by their id. (Not shared with a look.)
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub people: BTreeMap<u64, Rgb>,
    pub falling: Falling,
    // Motion
    /// 100 is as fast as without the plugin.
    pub speed: f32,
    pub reflections: bool,
    pub refracts: bool,
    pub glows: bool,
    pub shadows: bool,
    /// Light follows the pointer.
    pub follow_pointer: bool,
    /// A gleam wanders over the glass, and the aurora drifts.
    pub ambient: bool,
    /// It all keeps moving while another window is the active one.
    pub away: bool,
    pub magnetic: bool,
    /// The highlight under the pointer flows from one row to the next.
    pub morph: bool,
    pub pages: bool,
    /// Your panel hovers very slightly.
    pub floating: bool,
    /// Calls get their own background instead of black.
    pub call_scene: bool,
    // Performance
    pub detail: Detail,
    pub frames: Frames,
    /// Frames for the pointer's light at the display's own rate.
    pub smooth: bool,
    /// Each part's own values.
    pub parts: BTreeMap<Part, Own>,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            tint: [18, 20, 36],
            opacity: 34.0,
            blur: 22.0,
            brightness: 100.0,
            saturation: 135.0,
            tint2: [120, 130, 255],
            gradient: 8.0,
            gradient_angle: 120.0,
            radius: 150.0,
            reflection: 72.0,
            refraction: 75.0,
            dispersion: 35.0,
            border: 62.0,
            thickness: 60.0,
            gloss: 40.0,
            light: 315.0,
            rainbow: 0.0,
            glow_color: [140, 160, 255],
            glow: 22.0,
            glow_size: 14.0,
            shadow: 70.0,
            accent: [104, 116, 255],
            text: [240, 242, 250],
            background: Background::default(),
            calls: Background { colors: [[10, 12, 28], [60, 50, 170], [16, 100, 140], [130, 44, 130]], brightness: 55.0, ..Background::default() },
            tiles: Tiles::Theirs,
            tile_colors: [[92, 72, 214], [24, 140, 190], [196, 74, 158], [40, 160, 110]],
            tile_strength: 28.0,
            speaks: Speaks::Glow,
            speaking: [140, 160, 255],
            speaks_with: BTreeSet::from([Piece::Heart, Piece::Sparkle]),
            speaks_size: 100.0,
            speaks_speed: 100.0,
            speaks_stickers: BTreeSet::new(),
            speaks_words: vec!["{name} is talking".into()],
            speaks_dance: Dance::Round,
            cycle: 0.0,
            profile: ProfileLook::default(),
            bio: Bio::default(),
            mentions: Mentions::default(),
            people: BTreeMap::new(),
            falling: Falling::default(),
            speed: 100.0,
            reflections: true,
            refracts: true,
            glows: true,
            shadows: true,
            follow_pointer: true,
            ambient: true,
            away: true,
            magnetic: true,
            morph: true,
            pages: true,
            floating: false,
            call_scene: true,
            detail: Detail::Balanced,
            frames: Frames::Smooth,
            smooth: false,
            parts: BTreeMap::from([
                (Part::Chat, Own { opacity: Some(52.0), ..Own::default() }),
                (Part::Dialogs, Own { opacity: Some(50.0), ..Own::default() }),
                (Part::Settings, Own { opacity: Some(60.0), ..Own::default() }),
                (Part::Tooltips, Own { opacity: Some(55.0), ..Own::default() }),
            ]),
        }
    }
}

/// `v` within `0..=max`; what isn't a number becomes `other`.
fn within(v: &mut f32, max: f32, other: f32) {
    *v = if v.is_finite() { v.clamp(0.0, max) } else { other };
}

/// The largest value each amount can have. (The control centre's sliders end there too.)
pub mod most {
    pub const PERCENT: f32 = 100.0;
    pub const BLUR: f32 = 80.0;
    pub const BRIGHTNESS: f32 = 200.0;
    pub const SATURATION: f32 = 250.0;
    pub const RADIUS: f32 = 300.0;
    pub const DEGREES: f32 = 360.0;
    pub const GLOW_SIZE: f32 = 40.0;
    pub const SPEED: f32 = 300.0;
}

/// What a look given as text begins with.
const PREFIX: &str = "rustcord-glass:";
/// Longer text isn't a look.
const MAX_TEXT: usize = 32 * 1024;

impl Look {
    pub const MOST_WORDS: usize = 24;
    pub const LONGEST_WORDS: usize = 40;

    /// With every amount within its limits: a look can come from anybody.
    pub fn checked(mut self) -> Self {
        let d = Self::default();
        within(&mut self.opacity, most::PERCENT, d.opacity);
        within(&mut self.blur, most::BLUR, d.blur);
        within(&mut self.brightness, most::BRIGHTNESS, d.brightness);
        within(&mut self.saturation, most::SATURATION, d.saturation);
        within(&mut self.gradient, most::PERCENT, d.gradient);
        within(&mut self.gradient_angle, most::DEGREES, d.gradient_angle);
        within(&mut self.radius, most::RADIUS, d.radius);
        within(&mut self.reflection, most::PERCENT, d.reflection);
        within(&mut self.refraction, most::PERCENT, d.refraction);
        within(&mut self.dispersion, most::PERCENT, d.dispersion);
        within(&mut self.border, most::PERCENT, d.border);
        within(&mut self.light, most::DEGREES, d.light);
        within(&mut self.glow, most::PERCENT, d.glow);
        within(&mut self.glow_size, most::GLOW_SIZE, d.glow_size);
        within(&mut self.shadow, most::PERCENT, d.shadow);
        within(&mut self.speed, most::SPEED, d.speed);
        within(&mut self.thickness, most::PERCENT, d.thickness);
        within(&mut self.rainbow, most::PERCENT, d.rainbow);
        within(&mut self.gloss, most::PERCENT, d.gloss);
        within(&mut self.tile_strength, most::PERCENT, d.tile_strength);
        let (f, usual) = (&mut self.falling, d.falling);
        within(&mut f.amount, most::PERCENT, usual.amount);
        within(&mut f.size, most::SPEED, usual.size);
        within(&mut f.speed, most::SPEED, usual.speed);
        within(&mut f.wind, most::BRIGHTNESS, usual.wind);
        within(&mut f.spin, most::SPEED, usual.spin);
        within(&mut f.opacity, most::PERCENT, usual.opacity);
        f.own.retain(|name| !name.is_empty() && !name.starts_with('.') && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.')));
        f.own.truncate(Falling::MOST_OWN);
        within(&mut f.push, most::PERCENT, usual.push);
        within(&mut f.gusts, most::PERCENT, usual.gusts);
        within(&mut f.depth, most::PERCENT, usual.depth);
        within(&mut self.speaks_size, 200.0, d.speaks_size);
        within(&mut self.speaks_speed, most::SPEED, d.speaks_speed);
        within(&mut self.cycle, most::PERCENT, d.cycle);
        for set in [&mut self.falling.stickers, &mut self.speaks_stickers] {
            set.retain(|s| s.len() <= 16);
            while set.len() > Falling::MOST_STICKERS {
                set.pop_last();
            }
        }
        within(&mut self.bio.volume, most::PERCENT, d.bio.volume);
        self.speaks_words.retain(|w| !w.trim().is_empty() && w.chars().count() <= Self::LONGEST_WORDS);
        self.speaks_words.truncate(Self::MOST_WORDS);
        let (p, usual) = (&mut self.profile, d.profile);
        within(&mut p.strength, most::PERCENT, usual.strength);
        within(&mut p.corner, ProfileLook::CORNER, usual.corner);
        within(&mut p.round, most::PERCENT, usual.round);
        within(&mut p.ring, ProfileLook::RING, usual.ring);
        p.badges.retain(|b| b.len() <= 48);
        // (They become part of an address.)
        self.bio = std::mem::take(&mut self.bio).checked();
        for (text, slash) in [(&mut self.bio.effects.decoration, false), (&mut self.bio.effects.plate, true), (&mut self.bio.effects.palette, false), (&mut p.effects.decoration, false), (&mut p.effects.plate, true), (&mut p.effects.palette, false)] {
            if text.len() > 160 || !text.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-') || slash && c == '/') {
                text.clear();
            }
        }
        while p.badges.len() > ProfileLook::BADGES {
            p.badges.pop_last();
        }
        let (m, usual) = (&mut self.mentions, d.mentions);
        within(&mut m.strength, most::PERCENT, usual.strength);
        within(&mut m.round, Mentions::ROUND, usual.round);
        within(&mut m.row_strength, most::PERCENT, usual.row_strength);
        while self.people.len() > MAX_PEOPLE {
            self.people.pop_first();
        }
        for b in [&mut self.background, &mut self.calls] {
            within(&mut b.angle, most::DEGREES, 0.0);
            within(&mut b.brightness, most::PERCENT, 70.0);
        }
        for own in self.parts.values_mut() {
            for (v, max) in [
                (&mut own.opacity, most::PERCENT),
                (&mut own.blur, most::BLUR),
                (&mut own.reflection, most::PERCENT),
                (&mut own.brightness, most::BRIGHTNESS),
                (&mut own.glow, most::PERCENT),
                (&mut own.shadow, most::PERCENT),
                (&mut own.radius, most::RADIUS),
            ] {
                *v = v.filter(|v| v.is_finite()).map(|v| v.clamp(0.0, max));
            }
        }
        self.parts.retain(|_, own| *own != Own::default());
        self
    }

    /// The look saved as `json` (the one it starts with, for nothing saved or
    /// something that isn't a look).
    pub fn from_json(json: &str) -> Self {
        let Ok(mut look) = serde_json::from_str::<Self>(json) else { return Self::default() };
        // (Saved before there was a choice: that light was green, or off.)
        if !json.contains("\"speaks\"") {
            if look.speaking == [40, 220, 130] {
                look.speaking = Self::default().speaking;
            }
            if json.contains("\"voice_light\":false") {
                look.speaks = Speaks::Ring;
            }
        }
        look.checked()
    }

    /// A palette (as in [`PALETTES`]) on everything: the glass, the light, the
    /// backgrounds, calls and their tiles, who talks, mentions and profiles.
    pub fn paint(&mut self, [dark, main, second, third]: [Rgb; 4]) {
        let mix = |a: Rgb, b: Rgb, k: f32| [0, 1, 2].map(|i| (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * k).round() as u8);
        let luma = |c: Rgb| 0.299 * f32::from(c[0]) + 0.587 * f32::from(c[1]) + 0.114 * f32::from(c[2]);
        // (White is written on it.)
        let accent = if luma(main) > 150.0 { mix(main, [0; 3], 1.0 - 150.0 / luma(main)) } else { main };
        self.tint = mix(dark, main, 0.12);
        self.tint2 = second;
        self.accent = accent;
        self.text = mix([236, 238, 246], second, 0.10);
        self.glow_color = second;
        for b in [&mut self.background, &mut self.calls] {
            b.colors = [dark, main, second, third];
            if matches!(b.scene, Scene::Picture | Scene::Solid) {
                b.scene = Scene::Aurora;
            }
        }
        for own in self.parts.values_mut() {
            own.tint = None;
        }
        self.parts.retain(|_, own| *own != Own::default());
        self.tiles = Tiles::Four;
        self.tile_colors = [main, third, second, mix(main, third, 0.5)];
        self.speaking = if luma(second) > luma(main) { second } else { main };
        self.falling.color = second;
        self.profile.own = [main, second];
        self.mentions = Mentions { on: true, chip: main, text: mix(second, [255; 3], 0.55), row: second, ..self.mentions };
    }

    /// The accent and the light `turn` (0 to 1) further through all colours.
    pub fn turned(&self, turn: f32) -> Look {
        let mut look = self.clone();
        for c in [&mut look.accent, &mut look.glow_color, &mut look.tint2, &mut look.speaking] {
            let (h, s, l) = hsl(*c);
            *c = from_hsl(h + turn, s.max(0.45), l);
        }
        look
    }

    /// The look in a theme's colours. How clear the glass is stays.
    pub fn wear(&mut self, t: &Worn) {
        let luma = |c: Rgb| 0.299 * f32::from(c[0]) + 0.587 * f32::from(c[1]) + 0.114 * f32::from(c[2]);
        let mix = |a: Rgb, b: Rgb, k: f32| [0, 1, 2].map(|i| (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * k).round() as u8);
        // (Glass is dark here: a light theme keeps its hues only.)
        let dark = |c: Rgb| if luma(c) > 90.0 { mix(c, [0; 3], 1.0 - 60.0 / luma(c)) } else { c };
        let (behind, side) = (dark(t.chat), dark(t.side));
        self.tint = behind;
        self.tint2 = t.accent;
        self.accent = t.accent;
        self.text = if luma(t.text) - luma(behind) < 95.0 { mix(t.text, [255; 3], 0.75) } else { t.text };
        self.glow_color = t.accent;
        self.speaking = t.accent;
        self.profile.own = [t.accent, t.link];
        self.opacity = self.opacity.max(if t.picture { 38.0 } else { 50.0 });
        for own in self.parts.values_mut() {
            own.tint = None;
        }
        self.parts.retain(|_, own| *own != Own::default());
        let colors = [mix(side, t.accent, 0.38), mix(behind, t.accent, 0.16), mix(side, t.link, 0.30), behind];
        self.background.colors = colors;
        self.calls.colors = colors;
        self.background.scene = match self.background.scene {
            _ if t.picture => Scene::Picture,
            Scene::Picture => Scene::Aurora,
            other => other,
        };
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// The look as text for somebody else.
    pub fn to_text(&self) -> String {
        // (Who you gave a colour to is nobody else's business.)
        format!("{PREFIX}{}", Self { people: BTreeMap::new(), falling: Falling { own: Vec::new(), ..self.falling.clone() }, profile: ProfileLook { badges: BTreeSet::new(), custom: Vec::new(), effects: Effects::default(), ..self.profile.clone() }, bio: Bio::default(), ..self.clone() }.to_json())
    }

    /// A look somebody sent, or a file's: None if it isn't one.
    pub fn from_text(text: &str) -> Option<Self> {
        if text.len() > MAX_TEXT {
            return None;
        }
        // (Copied out of a message, it may have text around it.)
        let json = &text[text.find(PREFIX)? + PREFIX.len()..];
        let look = serde_json::Deserializer::from_str(json).into_iter::<Self>().next()?.ok()?;
        let look = look.checked();
        Some(Self { people: BTreeMap::new(), profile: ProfileLook { badges: BTreeSet::new(), effects: Effects::default(), ..look.profile.clone() }, bio: Bio::default(), ..look })
    }

    /// How clear the glass is, in one go: its amounts, not its colours.
    pub fn finish(&mut self, f: &Finish) {
        (self.opacity, self.blur, self.reflection, self.refraction, self.dispersion, self.border, self.thickness, self.gloss) = (f.opacity, f.blur, f.reflection, f.refraction, f.dispersion, f.border, f.thickness, f.gloss);
        // (Where there is much to read, a little less clear.)
        for (part, more) in [(Part::Chat, 18.0), (Part::Dialogs, 16.0), (Part::Settings, 26.0), (Part::Tooltips, 21.0)] {
            self.parts.entry(part).or_default().opacity = Some((f.opacity + more).min(100.0));
        }
    }

    /// The part's own value where it has one, else the look's.
    pub fn own(&self, part: Part) -> Own {
        let own = self.parts.get(&part).cloned().unwrap_or_default();
        Own {
            off: own.off,
            tint: own.tint.or(Some(self.tint)),
            opacity: own.opacity.or(Some(self.opacity)),
            blur: own.blur.or(Some(self.blur)),
            reflection: own.reflection.or(Some(self.reflection)),
            brightness: own.brightness.or(Some(self.brightness)),
            glow: own.glow.or(Some(self.glow)),
            shadow: own.shadow.or(Some(self.shadow)),
            radius: own.radius.or(Some(self.radius)),
        }
    }
}

/// See [`Look::finish`].
pub struct Finish {
    pub name: &'static str,
    opacity: f32,
    blur: f32,
    reflection: f32,
    refraction: f32,
    dispersion: f32,
    border: f32,
    thickness: f32,
    gloss: f32,
}

pub const FINISHES: [Finish; 4] = [
    Finish { name: "Frosted", opacity: 50.0, blur: 48.0, reflection: 50.0, refraction: 45.0, dispersion: 15.0, border: 50.0, thickness: 45.0, gloss: 20.0 },
    Finish { name: "Liquid", opacity: 34.0, blur: 22.0, reflection: 72.0, refraction: 75.0, dispersion: 35.0, border: 62.0, thickness: 60.0, gloss: 40.0 },
    Finish { name: "Clear", opacity: 20.0, blur: 10.0, reflection: 82.0, refraction: 90.0, dispersion: 50.0, border: 70.0, thickness: 75.0, gloss: 55.0 },
    Finish { name: "Crystal", opacity: 10.0, blur: 3.0, reflection: 100.0, refraction: 100.0, dispersion: 80.0, border: 85.0, thickness: 100.0, gloss: 75.0 },
];

/// Four colours that go together, for a background or people's tiles.
pub const PALETTES: [(&str, [Rgb; 4]); 60] = [
    ("Aurora", [[22, 28, 64], [92, 72, 214], [24, 140, 190], [196, 74, 158]]),
    ("Sakura", [[62, 26, 52], [244, 140, 180], [255, 190, 210], [150, 90, 190]]),
    ("Sunset", [[48, 18, 58], [240, 90, 80], [255, 160, 70], [160, 50, 140]]),
    ("Ocean", [[4, 24, 52], [10, 110, 180], [30, 190, 200], [40, 70, 170]]),
    ("Forest", [[8, 30, 22], [30, 120, 70], [120, 170, 60], [16, 90, 90]]),
    ("Galaxy", [[8, 6, 28], [90, 40, 190], [200, 60, 180], [30, 70, 200]]),
    ("Fire", [[36, 8, 8], [220, 50, 20], [255, 150, 30], [140, 16, 50]]),
    ("Ice", [[14, 32, 54], [120, 190, 240], [190, 230, 250], [90, 120, 220]]),
    ("Candy", [[60, 20, 70], [255, 110, 190], [110, 200, 255], [255, 210, 120]]),
    ("Neon", [[8, 8, 20], [255, 20, 150], [0, 230, 255], [130, 60, 255]]),
    ("Gold", [[30, 22, 8], [214, 160, 50], [255, 214, 120], [130, 80, 20]]),
    ("Lavender", [[34, 26, 60], [160, 130, 240], [210, 180, 250], [110, 110, 210]]),
    ("Mint", [[10, 40, 40], [90, 220, 180], [170, 240, 210], [50, 150, 170]]),
    ("Peach", [[60, 28, 30], [255, 160, 130], [255, 205, 170], [220, 110, 130]]),
    ("Blood moon", [[20, 4, 10], [150, 14, 30], [220, 60, 50], [70, 10, 60]]),
    ("Toxic", [[10, 20, 8], [120, 230, 30], [30, 160, 80], [200, 240, 60]]),
    ("Royal", [[14, 10, 50], [70, 50, 200], [220, 170, 60], [110, 40, 150]]),
    ("Coffee", [[28, 18, 14], [130, 86, 56], [200, 156, 110], [90, 56, 50]]),
    ("Desert", [[52, 32, 24], [214, 140, 80], [240, 190, 130], [150, 80, 90]]),
    ("Autumn", [[40, 18, 10], [200, 80, 24], [230, 150, 40], [130, 40, 30]]),
    ("Bubblegum", [[70, 30, 80], [255, 140, 210], [160, 150, 255], [120, 220, 240]]),
    ("Deep sea", [[2, 12, 28], [6, 70, 110], [10, 140, 130], [30, 40, 110]]),
    ("Silver", [[24, 26, 32], [110, 118, 134], [180, 188, 204], [70, 78, 96]]),
    ("Black", [[4, 4, 6], [24, 24, 32], [14, 16, 26], [34, 30, 44]]),
    ("Knight", [[10, 14, 44], [44, 62, 170], [196, 34, 52], [226, 176, 70]]),
    ("Cherry", [[38, 6, 18], [214, 28, 70], [255, 120, 140], [120, 20, 60]]),
    ("Emerald", [[4, 30, 24], [16, 160, 110], [110, 230, 170], [20, 100, 120]]),
    ("Grape", [[28, 10, 44], [128, 50, 190], [200, 120, 250], [80, 40, 150]]),
    ("Lemon", [[40, 34, 6], [236, 200, 40], [255, 236, 130], [180, 140, 20]]),
    ("Cotton candy", [[58, 34, 72], [250, 170, 220], [160, 210, 255], [220, 180, 255]]),
    ("Cyber", [[6, 10, 24], [0, 200, 255], [250, 230, 30], [255, 40, 110]]),
    ("Vampire", [[14, 4, 10], [170, 10, 40], [90, 20, 110], [230, 60, 70]]),
    ("Tropical", [[6, 38, 46], [0, 190, 170], [255, 150, 80], [255, 90, 130]]),
    ("Northern lights", [[4, 16, 34], [40, 220, 150], [90, 120, 250], [180, 70, 220]]),
    ("Rose gold", [[46, 26, 28], [222, 150, 140], [250, 205, 190], [170, 100, 110]]),
    ("Electric blue", [[4, 8, 40], [30, 80, 255], [90, 190, 255], [90, 40, 220]]),
    ("Olive", [[24, 26, 12], [130, 140, 60], [200, 200, 120], [80, 100, 50]]),
    ("Dragon", [[20, 10, 6], [230, 80, 20], [255, 200, 60], [120, 10, 20]]),
    ("Plum", [[36, 12, 34], [170, 50, 130], [240, 130, 180], [100, 40, 120]]),
    ("Sky", [[14, 40, 74], [70, 160, 250], [180, 220, 255], [110, 120, 240]]),
    ("Obsidian", [[10, 10, 14], [60, 60, 74], [130, 130, 150], [34, 34, 46]]),
    ("Blood moon", [[20, 4, 6], [150, 20, 24], [230, 110, 60], [70, 10, 30]]),
    ("Galaxy", [[10, 6, 30], [90, 50, 220], [230, 80, 190], [40, 120, 230]]),
    ("Mango", [[46, 24, 4], [255, 150, 20], [255, 210, 80], [240, 80, 60]]),
    ("Bubblegum", [[50, 14, 40], [255, 90, 170], [255, 170, 210], [160, 110, 255]]),
    ("Arctic", [[10, 30, 46], [90, 190, 230], [220, 245, 255], [60, 120, 190]]),
    ("Toxic", [[8, 20, 6], [120, 230, 20], [220, 255, 80], [20, 140, 60]]),
    ("Royal", [[18, 10, 50], [80, 50, 190], [240, 200, 90], [140, 70, 220]]),
    ("Coffee", [[28, 18, 12], [140, 90, 56], [220, 180, 140], [84, 54, 36]]),
    ("Peach", [[54, 28, 24], [255, 150, 110], [255, 205, 170], [240, 110, 130]]),
    ("Steel", [[16, 20, 26], [90, 120, 150], [180, 200, 220], [50, 70, 94]]),
    ("Neon city", [[8, 4, 26], [255, 20, 150], [0, 240, 255], [120, 40, 255]]),
    ("Jungle", [[6, 26, 14], [30, 140, 60], [190, 220, 80], [14, 90, 70]]),
    ("Desert", [[48, 32, 18], [214, 150, 80], [250, 215, 150], [170, 90, 60]]),
    ("Mermaid", [[6, 34, 44], [20, 170, 180], [190, 130, 240], [60, 220, 170]]),
    ("Phoenix", [[34, 8, 6], [240, 70, 20], [255, 190, 50], [200, 20, 70]]),
    ("Moonstone", [[24, 28, 44], [130, 150, 200], [220, 225, 245], [90, 100, 150]]),
    ("Orchid", [[34, 12, 44], [190, 80, 210], [245, 170, 240], [120, 50, 170]]),
    ("Pine", [[8, 24, 22], [30, 110, 90], [150, 200, 170], [18, 70, 70]]),
    ("Champagne", [[44, 36, 26], [214, 180, 130], [250, 235, 205], [170, 130, 90]]),
];

/// The four colours of a palette above.
fn palette(name: &str) -> [Rgb; 4] {
    PALETTES.iter().find(|p| p.0 == name).map_or(PALETTES[0].1, |p| p.1)
}

/// What falls in some moods.
pub fn moods() -> Vec<(&'static str, Falling)> {
    let of = |pieces: &[Piece], amount: f32, size: f32, speed: f32| Falling { on: true, pieces: pieces.iter().copied().collect(), amount, size, speed, ..Falling::default() };
    vec![
        ("Starfall", of(&[Piece::Comet, Piece::Nova, Piece::Star], 26.0, 110.0, 90.0)),
        ("Galaxy", Falling { wind: 118.0, ..of(&[Piece::Galaxy, Piece::Planet, Piece::Nova], 22.0, 130.0, 60.0) }),
        ("Wizard", of(&[Piece::Ring, Piece::Orb, Piece::Crystal], 22.0, 130.0, 65.0)),
        ("Angels", Falling { wind: 108.0, ..of(&[Piece::Wings, Piece::Feather, Piece::MoonStar], 20.0, 130.0, 55.0) }),
        ("Phoenix", of(&[Piece::Plume, Piece::Flame, Piece::Ember], 26.0, 130.0, 80.0)),
        ("Ninja", of(&[Piece::Shuriken, Piece::Petal, Piece::Moon], 22.0, 120.0, 100.0)),
        ("Neon", Falling { style: Style::Neon, ..of(&[Piece::Heart, Piece::Bolt, Piece::Atom, Piece::Infinity], 24.0, 130.0, 80.0) }),
        ("Water lilies", of(&[Piece::Lotus, Piece::Bubble, Piece::Firefly], 22.0, 130.0, 50.0)),
        ("Sakura", of(&[Piece::Petal, Piece::Blossom], 28.0, 100.0, 80.0)),
        ("Autumn", of(&[Piece::Leaf, Piece::Maple], 22.0, 120.0, 90.0)),
        ("Winter", Falling { wind: 112.0, ..of(&[Piece::Snow], 50.0, 80.0, 70.0) }),
        ("Rainy", Falling { wind: 118.0, opacity: 60.0, ..of(&[Piece::Rain], 75.0, 100.0, 140.0) }),
        ("Love", Falling { wind: 100.0, ..of(&[Piece::Heart, Piece::Sparkle], 22.0, 100.0, 70.0) }),
        ("Underwater", Falling { wind: 104.0, ..of(&[Piece::Bubble, Piece::Fish], 30.0, 110.0, 60.0) }),
        ("Summer night", of(&[Piece::Firefly, Piece::Star], 28.0, 90.0, 40.0)),
        ("Magic", of(&[Piece::Sparkle, Piece::Moon, Piece::Star, Piece::Butterfly], 26.0, 100.0, 60.0)),
        ("Party", of(&[Piece::Confetti, Piece::Note], 45.0, 90.0, 120.0)),
        ("Campfire", Falling { wind: 110.0, ..of(&[Piece::Ember], 45.0, 90.0, 90.0) }),
        ("Garden", of(&[Piece::Butterfly, Piece::Clover, Piece::Blossom], 22.0, 110.0, 60.0)),
        ("Lantern night", Falling { wind: 106.0, ..of(&[Piece::Lantern, Piece::Firefly], 24.0, 130.0, 45.0) }),
        ("Birthday", Falling { wind: 104.0, ..of(&[Piece::Balloon, Piece::Confetti, Piece::Crown], 30.0, 120.0, 80.0) }),
        ("Deep space", Falling { wind: 118.0, ..of(&[Piece::Planet, Piece::Comet, Piece::Star], 24.0, 110.0, 45.0) }),
        ("Storm", Falling { wind: 135.0, gusts: 80.0, ..of(&[Piece::Rain, Piece::Bolt, Piece::Leaf], 50.0, 110.0, 130.0) }),
        ("Cats", of(&[Piece::Cat, Piece::Paw], 22.0, 130.0, 60.0)),
        ("Sweets", of(&[Piece::Candy, Piece::Strawberry, Piece::Heart], 24.0, 120.0, 70.0)),
        ("Space trip", Falling { wind: 108.0, ..of(&[Piece::Rocket, Piece::Planet, Piece::Star], 22.0, 130.0, 70.0) }),
        ("Meadow", of(&[Piece::Dandelion, Piece::Sunflower, Piece::Butterfly], 22.0, 120.0, 55.0)),
        ("Presents", Falling { wind: 108.0, ..of(&[Piece::Gift, Piece::Snow, Piece::Star], 30.0, 110.0, 70.0) }),
        ("Treasure", of(&[Piece::Gem, Piece::Crown, Piece::Star], 24.0, 120.0, 70.0)),
        ("Cherries", of(&[Piece::Cherry, Piece::Blossom], 24.0, 120.0, 75.0)),
        ("Sunny day", Falling { wind: 112.0, ..of(&[Piece::Sun, Piece::Cloud, Piece::Butterfly], 18.0, 150.0, 45.0) }),
        ("Knight", of(&[Piece::Sword, Piece::Ember, Piece::Crown], 26.0, 130.0, 75.0)),
        ("Bat night", Falling { wind: 116.0, ..of(&[Piece::Bat, Piece::Moon, Piece::Star], 24.0, 130.0, 60.0) }),
        ("Roses", of(&[Piece::Rose, Piece::Petal, Piece::Heart], 24.0, 120.0, 70.0)),
        ("Flames", Falling { rise: true, ..of(&[Piece::Flame, Piece::Ember], 34.0, 120.0, 80.0) }),
        ("Pets", of(&[Piece::Paw, Piece::Heart], 22.0, 100.0, 70.0)),
        ("Spooky", of(&[Piece::Ghost, Piece::Skull, Piece::Moon], 18.0, 120.0, 60.0)),
    ]
}

/// The colour a mood is remembered by.
fn mood_color(name: &str) -> Rgb {
    match name {
        "Starfall" => [255, 225, 150],
        "Galaxy" => [120, 80, 230],
        "Wizard" => [90, 200, 240],
        "Angels" => [235, 238, 250],
        "Phoenix" => [255, 90, 20],
        "Ninja" => [95, 100, 115],
        "Neon" => [255, 40, 200],
        "Water lilies" => [240, 130, 190],
        "Sakura" => [255, 170, 200],
        "Autumn" => [220, 110, 40],
        "Winter" => [190, 220, 250],
        "Rainy" => [100, 150, 205],
        "Love" => [240, 60, 110],
        "Underwater" => [30, 150, 190],
        "Summer night" => [240, 220, 100],
        "Magic" => [170, 110, 240],
        "Party" => [250, 90, 200],
        "Campfire" => [250, 120, 30],
        "Garden" => [100, 200, 110],
        "Lantern night" => [220, 60, 40],
        "Birthday" => [250, 130, 160],
        "Deep space" => [70, 60, 190],
        "Storm" => [120, 130, 160],
        "Cats" => [210, 160, 110],
        "Sweets" => [250, 120, 170],
        "Space trip" => [90, 110, 240],
        "Meadow" => [170, 210, 70],
        "Treasure" => [230, 190, 60],
        "Cherries" => [205, 30, 60],
        "Sunny day" => [120, 190, 250],
        "Knight" => [60, 80, 180],
        "Bat night" => [100, 60, 150],
        "Roses" => [210, 30, 70],
        "Flames" => [250, 80, 20],
        "Presents" => [200, 50, 60],
        "Pets" => [190, 140, 110],
        _ => [140, 90, 190],
    }
}

/// The moods that go best with `c`, the best first.
pub fn moods_for(c: Rgb) -> Vec<(&'static str, Falling)> {
    let (h, s, l) = hsl(c);
    let far = |name: &str| {
        let (h2, s2, l2) = hsl(mood_color(name));
        let turn = (h - h2).abs();
        turn.min(1.0 - turn) * 4.0 * s.min(s2) + (s - s2).abs() * 0.5 + (l - l2).abs() * 0.3
    };
    let mut all = moods();
    all.sort_by(|a, b| far(a.0).total_cmp(&far(b.0)));
    all.truncate(4);
    all
}

/// Hue, saturation and lightness, each from 0 to 1.
pub fn hsl(c: Rgb) -> (f32, f32, f32) {
    let [r, g, b] = c.map(|v| f32::from(v) / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let (l, d) = ((max + min) / 2.0, max - min);
    if d <= 0.0 {
        return (0.0, 0.0, l);
    }
    let h = if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h / 6.0, d / (1.0 - (2.0 * l - 1.0).abs()).max(0.001), l)
}

fn from_hsl(h: f32, s: f32, l: f32) -> Rgb {
    let a = s.clamp(0.0, 1.0) * l.min(1.0 - l);
    [0.0, 8.0, 4.0].map(|n| {
        let k = (n + h.rem_euclid(1.0) * 12.0) % 12.0;
        ((l - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)) * 255.0).round().clamp(0.0, 255.0) as u8
    })
}

/// Palettes around `c` that go well together: a dark one to lie behind, `c`
/// itself, and two more, as in [`PALETTES`].
pub fn matches(c: Rgb) -> [(&'static str, [Rgb; 4]); 8] {
    let (h, s, l) = hsl(c);
    // (A grey stays one.)
    let s = if s < 0.08 { s } else { s.max(0.4) };
    let main = from_hsl(h, s, l.clamp(0.32, 0.72));
    let dark = from_hsl(h, s * 0.7, 0.10);
    let deg = |d: f32| h + d / 360.0;
    let with = |a: f32, b: f32| [dark, main, from_hsl(deg(a), s, 0.64), from_hsl(deg(b), s, 0.46)];
    [
        ("Close by", with(32.0, -32.0)),
        ("Opposite", with(180.0, 24.0)),
        ("Three apart", with(120.0, 240.0)),
        ("Two sides", with(150.0, 210.0)),
        ("One colour", [dark, main, from_hsl(h, s, 0.76), from_hsl(h, s, 0.32)]),
        ("Soft", [from_hsl(h, s * 0.35, 0.17), from_hsl(h, s * 0.7, 0.72), from_hsl(deg(50.0), s * 0.7, 0.80), from_hsl(deg(-50.0), s * 0.6, 0.66)]),
        ("Bright", [from_hsl(h, s * 0.8, 0.07), from_hsl(h, s * 2.0, 0.55), from_hsl(deg(170.0), s * 2.0, 0.55), from_hsl(deg(70.0), s * 2.0, 0.55)]),
        ("Dark", [from_hsl(h, s * 0.5, 0.05), from_hsl(h, s * 0.8, 0.34), from_hsl(deg(20.0), s * 0.7, 0.42), from_hsl(deg(-20.0), s * 0.7, 0.20)]),
    ]
}

pub type Presets = BTreeMap<String, Look>;

/// Your presets as saved in `json`.
pub fn presets(json: &str) -> Presets {
    let saved: Presets = serde_json::from_str(json).unwrap_or_default();
    saved.into_iter().filter(|(name, _)| !name.trim().is_empty()).map(|(name, look)| (name.chars().take(MAX_NAME).collect(), look.checked())).take(MAX_PRESETS).collect()
}

/// The presets that come with the plugin.
pub fn built_in() -> Vec<(&'static str, Look)> {
    let d = Look::default;
    let scene = |colors: [Rgb; 4], brightness: f32| Background { colors, brightness, ..Background::default() };
    vec![
        ("Aurora", d()),
        (
            "Clear",
            Look {
                tint: [30, 34, 48],
                opacity: 20.0,
                blur: 10.0,
                refraction: 90.0,
                reflection: 82.0,
                dispersion: 50.0,
                border: 70.0,
                thickness: 75.0,
                gloss: 55.0,
                ..d()
            },
        ),
        (
            "Midnight",
            Look {
                tint: [4, 6, 14],
                opacity: 64.0,
                blur: 48.0,
                saturation: 110.0,
                gradient: 0.0,
                reflection: 40.0,
                glow_color: [70, 110, 220],
                accent: [74, 112, 232],
                background: scene([[3, 5, 14], [16, 32, 92], [8, 52, 92], [30, 20, 78]], 60.0),
                ..d()
            },
        ),
        (
            "Rose",
            Look {
                tint: [44, 18, 34],
                tint2: [255, 150, 190],
                glow_color: [255, 150, 200],
                accent: [226, 74, 138],
                text: [255, 240, 246],
                background: scene([[56, 14, 44], [214, 70, 130], [240, 130, 110], [120, 50, 170]], 68.0),
                ..d()
            },
        ),
        (
            "Emerald",
            Look {
                tint: [8, 30, 28],
                tint2: [110, 255, 200],
                glow_color: [110, 240, 190],
                accent: [16, 134, 100],
                text: [236, 250, 244],
                background: scene([[4, 32, 32], [14, 140, 104], [24, 110, 150], [90, 160, 60]], 62.0),
                ..d()
            },
        ),
        (
            "Ember",
            Look {
                tint: [38, 20, 12],
                tint2: [255, 190, 110],
                glow_color: [255, 170, 100],
                accent: [204, 84, 28],
                text: [255, 245, 234],
                background: scene([[44, 14, 10], [214, 90, 34], [232, 160, 50], [130, 30, 60]], 60.0),
                ..d()
            },
        ),
        (
            "Graphite",
            Look {
                tint: [24, 25, 28],
                opacity: 72.0,
                blur: 30.0,
                saturation: 60.0,
                gradient: 0.0,
                reflection: 35.0,
                refraction: 25.0,
                dispersion: 0.0,
                glow: 0.0,
                ambient: false,
                detail: Detail::Low,
                accent: [92, 98, 116],
                background: Background { scene: Scene::Gradient, colors: [[20, 21, 24], [52, 55, 62], [34, 36, 42], [70, 74, 84]], ..Background::default() },
                ..d()
            },
        ),
        themed("Crystal", "Ice", Scene::Silk, [20, 34, 56], [70, 140, 220], "", 3),
        themed("Sakura", "Sakura", Scene::Aurora, [52, 24, 44], [226, 84, 144], "Sakura", 1),
        themed("Autumn", "Autumn", Scene::Rays, [40, 22, 14], [200, 84, 28], "Autumn", 1),
        themed("Winter", "Ice", Scene::Aurora, [16, 30, 48], [62, 128, 214], "Winter", 1),
        themed("Ocean", "Ocean", Scene::Waves, [6, 26, 48], [16, 124, 186], "Underwater", 2),
        themed("Galaxy", "Galaxy", Scene::Space, [12, 10, 32], [126, 70, 226], "Summer night", 1),
        themed("Neon", "Neon", Scene::Lava, [10, 10, 24], [214, 20, 134], "", 2),
        themed("Lava", "Fire", Scene::Lava, [34, 10, 10], [206, 62, 24], "Campfire", 1),
        themed("Royal", "Royal", Scene::Silk, [18, 14, 48], [94, 72, 214], "Magic", 1),
        themed("Matcha", "Forest", Scene::Waves, [12, 32, 24], [40, 134, 80], "Garden", 1),
        themed("Love", "Candy", Scene::Aurora, [54, 20, 56], [220, 70, 160], "Love", 1),
        themed("Rainy", "Deep sea", Scene::Rays, [8, 20, 34], [24, 116, 150], "Rainy", 0),
        themed("Knight", "Knight", Scene::Aurora, [14, 18, 52], [60, 80, 200], "Knight", 1),
        themed("Cherry", "Cherry", Scene::Silk, [44, 10, 22], [214, 28, 70], "Cherries", 1),
        themed("Emerald glass", "Emerald", Scene::Waves, [8, 38, 32], [16, 150, 105], "Treasure", 3),
        themed("Cyber", "Cyber", Scene::Rays, [10, 14, 30], [0, 150, 200], "", 2),
        themed("Vampire", "Vampire", Scene::Lava, [22, 6, 14], [170, 10, 40], "Bat night", 1),
        themed("Tropical", "Tropical", Scene::Waves, [10, 44, 52], [0, 150, 135], "Sunny day", 2),
        themed("Northern lights", "Northern lights", Scene::Aurora, [8, 20, 40], [70, 110, 240], "Winter", 3),
        themed("Dragon", "Dragon", Scene::Lava, [28, 14, 8], [220, 76, 20], "Flames", 1),
    ]
}

/// A preset out of a palette, a mood (or none) and a finish.
fn themed(name: &'static str, colors: &str, scene: Scene, tint: Rgb, accent: Rgb, mood: &str, finish: usize) -> (&'static str, Look) {
    let colors = palette(colors);
    let mut look = Look {
        tint,
        accent,
        tint2: colors[2],
        glow_color: colors[2],
        background: Background { scene, colors, ..Background::default() },
        calls: Background { scene, colors, brightness: 55.0, ..Background::default() },
        tile_colors: colors,
        falling: moods().into_iter().find(|m| m.0 == mood).map(|m| m.1).unwrap_or_default(),
        ..Look::default()
    };
    look.finish(&FINISHES[finish]);
    (name, look)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_look_comes_back_as_it_was() {
        for (name, look) in built_in() {
            assert_eq!(look.clone().checked(), look, "{name} is within its own limits");
            assert_eq!(Look::from_json(&look.to_json()), look, "{name}");
            assert_eq!(Look::from_text(&format!("try `{}` it's great", look.to_text())), Some(look), "{name}");
        }
    }

    #[test]
    fn a_card_keeps_a_shape_that_can_be_used() {
        let card = Look::from_json(r#"{"bio":{"card":{"width":9000,"banner":-4,"picture":1e30,"icons":true,"hidden":["Nitro"]}}}"#).bio.card;
        assert_eq!((card.width, card.banner, card.picture, card.dark), (Card::WIDTH[1], Card::BANNER[0], Card::PICTURE[1], 50.0));
        assert!(card.icons && !card.shows(CardPart::Nitro) && card.shows(CardPart::Edit));
    }

    #[test]
    fn a_built_profile_shows_on_your_cards_unless_kept_apart() {
        // (As 3.2 saved it, with a switch that was off by itself.)
        let old = Look::from_json(r#"{"bio":{"on":false,"mirror":false,"background":"https://a/x.gif"}}"#).bio;
        assert_eq!((old.apart, old.background.as_str()), (false, "https://a/x.gif"));
        assert!(Look::from_json(r#"{"bio":{"apart":true}}"#).bio.apart);
    }

    #[test]
    fn a_look_from_somebody_else_is_kept_within_limits() {
        let look = Look::from_text(r#"rustcord-glass:{"blur":1e30,"opacity":-5,"speed":900,"parts":{"menus":{"radius":1e9},"chat":{}}}"#).unwrap();
        assert_eq!((look.blur, look.opacity, look.speed), (most::BLUR, 0.0, most::SPEED));
        assert_eq!(look.parts[&Part::Menus].radius, Some(most::RADIUS));
        assert!(!look.parts.contains_key(&Part::Chat), "nothing of its own");
        for wrong in ["", "hello", "rustcord-glass:", "rustcord-glass:[1]", "rustcord-glass:{\"tint\":[1,2]}", "rustcord-glass:{\"tint\":[1,2,999]}"] {
            assert_eq!(Look::from_text(wrong), None, "{wrong}");
        }
        assert_eq!(Look::from_text(&format!("rustcord-glass:{}", " ".repeat(MAX_TEXT))), None);
    }

    #[test]
    fn badges_you_make_are_kept_on_this_device_but_never_shared() {
        let badge = CustomBadge { id: 1, name: "VIP".into(), icon: "\u{1f451}".into(), color: [255, 0, 0], tip: "hi".into(), link: "https://x".into(), on: true };
        let look = Look { profile: ProfileLook { custom: vec![badge.clone()], ..ProfileLook::default() }, ..Look::default() };
        // Saved on this device and back, they are the same.
        assert_eq!(Look::from_json(&look.to_json()).profile.custom, vec![badge]);
        // Shared with someone else, they are gone (your card only).
        let shared = Look::from_text(&look.to_text()).unwrap();
        assert!(shared.profile.custom.is_empty());
        // A look saved before they existed still loads.
        assert!(Look::from_json(r#"{"profile":{"on":true}}"#).profile.custom.is_empty());
    }

    #[test]
    fn nothing_saved_or_something_broken_is_the_first_look() {
        for json in ["", "{", "null", "[]"] {
            assert_eq!(Look::from_json(json), Look::default(), "{json}");
        }
        // A look saved before a setting existed keeps the rest.
        assert_eq!(Look::from_json(r#"{"blur":12.0}"#), Look { blur: 12.0, ..Look::default() });
    }

    #[test]
    fn a_shared_look_says_nothing_about_people() {
        let mut worn = Look::default();
        worn.profile.badges.insert("nitro-gold".into());
        assert_eq!(Look::from_text(&worn.to_text()), Some(Look::default()));
        let look = Look { people: BTreeMap::from([(80351110224678912, [1, 2, 3])]), ..Look::default() };
        assert_eq!(Look::from_json(&look.to_json()), look, "kept for yourself");
        assert!(!look.to_text().contains("80351110224678912"));
        assert_eq!(Look::from_text(&format!("rustcord-glass:{}", look.to_json())), Some(Look::default()), "nor taken from others");
        let crowd = Look { people: (0..500).map(|i| (i, [0, 0, 0])).collect(), ..Look::default() };
        assert_eq!(crowd.checked().people.len(), MAX_PEOPLE);
    }

    #[test]
    fn what_is_named_exists() {
        for name in ["Ice", "Sakura", "Autumn", "Ocean", "Galaxy", "Neon", "Fire", "Royal", "Forest", "Candy", "Deep sea"] {
            assert!(PALETTES.iter().any(|p| p.0 == name), "{name}");
        }
        for (name, look) in built_in() {
            assert_eq!(look.falling.on, ["Sakura", "Autumn", "Winter", "Ocean", "Galaxy", "Lava", "Royal", "Matcha", "Love", "Rainy", "Knight", "Cherry", "Emerald glass", "Vampire", "Tropical", "Northern lights", "Dragon"].contains(&name), "{name}");
        }
        for (i, (piece, _)) in Piece::ALL.into_iter().enumerate() {
            assert_eq!(piece as usize, i, "the shader counts them");
        }
    }

    #[test]
    fn a_part_follows_the_look_until_it_has_its_own() {
        let mut look = Look { blur: 11.0, parts: BTreeMap::new(), ..Look::default() };
        assert_eq!(look.own(Part::Menus).blur, Some(11.0));
        look.parts.insert(Part::Menus, Own { blur: Some(3.0), ..Own::default() });
        assert_eq!(look.own(Part::Menus).blur, Some(3.0));
        assert_eq!(look.own(Part::Menus).opacity, Some(look.opacity));
        assert_eq!(look.own(Part::Chat).blur, Some(11.0));
    }

    #[test]
    fn presets_are_counted_and_named() {
        let many: Presets = (0..80).map(|i| (format!("{i:03}{}", "x".repeat(60)), Look::default())).collect();
        let kept = presets(&serde_json::to_string(&many).unwrap());
        assert_eq!(kept.len(), MAX_PRESETS);
        assert!(kept.keys().all(|n| n.chars().count() <= MAX_NAME));
        assert!(presets("nonsense").is_empty());
    }

    #[test]
    fn a_theme_is_worn_so_that_it_can_be_read() {
        let mut look = Look::default();
        look.parts.entry(Part::Chat).or_default().tint = Some([200, 0, 0]);
        let dracula = Worn { chat: [40, 42, 54], side: [33, 34, 44], text: [248, 248, 242], accent: [189, 147, 249], link: [139, 233, 253], picture: false };
        look.wear(&dracula);
        assert_eq!((look.tint, look.accent, look.text, look.speaking), (dracula.chat, dracula.accent, dracula.text, dracula.accent));
        assert_eq!(look.own(Part::Chat).tint, Some(dracula.chat));
        // A light one: dark glass, light text.
        look.wear(&Worn { chat: [255, 255, 255], side: [240, 240, 240], text: [20, 20, 20], picture: true, ..dracula });
        assert!(look.tint[0] < 90 && look.text[0] > 170, "{:?} {:?}", look.tint, look.text);
        assert_eq!(look.background.scene, Scene::Picture);
        look.wear(&dracula);
        assert_eq!(look.background.scene, Scene::Aurora);
    }

    #[test]
    fn the_green_of_older_looks_goes() {
        assert_eq!(Look::from_json(r#"{"speaking":[40,220,130],"voice_light":false}"#).speaks, Speaks::Ring);
        assert_eq!(Look::from_json(r#"{"speaking":[40,220,130]}"#).speaking, Look::default().speaking);
        // Picked since, it is meant.
        assert_eq!(Look::from_json(r#"{"speaking":[40,220,130],"speaks":"glow"}"#).speaking, [40, 220, 130]);
        let look = Look { falling: Falling { own: vec!["shape-1.png".into(), "../x".into()], ..Falling::default() }, ..Look::default() };
        assert_eq!(Look::from_json(&look.to_json()).falling.own, ["shape-1.png"]);
        assert!(!look.to_text().contains("shape-1"));
    }

    #[test]
    fn a_colour_goes_everywhere_and_can_be_read() {
        for (name, p) in PALETTES.into_iter().chain(matches([240, 200, 40])).chain(matches([128, 128, 128])).chain(matches([0, 0, 0])) {
            let mut look = Look::default();
            look.parts.entry(Part::Chat).or_default().tint = Some([1, 2, 3]);
            look.paint(p);
            let luma = |c: Rgb| 0.299 * f32::from(c[0]) + 0.587 * f32::from(c[1]) + 0.114 * f32::from(c[2]);
            assert!(luma(look.accent) < 156.0, "{name}: white on {:?}", look.accent);
            assert!(luma(look.text) - luma(look.tint) > 100.0, "{name}: text on glass");
            assert_eq!((look.background.colors, look.calls.colors, look.own(Part::Chat).tint), (p, p, Some(look.tint)), "{name}");
            assert_eq!(look.clone().checked(), look, "{name}");
        }
    }

    #[test]
    fn colours_that_go_with_one_keep_it() {
        let close = |a: Rgb, b: Rgb| (0..3).all(|i| a[i].abs_diff(b[i]) <= 2);
        for c in [[220, 40, 60], [40, 90, 220], [150, 90, 200], [30, 160, 90]] {
            let (h, s, l) = hsl(c);
            assert!(close(from_hsl(h, s, l), c));
            assert!(close(matches(c)[0].1[1], c), "{c:?} {:?}", matches(c)[0]);
        }
        assert_eq!(hsl(matches([90, 90, 90])[2].1[2]).1, 0.0, "a grey's others are grey");
        let best = |c: Rgb| moods_for(c).into_iter().map(|m| m.0).collect::<Vec<_>>();
        assert!(best([255, 160, 195]).contains(&"Sakura"));
        assert!(best([225, 105, 35]).contains(&"Autumn"));
        assert!(best([50, 70, 190]).contains(&"Knight"));
    }
}
