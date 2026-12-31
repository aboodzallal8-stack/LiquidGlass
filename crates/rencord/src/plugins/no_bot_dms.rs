//! Direct messages from bots stay out of sight.

use crate::{Category, Plugin, PluginMeta, SettingDef};

pub const ID: &str = "NoBotDMs";

pub struct NoBotDMs;

impl Plugin for NoBotDMs {
    fn meta(&self) -> PluginMeta {
        PluginMeta {
            id: ID,
            name: ID,
            description: "Hides direct messages from bots: no sound, no notification, no red number, and not in your list. People reach you as always. A bot whose DM you pin still does, and so does Discord itself.",
            authors: &["RustCord"],
            vencord_equivalent: None,
            default_enabled: false,
            category: Category::PrivacyAndSafety,
        }
    }

    fn settings(&self) -> Vec<SettingDef> {
        Vec::new()
    }
}
