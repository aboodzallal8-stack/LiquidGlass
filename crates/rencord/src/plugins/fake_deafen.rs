//! FakeDeafen: a button in the Voice Connected panel that shows you to others
//! as muted and deafened, and mutes your mic, while you still hear the call.

use crate::{Category, Plugin, PluginMeta};

pub const ID: &str = "FakeDeafen";

pub struct FakeDeafen;

impl Plugin for FakeDeafen {
    fn meta(&self) -> PluginMeta {
        PluginMeta {
            id: ID,
            name: "FakeDeafen",
            description: "Adds a button in the Voice Connected panel that shows you to others as deafened while you still hear the call. Your mic is muted while it's on.",
            authors: &["Custom build"],
            vencord_equivalent: None,
            default_enabled: false,
            category: Category::VoiceAndVideo,
        }
    }
}
