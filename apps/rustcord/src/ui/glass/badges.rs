//! Discord's badges, to wear on your own profile card. Only you see them: what
//! others see comes from Discord.

use crate::ui::badges::BadgeInfo;
use std::collections::BTreeSet;

/// What a badge counts. Of each but the last you have one, the highest.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Nitro,
    Boost,
    AccountAge,
    Streaming,
    GameTime,
    GameVariety,
    Gifting,
    /// Staff, HypeSquad, quests and the like.
    Profile,
}

impl Kind {
    pub const ALL: [(Kind, &'static str); 8] = [
        (Kind::Nitro, "Your Nitro badge"),
        (Kind::Boost, "Server Boost"),
        (Kind::AccountAge, "Account Age"),
        (Kind::Streaming, "Streaming"),
        (Kind::GameTime, "Game Time"),
        (Kind::GameVariety, "Game Variety"),
        (Kind::Gifting, "Gifting"),
        (Kind::Profile, "Other badges"),
    ];
}

/// Where a copy of one of Discord's badges is, for when Discord doesn't give
/// it (github.com/Riyoway/discord-badges-assets).
pub fn copy_of(url: &str) -> Option<String> {
    let file = url.split(['?', '#']).next()?.rsplit('/').next()?;
    let (_, path) = include_str!("../../../assets/glass/badge-mirror.txt").lines().filter_map(|l| l.split_once(' ')).find(|(f, _)| *f == file)?;
    Some(format!("https://raw.githubusercontent.com/Riyoway/discord-badges-assets/main/{path}"))
}

pub struct Badge {
    /// Kept in the look: never to change.
    pub id: &'static str,
    pub kind: Kind,
    pub name: &'static str,
    pub icon: &'static str,
}

pub const ALL: [Badge; 78] = [
    Badge { id: "nitro-bronze", kind: Kind::Nitro, name: "Nitro Bronze", icon: "https://discord.com/assets/0386191373eb17c272df.svg" },
    Badge { id: "nitro-silver", kind: Kind::Nitro, name: "Nitro Silver", icon: "https://discord.com/assets/9d4d362c62da3c985845.svg" },
    Badge { id: "nitro-gold", kind: Kind::Nitro, name: "Nitro Gold", icon: "https://discord.com/assets/8725fe12ada9afa51c1a.svg" },
    Badge { id: "nitro-platinum", kind: Kind::Nitro, name: "Nitro Platinum", icon: "https://discord.com/assets/746689c803e06be87705.svg" },
    Badge { id: "nitro-diamond", kind: Kind::Nitro, name: "Nitro Diamond", icon: "https://discord.com/assets/f3521e2861ff44a0384d.svg" },
    Badge { id: "nitro-emerald", kind: Kind::Nitro, name: "Nitro Emerald", icon: "https://discord.com/assets/f2b9b02fb22cc6459922.svg" },
    Badge { id: "nitro-ruby", kind: Kind::Nitro, name: "Nitro Ruby", icon: "https://discord.com/assets/ecf86e18838013c9d95a.svg" },
    Badge { id: "nitro-opal", kind: Kind::Nitro, name: "Nitro Opal", icon: "https://discord.com/assets/b4fc7a9c37ec2fae36e3.svg" },
    Badge { id: "boost-1", kind: Kind::Boost, name: "Server Boost: 1 month", icon: "https://discord.com/assets/ca18353be0e57a2b3b3132fa1c08d6b4.svg" },
    Badge { id: "boost-2", kind: Kind::Boost, name: "Server Boost: 2 months", icon: "https://discord.com/assets/22f99ed6e34eaca48950254c70f8fe8d.svg" },
    Badge { id: "boost-3", kind: Kind::Boost, name: "Server Boost: 3 months", icon: "https://discord.com/assets/4a2618502278029ce88adeea179ed435.svg" },
    Badge { id: "boost-6", kind: Kind::Boost, name: "Server Boost: 6 months", icon: "https://discord.com/assets/fbafa6adb7c49a6a2c3822521ff2af2f.svg" },
    Badge { id: "boost-9", kind: Kind::Boost, name: "Server Boost: 9 months", icon: "https://discord.com/assets/0599f90e32c15b532647163edd72f70a.svg" },
    Badge { id: "boost-12", kind: Kind::Boost, name: "Server Boost: 12 months", icon: "https://discord.com/assets/e07c08cdc72bcc78b69c76d2c7ceb344.svg" },
    Badge { id: "boost-15", kind: Kind::Boost, name: "Server Boost: 15 months", icon: "https://discord.com/assets/c7f26927db5e7806790f4e968038630a.svg" },
    Badge { id: "boost-18", kind: Kind::Boost, name: "Server Boost: 18 months", icon: "https://discord.com/assets/c6d88d1d12afe03bdc4ebb747f8d196b.svg" },
    Badge { id: "boost-24", kind: Kind::Boost, name: "Server Boost: 24 months", icon: "https://discord.com/assets/d96ed283b74de75692487b7499fb8d09.svg" },
    Badge { id: "account-age-seed", kind: Kind::AccountAge, name: "Account Age: Seed", icon: "https://cdn.discordapp.com/assets/content/dda73966211a0c16533f8fcd9f1f27c27a628ef562927270e79df9b9c5e6cb12.svg" },
    Badge { id: "account-age-sprout", kind: Kind::AccountAge, name: "Account Age: Sprout", icon: "https://cdn.discordapp.com/assets/content/74e1884f930b0d69986f92aeea77d3ff3d3d00c540f386b63e6ebb382d5e927d.svg" },
    Badge { id: "account-age-bud", kind: Kind::AccountAge, name: "Account Age: Bud", icon: "https://cdn.discordapp.com/assets/content/217dab12dcb72d4c95f2863e9dddd5c42003345a001684ea55a736172f32eea1.svg" },
    Badge { id: "account-age-sapling", kind: Kind::AccountAge, name: "Account Age: Sapling", icon: "https://cdn.discordapp.com/assets/content/26b89419a4f562ab31a1a72eac04833aa1026af937f1d53c088ec258df3db84b.svg" },
    Badge { id: "account-age-blossom", kind: Kind::AccountAge, name: "Account Age: Blossom", icon: "https://cdn.discordapp.com/assets/content/1db184b6d10a61a37dc30efdc74d587560fac5291c8bb329977e93bb5a312602.svg" },
    Badge { id: "account-age-redwood", kind: Kind::AccountAge, name: "Account Age: Redwood", icon: "https://cdn.discordapp.com/assets/content/6b0f2ed5be272942eeabea3a0289027d164c7b1ce6a76166d1c928a57db762c5.svg" },
    Badge { id: "account-age-sequoia", kind: Kind::AccountAge, name: "Account Age: Sequoia", icon: "https://cdn.discordapp.com/assets/content/c095e3e73591843a22dc979d1fcfe3d6cf6841d1f51387d208d19f8bed01deb7.svg" },
    Badge { id: "account-age-bristlecone", kind: Kind::AccountAge, name: "Account Age: Bristlecone", icon: "https://cdn.discordapp.com/assets/content/867feeff5acd481c80bae557c586718fb5390bbaaa1cbde55fae296a7884e799.svg" },
    Badge { id: "account-age-stromatolite", kind: Kind::AccountAge, name: "Account Age: Stromatolite", icon: "https://cdn.discordapp.com/assets/content/a6f4c487be2aa012f41f1fba40e664f914ede9251f4b967d890ab5c065a29fb7.svg" },
    Badge { id: "account-age-primordial", kind: Kind::AccountAge, name: "Account Age: Primordial", icon: "https://cdn.discordapp.com/assets/content/1d8caace0299b12bcc469c35ce927e838abd9c645a22fe7c556f4394e57fa79b.svg" },
    Badge { id: "streaming-newcomer", kind: Kind::Streaming, name: "Streaming: Newcomer", icon: "https://cdn.discordapp.com/assets/content/c56b451e3bf04181182c2529e9bd3659e569ea80f582858090007f0752401b38.svg" },
    Badge { id: "streaming-fledgling", kind: Kind::Streaming, name: "Streaming: Fledgling", icon: "https://cdn.discordapp.com/assets/content/2e25ba794f6f371ea0f52eb2d3c8fb2b04094a56f388515e13a9bd6d7949a018.svg" },
    Badge { id: "streaming-breakout", kind: Kind::Streaming, name: "Streaming: Breakout", icon: "https://cdn.discordapp.com/assets/content/4e847b4dca20fbf1c56d3a47cac3c9204f02113c9d5a270ebebdf12909c75848.svg" },
    Badge { id: "streaming-standout", kind: Kind::Streaming, name: "Streaming: Standout", icon: "https://cdn.discordapp.com/assets/content/27d0e6939f13dcf113243fc9eac642b15e9764ad891e06c5ed78d45a17678582.svg" },
    Badge { id: "streaming-trendsetter", kind: Kind::Streaming, name: "Streaming: Trendsetter", icon: "https://cdn.discordapp.com/assets/content/af681483be2035f14b0f2bfe2e25a8944c97149172938888ca1008edbe037aad.svg" },
    Badge { id: "streaming-headliner", kind: Kind::Streaming, name: "Streaming: Headliner", icon: "https://cdn.discordapp.com/assets/content/e69a0c86a476c9782ea1d3e7b5ba308eec3d9d6a3eae6ab8af3180f67d16b468.svg" },
    Badge { id: "streaming-star", kind: Kind::Streaming, name: "Streaming: Star", icon: "https://cdn.discordapp.com/assets/content/06b6206db966635cf626651bdb94eacce5a23ab05dc7f600f7d31aa482b2058c.svg" },
    Badge { id: "streaming-sensation", kind: Kind::Streaming, name: "Streaming: Sensation", icon: "https://cdn.discordapp.com/assets/content/1a3b9120ecd64c342083c37980b225d29ebf4544da6ab546c9268f87904c9dfe.svg" },
    Badge { id: "streaming-visionary", kind: Kind::Streaming, name: "Streaming: Visionary", icon: "https://cdn.discordapp.com/assets/content/85f714b90ed3ceb1e00e1f2069bf3ebd564962fa940c92540061537a045e54ab.svg" },
    Badge { id: "streaming-phenomenon", kind: Kind::Streaming, name: "Streaming: Phenomenon", icon: "https://cdn.discordapp.com/assets/content/61331d04b7a9542b38bfa59583360c0b9b93c6496a04f99c0ab37fa1d83ec58a.svg" },
    Badge { id: "game-time-casual", kind: Kind::GameTime, name: "Game Time: Casual", icon: "https://cdn.discordapp.com/assets/content/b75fcc4dd1c65dfd4169a203e21023453fd6fe853c9b5c1fd839781fda98e80d.svg" },
    Badge { id: "game-time-recreational", kind: Kind::GameTime, name: "Game Time: Recreational", icon: "https://cdn.discordapp.com/assets/content/f0f32cb2a0003475e443b76a7a2baf454356953ecb84195c7a08c3ce2fd95b70.svg" },
    Badge { id: "game-time-dedicated", kind: Kind::GameTime, name: "Game Time: Dedicated", icon: "https://cdn.discordapp.com/assets/content/e0c82f41bcad94a2a52713800fbef7687d0d2c6a6066b09d5e5876156d086e1a.svg" },
    Badge { id: "game-time-committed", kind: Kind::GameTime, name: "Game Time: Committed", icon: "https://cdn.discordapp.com/assets/content/16f2aeb7465c99efce4d67d9333e3ddcf7435d6e60d2f5f93dc0c07bc7c5a69b.svg" },
    Badge { id: "game-time-serious", kind: Kind::GameTime, name: "Game Time: Serious", icon: "https://cdn.discordapp.com/assets/content/ba26e83fa68189b41837184e38706f41c288dd29ffba266035d1a5ad9adbae22.svg" },
    Badge { id: "game-time-devoted", kind: Kind::GameTime, name: "Game Time: Devoted", icon: "https://cdn.discordapp.com/assets/content/851b194288f1913ece6c8d99976519e48210580d6f42d994f21e37801611ad54.svg" },
    Badge { id: "game-time-seasoned", kind: Kind::GameTime, name: "Game Time: Seasoned", icon: "https://cdn.discordapp.com/assets/content/8b10f5c0c30abbd521be5afc2e0dd4ec6da18bfbc689f06d93a51d06577cd84a.svg" },
    Badge { id: "game-time-ironclad", kind: Kind::GameTime, name: "Game Time: Ironclad", icon: "https://cdn.discordapp.com/assets/content/d705628490898f2cc22d669cf8b415bc03fed1ddaf98a2a8cbd97442a509293c.svg" },
    Badge { id: "game-time-unshakeable", kind: Kind::GameTime, name: "Game Time: Unshakeable", icon: "https://cdn.discordapp.com/assets/content/2bddcbc9f9959dab805eb7196c8112ce9dc68b09766c8193ab499b1870e44ac7.svg" },
    Badge { id: "game-time-eternal", kind: Kind::GameTime, name: "Game Time: Eternal", icon: "https://cdn.discordapp.com/assets/content/457ce4e657f0ced23197891cc3d75b7de29cafa065cdb8cbb81060ac0e63b07f.svg" },
    Badge { id: "game-variety-sampler", kind: Kind::GameVariety, name: "Game Variety: Sampler", icon: "https://cdn.discordapp.com/assets/content/ed18d5976c01a4ea19f5a13af08f0547582405cbe48b098b0822e352b8e0a822.svg" },
    Badge { id: "game-variety-dabbler", kind: Kind::GameVariety, name: "Game Variety: Dabbler", icon: "https://cdn.discordapp.com/assets/content/e450d5279537db06ee47a104af520b884adaa7ffc3ef2627157526bf1c58e840.svg" },
    Badge { id: "game-variety-enthusiast", kind: Kind::GameVariety, name: "Game Variety: Enthusiast", icon: "https://cdn.discordapp.com/assets/content/158a9d91b8ca9e96d4afeee38cd640fc51483a8196edb9af0c26e44727acafae.svg" },
    Badge { id: "game-variety-ranger", kind: Kind::GameVariety, name: "Game Variety: Ranger", icon: "https://cdn.discordapp.com/assets/content/9e491942070007f64011ae4fc478926b96433698c07621fc43bafdd5efe83912.svg" },
    Badge { id: "game-variety-explorer", kind: Kind::GameVariety, name: "Game Variety: Explorer", icon: "https://cdn.discordapp.com/assets/content/e25fc55814262150e154ddb1a2b55fc5ed8ed5ba2ff1a22a33d4a41e651e370a.svg" },
    Badge { id: "game-variety-adventurer", kind: Kind::GameVariety, name: "Game Variety: Adventurer", icon: "https://cdn.discordapp.com/assets/content/542d5277e0001ea738d5eb57b247dcab9ce6e0c29493d5892203f6258fde55b9.svg" },
    Badge { id: "game-variety-voyager", kind: Kind::GameVariety, name: "Game Variety: Voyager", icon: "https://cdn.discordapp.com/assets/content/082e693cb9ce98b81af618978d449409efc6522b061bc0eac6e88a949fd888c6.svg" },
    Badge { id: "game-variety-maverick", kind: Kind::GameVariety, name: "Game Variety: Maverick", icon: "https://cdn.discordapp.com/assets/content/6fc242e9e8259c471a5e4599cd09af5476e622a572ff235883173913bf506103.svg" },
    Badge { id: "game-variety-polymath", kind: Kind::GameVariety, name: "Game Variety: Polymath", icon: "https://cdn.discordapp.com/assets/content/be9a4d119b8e0d7fc1df7e5a12081332637cb9c978a90377cb9c930500b2fbe6.svg" },
    Badge { id: "game-variety-universalist", kind: Kind::GameVariety, name: "Game Variety: Universalist", icon: "https://cdn.discordapp.com/assets/content/fcc34d343451505c642f3397cec2669a2de3a4a410fb968f794b3a1a0dcd1728.svg" },
    Badge { id: "gifting-patron", kind: Kind::Gifting, name: "Gifting: Patron", icon: "https://cdn.discordapp.com/badge-icons/ac305d1b9481f312ce4419e7f8296558.png" },
    Badge { id: "gifting-champion", kind: Kind::Gifting, name: "Gifting: Champion", icon: "https://cdn.discordapp.com/badge-icons/8b7792c4f65953d3ff564f23429cb79e.png" },
    Badge { id: "gifting-luminary", kind: Kind::Gifting, name: "Gifting: Luminary", icon: "https://cdn.discordapp.com/badge-icons/3119f5504b2cd09576a323908c7c3517.png" },
    Badge { id: "gifting-icon", kind: Kind::Gifting, name: "Gifting: Icon", icon: "https://cdn.discordapp.com/badge-icons/64f2413c9b9803661322aaad25826b62.png" },
    Badge { id: "gifting-hero", kind: Kind::Gifting, name: "Gifting: Hero", icon: "https://cdn.discordapp.com/badge-icons/77d65b1f210014a11eb1582ee06ab684.png" },
    Badge { id: "gifting-legend", kind: Kind::Gifting, name: "Gifting: Legend", icon: "https://cdn.discordapp.com/badge-icons/7fe346cfc5da1340087d8759a9e7a395.png" },
    Badge { id: "discord-staff", kind: Kind::Profile, name: "Discord Staff", icon: "https://discord.com/assets/48d5bdcffe9e7848067c2e187f1ef951.svg" },
    Badge { id: "partnered-server-owner", kind: Kind::Profile, name: "Partnered Server Owner", icon: "https://discord.com/assets/34306011e46e87f8ef25f3415d3b99ca.svg" },
    Badge { id: "hypesquad-events", kind: Kind::Profile, name: "HypeSquad Events", icon: "https://discord.com/assets/e666a84a7a5ea2abbbfa73adf22e627b.svg" },
    Badge { id: "hypesquad-bravery", kind: Kind::Profile, name: "HypeSquad Bravery", icon: "https://discord.com/assets/efcc751513ec434ea4275ecda4f61136.svg" },
    Badge { id: "hypesquad-brilliance", kind: Kind::Profile, name: "HypeSquad Brilliance", icon: "https://discord.com/assets/ec8e92568a7c8f19a052ef42f862ff18.svg" },
    Badge { id: "hypesquad-balance", kind: Kind::Profile, name: "HypeSquad Balance", icon: "https://discord.com/assets/9f00b18e292e10fc0ae84ff5332e8b0b.svg" },
    Badge { id: "bug-hunter-level-1", kind: Kind::Profile, name: "Bug Hunter Level 1", icon: "https://discord.com/assets/8353d89b529e13365c415aef08d1d1f4.svg" },
    Badge { id: "bug-hunter-level-2", kind: Kind::Profile, name: "Bug Hunter Level 2", icon: "https://discord.com/assets/f599063762165e0d23e8b11b684765a8.svg" },
    Badge { id: "early-supporter", kind: Kind::Profile, name: "Early Supporter", icon: "https://discord.com/assets/b802e9af134ff492276d94220e36ec5c.svg" },
    Badge { id: "early-verified-bot-developer", kind: Kind::Profile, name: "Early Verified Bot Developer", icon: "https://discord.com/assets/4441e07fe0f46b3cb41b79366236fca6.svg" },
    Badge { id: "moderator-programs-alumni", kind: Kind::Profile, name: "Moderator Programs Alumni", icon: "https://discord.com/assets/c981e58b5ea4b7fedd3a643cf0c60564.svg" },
    Badge { id: "active-developer", kind: Kind::Profile, name: "Active Developer", icon: "https://discord.com/assets/26c7a60fb1654315e0be26107bd47470.svg" },
    Badge { id: "completed-a-quest", kind: Kind::Profile, name: "Completed a Quest", icon: "https://cdn.discordapp.com/badge-icons/7d9ae358c8c5e118768335dbe68b4fb8.png" },
    Badge { id: "legacy-username", kind: Kind::Profile, name: "Legacy Username", icon: "https://cdn.discordapp.com/badge-icons/6de6d34650760ba5551a79732e98ed60.png" },
    Badge { id: "orbs-apprentice", kind: Kind::Profile, name: "Orbs Apprentice", icon: "https://cdn.discordapp.com/assets/content/615334270467aa3d5adc86cc67efee89f8380a87b945a96e89ec2eb37c27993d.png" },
];

/// Puts `badge` on, in place of another that counts the same, or takes it off.
pub fn toggle(worn: &mut BTreeSet<String>, badge: &Badge) {
    if worn.remove(badge.id) {
        return;
    }
    if badge.kind != Kind::Profile {
        worn.retain(|id| ALL.iter().all(|b| b.id != id || b.kind != badge.kind));
    }
    worn.insert(badge.id.to_owned());
}

/// One of every kind at its highest, and all the others.
pub fn every() -> BTreeSet<String> {
    let highest = |b: &Badge| b.kind == Kind::Profile || ALL.iter().rfind(|o| o.kind == b.kind).is_some_and(|o| o.id == b.id);
    ALL.iter().filter(|b| highest(b)).map(|b| b.id.to_owned()).collect()
}

/// What a badge of yours counts: Discord's own number for it, or its picture.
fn kind_of(b: &BadgeInfo) -> Option<Kind> {
    match b.id {
        1 => return Some(Kind::Nitro),
        12 => return Some(Kind::Boost),
        17 => return Some(Kind::Gifting),
        _ => {}
    }
    let pictures = || b.icon.iter().chain(b.tiers.iter().filter_map(|t| t.icon.as_ref()));
    let file = |url: &str| url.rsplit('/').next().and_then(|f| f.split('.').next()).unwrap_or_default().to_owned();
    ALL.iter().find(|a| pictures().any(|p| file(p) == file(a.icon))).map(|a| a.kind).filter(|k| *k != Kind::Profile)
}

/// `yours` with the ones in `worn` on: each in the place of what you have of
/// its kind, the rest after them.
pub fn wear(yours: Vec<BadgeInfo>, worn: &BTreeSet<String>) -> Vec<BadgeInfo> {
    let mut on: Vec<&Badge> = ALL.iter().filter(|b| worn.contains(b.id)).collect();
    let info = |b: &Badge| BadgeInfo {
        id: WORN,
        name: crate::i18n::tr(b.name).to_owned(),
        info_label: crate::i18n::tr("Only you see this badge").to_owned(),
        icon: Some(b.icon.to_owned()),
        big_icon: Some(b.icon.to_owned()),
        owned: true,
        ..Default::default()
    };
    let mut out: Vec<BadgeInfo> = Vec::new();
    for b in yours {
        let kind = kind_of(&b);
        match on.iter().position(|w| Some(w.kind) == kind || b.icon.as_deref() == Some(w.icon)) {
            Some(i) => out.push(info(on.remove(i))),
            None => out.push(b),
        }
    }
    out.extend(on.into_iter().map(info));
    out
}

/// The number of a badge that is only worn.
pub const WORN: u32 = u32::MAX;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::badges::BadgeTier;

