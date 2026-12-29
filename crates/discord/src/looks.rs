//! How people look on this computer only: the name, name colour and picture you gave
//! somebody yourself. Discord isn't told and nobody else sees it. It is kept here because
//! everything that names or draws a person asks their [`User`](crate::model::User).

use crate::model::Id;
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{PoisonError, RwLock};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Look {
    pub name: Option<&'static str>,
    /// 0xRRGGBB, in place of their role's colour.
    pub color: Option<u32>,
    /// The picture's address, for whatever loads pictures in the application.
    pub picture: Option<&'static str>,
}

/// Whether anybody has one: for nearly everyone nobody does, and names are asked for on
/// every frame.
static ANY: AtomicBool = AtomicBool::new(false);
/// Sorted by the person.
static LOOKS: RwLock<Vec<(Id, Look)>> = RwLock::new(Vec::new());

/// All of them, in place of those before: each person's name, colour and picture.
pub fn set(looks: impl IntoIterator<Item = (Id, Option<String>, Option<u32>, Option<String>)>) {
    let mut kept = LOOKS.write().unwrap_or_else(PoisonError::into_inner);
    // A name is lent out as long as anyone likes, so its text is never given back: a few
    // dozen bytes each time one is changed. The unchanged ones stay as they are.
    let text = |text: String, of: fn(&Look) -> Option<&'static str>| -> &'static str {
        let before = kept.iter().filter_map(|(_, look)| of(look)).find(|before| **before == *text);
        before.unwrap_or_else(|| Box::leak(text.into_boxed_str()))
    };
    let mut new: Vec<(Id, Look)> = looks
        .into_iter()
        .map(|(user, name, color, picture)| {
            let look = Look {
                name: name.filter(|n| !n.is_empty()).map(|n| text(n, |l| l.name)),
                color,
                picture: picture.map(|p| text(p, |l| l.picture)),
            };
            (user, look)
        })
        .collect();
    new.sort_by_key(|(user, _)| *user);
    ANY.store(!new.is_empty(), Ordering::Relaxed);
    *kept = new;
}

pub fn of(user: Id) -> Option<Look> {
    if !ANY.load(Ordering::Relaxed) {
        return None;
    }
    let looks = LOOKS.read().unwrap_or_else(PoisonError::into_inner);
    looks.binary_search_by_key(&user, |(id, _)| *id).ok().map(|i| looks[i].1)
}

pub fn name(user: Id) -> Option<&'static str> {
    of(user)?.name
}

pub fn color(user: Id) -> Option<u32> {
    of(user)?.color
}

pub fn picture(user: Id) -> Option<&'static str> {
    of(user)?.picture
}

/// Discord's effects (its shop's) that somebody put on themselves for this computer:
/// each empty, or 0, where they wear their own.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Worn {
    /// The frame around their picture, as the shop names its file.
    pub decoration: String,
    /// The plate behind their name, and its colour's name.
    pub plate: String,
    pub palette: String,
    /// The effect over their profile: the shop item.
    pub effect: Id,
}

/// Who wears them (0: nobody). Asked for wherever a person is drawn.
static WEARER: AtomicU64 = AtomicU64::new(0);
static WORN: RwLock<Option<Worn>> = RwLock::new(None);

thread_local! {
    static PLAIN: Cell<bool> = const { Cell::new(false) };
}

pub fn wear(user: Id, worn: &Worn) {
    if *worn == Worn::default() || user.0 == 0 {
        WEARER.store(0, Ordering::Relaxed);
        return;
    }
    let mut now = WORN.write().unwrap_or_else(PoisonError::into_inner);
    if now.as_ref() != Some(worn) {
        *now = Some(worn.clone());
    }
    WEARER.store(user.0, Ordering::Relaxed);
}

pub fn worn(user: Id) -> Option<Worn> {
    if user.0 == 0 || WEARER.load(Ordering::Relaxed) != user.0 || PLAIN.get() {
        return None;
    }
    WORN.read().unwrap_or_else(PoisonError::into_inner).clone()
}

/// As long as this lives, everybody on this thread is drawn as Discord has them.
pub struct Plain(bool);

pub fn plain() -> Plain {
    Plain(PLAIN.replace(true))
}

impl Drop for Plain {
    fn drop(&mut self) {
        PLAIN.set(self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{AvatarDecoration, User};

    #[test]
    fn effects_put_on_here_are_in_place_of_ones_own() {
        let me = User { id: Id(987_101), avatar_decoration_data: Some(AvatarDecoration { asset: "own".into(), sku_id: None }), ..Default::default() };
        let other = User { id: Id(987_102), ..Default::default() };
        wear(me.id, &Worn { plate: "nameplates/x/".into(), palette: "sky".into(), ..Default::default() });
        // (No frame of the shop's was put on: their own stays.)
        assert_eq!(me.decoration().as_deref(), Some("own"));
        assert!(me.nameplate_url().unwrap().ends_with("collectibles/nameplates/x/static.png") && me.nameplate_color() == Some(0x0080B7));
        wear(me.id, &Worn { decoration: "a_new".into(), effect: Id(5), ..Default::default() });
        assert!(me.decoration_url().unwrap().contains("/a_new.png") && other.decoration().is_none() && me.nameplate_url().is_none());
        {
            let _plain = plain();
            assert_eq!((me.decoration().as_deref(), worn(me.id)), (Some("own"), None));
        }
        assert_eq!(worn(me.id).unwrap().effect, Id(5));
        wear(me.id, &Worn::default());
        assert_eq!(me.decoration().as_deref(), Some("own"));
    }

    #[test]
    fn a_person_goes_by_the_name_and_picture_given_here() {
        let person = |id: u64| User { id: Id(id), username: "alice".into(), global_name: Some("Alice".into()), avatar: Some("abc".into()), ..Default::default() };
        // (Ids no other test uses: this is shared by all of them.)
        let (one, two) = (person(987_001), person(987_002));
        assert_eq!((one.display_name(), one.real_name()), ("Alice", "Alice"));
        set([
            (two.id, None, Some(0x00ff00), None),
            (one.id, Some("Al from work".into()), None, Some("look:1.png".into())),
        ]);
        assert_eq!((one.display_name(), one.real_name()), ("Al from work", "Alice"));
        assert_eq!(one.avatar_or_default(64), "look:1.png");
        assert_eq!(one.avatar_url(64).as_deref(), Some("look:1.png"));
        assert_eq!(one.avatar_animated(64), "look:1.png");
        assert!(one.real_avatar(64).ends_with("/avatars/987001/abc.png?size=64"));
        assert_eq!((two.display_name(), color(two.id)), ("Alice", Some(0x00ff00)));
        assert!(two.avatar_or_default(64).ends_with("/avatars/987002/abc.png?size=64"));
        let before = name(one.id).unwrap().as_ptr();
        set([(one.id, Some("Al from work".into()), None, None)]);
        assert_eq!(name(one.id).unwrap().as_ptr(), before, "an unchanged name isn't kept twice");
        assert_eq!(color(two.id), None);
        set([]);
        assert_eq!(one.display_name(), "Alice");
    }
}
