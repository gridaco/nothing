//! Fonts on Linux.

mod calls;
#[cfg(test)]
pub mod tests;
mod variation;

use crate::FontData;
use calls::{Config, Kept, Pattern, Turn, same_name};
use std::{
    ffi::{CStr, CString, OsString},
    fs::{self, File},
    hash::{Hash, Hasher},
    io,
    os::unix::ffi::OsStringExt,
    path::PathBuf,
};

/// All of it is as old as this value, so a font that is installed later only
/// shows up in a new one.
pub struct Fonts {
    config: Config,
    /// What stands before the paths of fonts. Mostly nothing.
    root: Vec<u8>,
    families: Vec<CString>,
}

impl Fonts {
    pub fn new() -> io::Result<Self> {
        let turn = Turn::wait();
        let config = Config::load(&turn)
            .ok_or_else(|| io::Error::other("Fontconfig doesn't load its configuration"))?;
        Ok(Self::of(config, &turn))
    }

    fn of(config: Config, turn: &Turn) -> Self {
        Self {
            root: config.root(turn),
            families: config.families(turn),
            config,
        }
    }

    pub fn of_family(&self, family: &str, weight: u16) -> Option<Font> {
        self.matching(Some(&CString::new(family).ok()?), weight)
    }

    pub fn default(&self, weight: u16) -> Option<Font> {
        self.matching(None, weight)
    }

    pub fn of_every_family(&self, weight: u16) -> impl Iterator<Item = Font> {
        self.families
            .iter()
            .filter_map(move |family| self.matching(Some(family), weight))
    }

    fn matching(&self, family: Option<&CStr>, weight: u16) -> Option<Font> {
        let turn = Turn::wait();
        let mut request = Pattern::new(&turn);
        if let Some(family) = family {
            request.add_family(family);
        }
        request.add_style(scaled(weight));
        self.config.complete(&mut request);

        // The rules name families that may replace the one that was asked for,
        // and after them some that only suggest themselves for any request.
        // Something always comes closest, so it only counts if it has one of
        // the first kind.
        let names = request.families();
        let last = names.iter().rposition(|family| !family.weak);
        let accepted = match (family, last) {
            (Some(_), Some(last)) => &names[..=last],
            _ => &names[..],
        };
        let found = self.config.best_match(&request)?;
        let fits = found.families().iter().any(|family| {
            accepted
                .iter()
                .any(|accepted| same_name(family.name, accepted.name, &turn))
        });
        fits.then(|| self.font(found))?
    }

    pub fn with_character(&self, family: &str, weight: u16, character: char) -> Option<Font> {
        let family = CString::new(family).ok()?;
        let turn = Turn::wait();
        let mut request = Pattern::new(&turn);
        request.add_similar_family(&family);
        request.add_style(scaled(weight));
        request.add_undetermined_language();
        self.config.complete(&mut request);
        // Comes last, so that no rule takes it into account.
        request.add_character(character);
        let found = self.config.best_match(&request)?;
        found.has(character).then(|| self.font(found))?
    }

    /// None if its file is gone or can't be opened.
    fn font(&self, found: Pattern) -> Option<Font> {
        let name = found.file()?.to_bytes();
        // Like Skia, look outside of the root for what isn't below it.
        let file = [&self.root[..], &[]]
            .map(|root| PathBuf::from(OsString::from_vec([root, name].concat())))
            .into_iter()
            .find(|file| File::open(file).is_ok())?;
        let family = found.families().first()?.name.to_string_lossy().into();
        Some(Font {
            family,
            file,
            index: found.index() as u32,
            pattern: found.keep(),
        })
    }
}

/// A weight from 1 to 1000 on the scale of Fontconfig.
fn scaled(weight: u16) -> i32 {
    const SCALE: [(i32, i32); 12] = [
        (100, 0),
        (200, 40),
        (300, 50),
        (350, 55),
        (380, 75),
        (400, 80),
        (500, 100),
        (600, 180),
        (700, 200),
        (800, 205),
        (900, 210),
        (1000, 215),
    ];
    let weight = i32::from(weight).clamp(100, 1000);
    let next = SCALE.partition_point(|&(from, _)| from < weight).max(1);
    let [(from, low), (to, high)] = [SCALE[next - 1], SCALE[next]];
    low + (weight - from) * (high - low) / (to - from)
}

#[derive(Clone)]
pub struct Font {
    family: String,
    file: PathBuf,
    index: u32,
    pattern: Kept,
}

// Fontconfig compares patterns without regard to case, and their paths too. Two
// files whose paths only differ in case are two fonts all the same.
impl PartialEq for Font {
    fn eq(&self, other: &Self) -> bool {
        (self.index, &self.file) == (other.index, &other.file) && self.pattern == other.pattern
    }
}

impl Eq for Font {}

impl Hash for Font {
    fn hash<H: Hasher>(&self, state: &mut H) {
        (self.index, &self.file).hash(state);
    }
}

impl Font {
    pub fn family(&self) -> String {
        self.family.clone()
    }

    pub fn read(&self) -> io::Result<FontData> {
        let bytes = fs::read(&self.file).map_err(|error| {
            io::Error::new(error.kind(), format!("{}: {error}", self.file.display()))
        })?;
        Ok(FontData {
            axes: variation::axes(&bytes, self.index).unwrap_or_default(),
            bytes,
            index: self.index,
        })
    }
}