    #[test]
    fn a_worn_badge_takes_the_place_of_its_kind() {
        let gold = BadgeInfo { id: 1, name: "Nitro".into(), ..Default::default() };
        let picture = ALL.iter().find(|b| b.id == "streaming-star").unwrap().icon;
        let streams = BadgeInfo { id: 19, tiers: vec![BadgeTier { icon: Some(picture.replace(".svg", ".png?size=64")), ..Default::default() }], ..Default::default() };
        let other = BadgeInfo { id: 14, name: "Quest".into(), ..Default::default() };
        let mut worn = BTreeSet::new();
        for id in ["nitro-gold", "nitro-bronze", "streaming-newcomer", "discord-staff"] {
            toggle(&mut worn, ALL.iter().find(|b| b.id == id).unwrap());
        }
        assert!(!worn.contains("nitro-gold"), "one Nitro badge at a time");
        let names: Vec<String> = wear(vec![gold, streams, other], &worn).into_iter().map(|b| b.name).collect();
        assert_eq!(names, ["Nitro Bronze", "Streaming: Newcomer", "Quest", "Discord Staff"]);
        toggle(&mut worn, ALL.iter().find(|b| b.id == "nitro-bronze").unwrap());
        assert!(!worn.contains("nitro-bronze"), "and off again");
    }

    #[test]
    fn every_badge_is_told_apart() {
        for (i, b) in ALL.iter().enumerate() {
            assert!(b.id.len() <= 48 && ALL[..i].iter().all(|o| o.id != b.id && o.icon != b.icon), "{}", b.id);
        }
        let all = every();
        assert!(all.contains("nitro-opal") && !all.contains("nitro-gold") && all.contains("discord-staff"));
    }
}
