//! ALFADHI (الفضي): a strong echo and a voice amplifier for your microphone, with a
//! button of their own beside the mic. The sound is made in `voice` (`alfadhi.rs` there),
//! the button and its box are in RustCord's `ui/alfadhi.rs`; the settings are here.

use crate::{Category, Plugin, PluginMeta, PluginSettings, SettingDef, SettingValue};

pub const ID: &str = "ALFADHI";

pub struct Alfadhi;

impl Plugin for Alfadhi {
    fn meta(&self) -> PluginMeta {
        PluginMeta {
            id: ID, name: "ALFADHI – الفضي", authors: &["RustCord", "ALFADHI"], vencord_equivalent: None,
            // (Both effects start off, so all this adds is the button.)
            default_enabled: true, category: Category::VoiceAndVideo,
            description: "Echo and Voice Amplifier for your microphone, from a silver mic button beside the usual one. الصدى ورفع الصوت للمايك أثناء المكالمة.",
        }
    }

    fn settings(&self) -> Vec<SettingDef> {
        vec![
            SettingDef::bool("echo", "Echo – الصدى", "", false),
            SettingDef::number("strength", "Echo strength (%) – قوة الصدى", "", 60.0, 1.0, 100.0),
            SettingDef::number("delay", "Echo delay (ms) – مدة الصدى", "", 250.0, 50.0, 1000.0),
            SettingDef::number("repeats", "Echo repeats – عدد التكرارات", "", 4.0, 1.0, 10.0),
            SettingDef::bool("amplifier", "Voice Amplifier – رفع الصوت", "", false),
            SettingDef::number("percent", "Voice volume (%) – مستوى الصوت", "", 200.0, 100.0, 1000.0),
            SettingDef::number("warmth", "Echo warmth (%) – دفء الصدى", "", 40.0, 0.0, 100.0),
            SettingDef::number("clarity", "Voice clarity (%) – وضوح الصوت", "", 20.0, 0.0, 100.0),
            SettingDef::number("space", "Room around the echo (%) – مساحة المكان", "", 35.0, 0.0, 100.0),
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Options {
    pub echo: bool,
    pub strength: f32,
    pub delay: f32,
    pub repeats: f32,
    pub amplifier: bool,
    pub percent: f32,
    pub warmth: f32,
    pub clarity: f32,
    pub space: f32,
}

impl Options {
    pub fn new(s: &PluginSettings) -> Self {
        let number = |key, low, high| {
            let n = s.number(key) as f32;
            if n.is_finite() { n.round().clamp(low, high) } else { low }
        };
        Self {
            echo: s.bool("echo"),
            strength: number("strength", 1.0, 100.0),
            delay: number("delay", 50.0, 1000.0),
            repeats: number("repeats", 1.0, 10.0),
            amplifier: s.bool("amplifier"),
            percent: number("percent", 100.0, 1000.0),
            warmth: number("warmth", 0.0, 100.0),
            clarity: number("clarity", 0.0, 100.0),
            space: number("space", 0.0, 100.0),
        }
    }

    /// As settings, to save them.
    pub fn values(&self) -> std::collections::BTreeMap<String, SettingValue> {
        let number = |n: f32| SettingValue::Number(f64::from(n));
        [
            ("echo", SettingValue::Bool(self.echo)),
            ("strength", number(self.strength)),
            ("delay", number(self.delay)),
            ("repeats", number(self.repeats)),
            ("amplifier", SettingValue::Bool(self.amplifier)),
            ("percent", number(self.percent)),
            ("warmth", number(self.warmth)),
            ("clarity", number(self.clarity)),
            ("space", number(self.space)),
        ].into_iter().map(|(key, value)| (key.to_string(), value)).collect()
    }
}

#[test]
fn both_effects_start_off_and_settings_survive_saving() {
    let mut s = PluginSettings::new(Alfadhi.settings(), Default::default());
    let mut o = Options::new(&s);
    assert!(!o.echo && !o.amplifier);
    (o.echo, o.percent) = (true, 350.0);
    for (key, value) in o.values() {
        s.set(&key, value);
    }
    assert_eq!(Options::new(&s), o);
    s.set("percent", SettingValue::Number(9000.0));
    assert_eq!(Options::new(&s).percent, 1000.0);
}
