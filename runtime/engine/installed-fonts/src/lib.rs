//! The fonts that are installed on this computer.
//!
//! [`InstalledFonts`] asks the system itself, which finds fonts by its own
//! rules: Core Text on a Mac, DirectWrite on Windows and Fontconfig on Linux.
//! It answers three questions: which font a family has, which font to take
//! without one, and which font has a character that a family lacks.
//!
//! Finding a font doesn't read it. [`InstalledFont::read`] does, and some
//! fonts are larger than 100 MB. Two found fonts can be compared before that.
//!
//! Nothing is kept between two questions. Whoever asks often should keep the
//! answers.
//!
//! The answers are those of Skia, because films were laid out with them. What
//! was taken over from it stands in `NOTICE.md`.

use std::{fmt, io, iter};

#[cfg(target_os = "macos")]
mod core_text;
#[cfg(target_os = "macos")]
use core_text as system;

#[cfg(target_os = "linux")]
mod fontconfig;
#[cfg(target_os = "linux")]
use fontconfig as system;

#[cfg(windows)]
mod direct_write;
#[cfg(windows)]
use direct_write as system;

#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
compile_error!("only macOS, Linux and Windows can be asked for installed fonts");

#[cfg(test)]
mod tests;

/// The fonts of this computer. It can be asked from several threads at once.
///
/// On Linux that only covers users of this crate. Before Fontconfig 2.13.93,
/// nothing else in the program may call Fontconfig at the same time.
pub struct InstalledFonts(system::Fonts);

impl InstalledFonts {
    /// Fails if the system's own font service doesn't start.
    ///
    /// A font that is installed later may only show up in a new value. On
    /// Windows that can also take a moment.
    pub fn new() -> io::Result<Self> {
        system::Fonts::new().map(Self)
    }

    /// The font of a family that comes closest to a weight from 1 to 1000.
    /// None if there is no such family.
    ///
    /// The system decides which names a family has. On Linux its rules can
    /// also name another family that replaces a missing one.
    pub fn of_family(&self, family: &str, weight: u16) -> Option<InstalledFont> {
        self.0.of_family(family, weight).and_then(usable)
    }

    /// The fonts to take when there is no family, best first: the system's own
    /// choice, then one of each family in the order of the system. The first
    /// that can be opened is the one to use.
    pub fn defaults(&self, weight: u16) -> impl Iterator<Item = InstalledFont> {
        iter::once_with(move || self.0.default(weight))
            .flatten()
            .chain(self.0.of_every_family(weight))
            .filter_map(usable)
    }

    /// A font that has a character, in the style of a family that lacks it.
    /// None if the system finds none. Some installed font may still have it.
    pub fn with_character(
        &self,
        family: &str,
        weight: u16,
        character: char,
    ) -> Option<InstalledFont> {
        self.0
            .with_character(family, weight, character)
            .and_then(usable)
    }
}

/// Systems carry a font whose glyphs only say that a character is missing.
/// It's never an answer.
fn usable(font: system::Font) -> Option<InstalledFont> {
    let family = font.family();
    let name = family.trim_start_matches('.');
    let placeholder = ["LastResort", "Last Resort"]
        .iter()
        .any(|placeholder| name.eq_ignore_ascii_case(placeholder));
    (!placeholder).then_some(InstalledFont { family, font })
}

/// A font that was found, but not read.
///
/// Two of them are equal if the system calls them the same font with the same
/// axis values. Fontconfig can also tell two uses of one file apart, because
/// its rules treat them differently.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct InstalledFont {
    family: String,
    font: system::Font,
}

impl InstalledFont {
    /// The name of its family, which may be another one than was asked for.
    pub fn family(&self) -> &str {
        &self.family
    }

    /// Reads the font. The error says why that isn't possible.
    pub fn read(&self) -> io::Result<FontData> {
        self.font.read()
    }
}

impl fmt::Debug for InstalledFont {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("InstalledFont").field(&self.family).finish()
    }
}

/// What a font holds.
///
/// Two fonts that aren't equal can hold the same. If a family has no bold font,
/// Windows and the rules of many Linux systems answer 700 with the regular one,
/// and make it bolder where they paint it. Nothing in here tells that.
#[derive(Clone, Debug, PartialEq)]
pub struct FontData {
    pub bytes: Vec<u8>,
    /// Which font of the bytes it is. They can hold several. On Linux the
    /// upper half is the number of a style, if a variable font names one, and
    /// few font readers understand that.
    pub index: u32,
    /// Where a variable font stands on each of its axes. Empty for others.
    pub axes: Vec<Axis>,
}

/// One value of a variable font, such as `wght` 700.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Axis {
    pub tag: [u8; 4],
    pub value: f32,
}
