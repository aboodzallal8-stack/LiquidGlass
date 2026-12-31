//! What you keep in LiquidGlass besides the look: favourite colours, sets of
//! pictures, what you looked at. In a file of its own beside RustCord's
//! settings, which no update touches.

use super::model::Rgb;
use super::studio::Set;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const FILE: &str = "glass.json";
const MOST_COLOURS: usize = 60;
const MOST_SETS: usize = 100;
pub const MOST_SEEN: usize = 24;
const MOST_TASTES: usize = 60;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shelf {
    pub colours: Vec<Rgb>,
    /// Sets that were saved, the newest first.
    pub sets: Vec<Set>,
    /// And looked at.
    pub seen: Vec<Set>,
    /// What was searched for, the newest first.
    pub searches: Vec<String>,
    /// How much of what was picked, for "Recommended for you".
    pub taste: BTreeMap<String, f32>,
    /// `seen`, `searches` and `taste` are kept at all.
    pub personal: bool,
    /// Where a search goes.
    pub place: Place,
    /// The folder of pictures that was searched last.
    pub folder: Option<PathBuf>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Place {
    Pinterest,
    /// AniList, Wallhaven and Openverse, shown here.
    #[default]
    Web,
    /// The picture channels of the servers you are in.
    Servers,
    /// A folder of this computer.
    Here,
}

impl Place {
    pub const ALL: [(Self, &'static str); 4] = [(Self::Web, "Here"), (Self::Servers, "My servers"), (Self::Pinterest, "Pinterest"), (Self::Here, "My computer")];
}

impl Default for Shelf {
    fn default() -> Self {
        Self { colours: Vec::new(), sets: Vec::new(), seen: Vec::new(), searches: Vec::new(), taste: BTreeMap::new(), personal: true, place: Place::default(), folder: None }
    }
}

impl Shelf {
    /// A colour goes among the favourites, or out of them.
    pub fn star(&mut self, c: Rgb) {
        if self.colours.contains(&c) {
            self.colours.retain(|k| *k != c);
        } else {
            self.colours.insert(0, c);
            self.colours.truncate(MOST_COLOURS);
        }
    }

    pub fn keeps(&self, set: &Set) -> bool {
        self.sets.iter().any(|s| s.same(set))
    }

    pub fn keep(&mut self, set: &Set) {
        if self.keeps(set) {
            self.sets.retain(|s| !s.same(set));
        } else {
            self.sets.insert(0, set.clone());
            self.sets.truncate(MOST_SETS);
            self.likes(set, 3.0);
        }
    }

    pub fn looked(&mut self, set: &Set) {
        if self.personal {
            self.seen.retain(|s| !s.same(set));
            self.seen.insert(0, set.clone());
            self.seen.truncate(MOST_SEEN);
            self.likes(set, 0.5);
        }
    }

    pub fn searched(&mut self, typed: &str) {
        let typed = typed.trim();
        if self.personal && !typed.is_empty() {
            self.searches.retain(|s| !s.eq_ignore_ascii_case(typed));
            self.searches.insert(0, typed.to_owned());
            self.searches.truncate(12);
            self.like(typed, 1.0);
        }
    }

    pub fn likes(&mut self, set: &Set, much: f32) {
        for tag in &set.tags {
            self.like(tag, much);
        }
    }

    /// (What was liked long ago counts less with everything new.)
    fn like(&mut self, tag: &str, much: f32) {
        if !self.personal {
            return;
        }
        self.taste.values_mut().for_each(|v| *v *= 0.97);
        *self.taste.entry(tag.trim().to_lowercase()).or_default() += much;
        while self.taste.len() > MOST_TASTES {
            let Some(least) = self.taste.iter().min_by(|a, b| a.1.total_cmp(b.1)).map(|t| t.0.clone()) else { break };
            self.taste.remove(&least);
        }
    }

    /// What you like most, the first the most.
    pub fn favourites(&self, most: usize) -> Vec<String> {
        let mut all: Vec<_> = self.taste.iter().filter(|t| !t.0.is_empty()).collect();
        all.sort_by(|a, b| b.1.total_cmp(a.1));
        all.into_iter().take(most).map(|t| t.0.clone()).collect()
    }

    /// Forgets what was looked at and searched for; what was saved stays.
    pub fn forget(&mut self) {
        *self = Self { colours: std::mem::take(&mut self.colours), sets: std::mem::take(&mut self.sets), personal: self.personal, ..Self::default() };
    }

    fn read(path: &Path) -> Self {
        let Ok(bytes) = std::fs::read(path) else { return Self::default() };
        serde_json::from_slice(&bytes).unwrap_or_else(|e| {
            // (Not overwritten: somebody may still get their favourites out of it.)
            log::warn!("liquid glass: {} can't be read ({e}); it is kept as {FILE}.broken", path.display());
            let _ = std::fs::rename(path, path.with_extension("json.broken"));
            Self::default()
        })
    }

    /// Written beside it, then renamed: a crash leaves the old one or the new.
    fn write(&self, path: &Path) -> std::io::Result<()> {
        let part = path.with_extension("json.part");
        std::fs::write(&part, serde_json::to_vec(self)?)?;
        std::fs::rename(part, path)
    }
}

thread_local! {
    static SHELF: RefCell<Option<Shelf>> = const { RefCell::new(None) };
}

fn path() -> Option<PathBuf> {
    Some(crate::paths::config_dir()?.join(FILE))
}

pub fn get<R>(f: impl FnOnce(&Shelf) -> R) -> R {
    SHELF.with_borrow_mut(|s| f(s.get_or_insert_with(|| path().map_or_else(Shelf::default, |p| Shelf::read(&p)))))
}

/// Changes it, and keeps it if that changed anything.
pub fn edit(f: impl FnOnce(&mut Shelf)) {
    let before = get(Shelf::clone);
    let mut now = before.clone();
    f(&mut now);
    if now != before {
        if let Some(Err(e)) = path().map(|p| now.write(&p)) {
            log::warn!("liquid glass: your favourites weren't kept: {e}");
        }
        SHELF.set(Some(now));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(name: &str, tag: &str) -> Set {
        Set { name: name.into(), tags: vec![tag.into()], ..Set::default() }
    }

    #[test]
    fn it_learns_what_you_like_and_forgets_on_request() {
        let mut s = Shelf::default();
        s.searched("Dark");
        s.searched("anime");
        s.keep(&set("Gojo", "Anime"));
        s.looked(&set("Forest", "nature"));
        assert_eq!(s.favourites(2), ["anime", "dark"]);
        s.star([1, 2, 3]);
        s.forget();
        assert!(s.taste.is_empty() && s.seen.is_empty() && s.searches.is_empty());
        assert!(s.sets.len() == 1 && s.colours == [[1, 2, 3]], "what was saved stays");
        s.personal = false;
        s.searched("blue");
        s.looked(&set("Sea", "blue"));
        assert!(s.taste.is_empty() && s.seen.is_empty() && s.searches.is_empty(), "switched off, nothing is kept");
    }

    #[test]
    fn it_survives_an_update_and_a_broken_file() {
        let dir = std::env::temp_dir().join(format!("glass-shelf-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join(FILE);
        let mut s = Shelf::default();
        s.star([9, 9, 9]);
        s.keep(&set("Gojo", "anime"));
        s.write(&file).unwrap();
        assert_eq!(Shelf::read(&file), s);
        // One from a later version, with things this one doesn't know.
        std::fs::write(&file, r#"{"colours":[[1,2,3]],"later":{"a":1}}"#).unwrap();
        assert_eq!(Shelf::read(&file).colours, [[1, 2, 3]]);
        std::fs::write(&file, "{half").unwrap();
        assert_eq!(Shelf::read(&file), Shelf::default());
        assert!(dir.join("glass.json.broken").exists(), "kept aside");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
