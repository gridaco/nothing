//! Fonts on a Mac.

mod calls;
mod sfnt;

use crate::{Axis, FontData};
use calls::Descriptor;
pub use calls::Font;
use objc2_core_foundation::{CFNumber, CFString};
use std::io;

pub struct Fonts {
    families: Vec<String>,
}

impl Fonts {
    /// The list of families is as old as this value. Questions about one
    /// family know fonts that were installed later.
    pub fn new() -> io::Result<Self> {
        let families = calls::families()
            .ok_or_else(|| io::Error::other("Core Text doesn't list the installed fonts"))?
            .iter()
            .map(|name| name.to_string())
            .collect();
        Ok(Self { families })
    }

    pub fn of_family(&self, family: &str, weight: u16) -> Option<Font> {
        // Core Text would answer with a font of another family otherwise.
        Descriptor::new(Some(&CFString::from_str(family)), scaled(weight))
            .in_same_family()?
            .font()
    }

    pub fn default(&self, weight: u16) -> Option<Font> {
        let font = Descriptor::new(None, scaled(weight)).font()?;
        if weight >= 700 && !font.is_bold() {
            return font.bold().or(Some(font));
        }
        Some(font)
    }

    pub fn of_every_family(&self, weight: u16) -> impl Iterator<Item = Font> {
        self.families
            .iter()
            .filter_map(move |family| self.of_family(family, weight))
    }

    pub fn with_character(&self, family: &str, weight: u16, character: char) -> Option<Font> {
        let weight = scaled(weight);
        let font = Descriptor::new(Some(&CFString::from_str(family)), weight)
            .font()?
            // "Undetermined". Core Text goes by the languages of the user then.
            .replacement(character, "und")?;
        if !font.has(character) {
            return None;
        }
        // Core Text picks the weight that comes closest to the font it started
        // from, not to the one that was asked for. Skia leaves it at that if
        // the name starts with a dot, as those of the system's own fonts do.
        let family = font.family();
        if family.is_empty() || family.starts_with('.') {
            return Some(font);
        }
        Descriptor::new(Some(&CFString::from_str(&family)), weight)
            .font()
            .filter(|styled| styled.has(character))
            .or(Some(font))
    }
}

/// A weight from 1 to 1000 on the scale of Core Text, which goes from -1 to 1.
/// These are the values of `NSFontWeight`, a hundred apart and with both ends.
///
/// AppKit rounds them to 32 bits, and so does this. Core Text has the weights
/// of its fonts in 64 bits, so the difference decides when two fonts are equally
/// close: Avenir Next has nothing at 300, and answers with UltraLight instead of
/// Regular. Skia takes AppKit's values in every program that loads AppKit, as
/// ours do, and films were laid out with them.
fn scaled(weight: u16) -> f64 {
    const HUNDREDS: [f32; 11] = [-1., -0.8, -0.6, -0.4, 0., 0.23, 0.3, 0.4, 0.56, 0.62, 1.];
    let below = usize::from(weight / 100);
    let Some(&[low, high]) = HUNDREDS.get(below..=below + 1) else {
        return 1.;
    };
    let [low, high] = [low, high].map(f64::from);
    low + f64::from(weight % 100) * (high - low) / 100.
}

impl Font {
    pub fn read(&self) -> io::Result<FontData> {
        let tags = self.tables();
        if tags.is_empty() {
            return Err(io::Error::other(format!(
                "Core Text has no data of the font {:?}",
                self.family()
            )));
        }
        let tables: Vec<_> = tags
            .into_iter()
            .map(|tag| (tag, self.table(tag).unwrap_or_default()))
            .collect();
        Ok(FontData {
            bytes: sfnt::file(self.format(), &tables),
            index: 0,
            axes: self.axes().unwrap_or_default(),
        })
    }

    /// None if the font isn't variable.
    fn axes(&self) -> Option<Vec<Axis>> {
        let axes = self.variation_axes()?;
        // Holds only what differs from the default of an axis.
        let variation = self.variation()?;
        axes.iter()
            .map(|axis| {
                let tag = axis.get(calls::axis_identifier())?;
                let value = variation
                    .get(&tag)
                    .or_else(|| axis.get(calls::axis_default()))?;
                let number = |value: &objc2_core_foundation::CFType| {
                    value.downcast_ref::<CFNumber>().and_then(CFNumber::as_f64)
                };
                Some(Axis {
                    tag: (number(&tag)? as u32).to_be_bytes(),
                    value: number(&value)? as f32,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{Fonts, scaled};

    /// Core Text itself has the same default for every weight.
    #[test]
    fn the_default_is_bold_from_700() {
        let fonts = Fonts::new().unwrap();
        let bold = [400, 699, 700, 1000].map(|weight| fonts.default(weight).unwrap().is_bold());
        assert_eq!(bold, [false, false, true, true]);
    }

    #[test]
    fn a_font_for_a_character_has_it_and_the_weight() {
        let fonts = Fonts::new().unwrap();
        let found = |weight, character| fonts.with_character("Not Installed", weight, character);
        assert!(!found(400, 'a').unwrap().is_bold());
        assert!(found(700, 'a').unwrap().is_bold());
        // The family that has this one lacks it in bold.
        assert!(found(700, '\u{1400}').unwrap().has('\u{1400}'));
        // Core Text answers with a font that lacks this one.
        assert!(found(400, '\u{fe00}').is_none_or(|font| font.has('\u{fe00}')));
    }

    /// Chinese characters look different in Japan, so their font depends on
    /// the language. We name none, whatever that means on this computer.
    #[test]
    fn a_character_comes_without_a_language() {
        let fonts = Fonts::new().unwrap();
        let start = fonts.of_family("Helvetica", 400).unwrap();
        let shown_in = |language| start.replacement('骨', language).unwrap().family();
        let found = fonts.with_character("Helvetica", 400, '骨').unwrap();
        assert_eq!(found.family(), shown_in("und"));
        // With one it can be another font.
        let languages = ["ja", "ko", "zh-Hans"].map(shown_in);
        assert!(languages.iter().any(|family| *family != found.family()));
    }

    /// The names of the system's own fonts start with a dot. Asked for by such
    /// a name, Core Text answers with another font.
    #[test]
    fn a_font_of_the_system_stays_as_it_was_found() {
        let fonts = Fonts::new().unwrap();
        let start = fonts.of_family("Helvetica", 700).unwrap();
        let mut count = 0;
        for character in ['ₙ', '⸺', '₿', '㇐', '\u{8a0}', '\u{d00}'] {
            let shown = start.replacement(character, "und").unwrap();
            if shown.family().starts_with('.') {
                count += 1;
                let found = fonts.with_character("Helvetica", 700, character);
                assert!(found.unwrap() == shown, "{character}");
            }
        }
        assert_ne!(count, 0);
    }

    /// Helvetica has this character in Regular, but not in Light.
    #[test]
    fn a_byte_order_mark_is_a_character_too() {
        let fonts = Fonts::new().unwrap();
        for weight in [300, 400] {
            let font = fonts.with_character("Helvetica", weight, '\u{feff}');
            assert!(font.unwrap().has('\u{feff}'));
        }
    }

    /// The hundreds are what AppKit has under `NSFontWeight` on macOS 26.
    #[test]
    fn weights_have_the_scale_of_appkit() {
        let expected = [
            (0, -1.),
            (100, -0.80000001192),
            (200, -0.60000002384),
            (300, -0.40000000596),
            (350, -0.20000000298),
            (400, 0.),
            (450, 0.11500000209),
            (500, 0.23000000417),
            (600, 0.30000001192),
            (700, 0.40000000596),
            (800, 0.56000000238),
            (900, 0.62000000477),
            (999, 0.99620000005),
            (1000, 1.),
            (2000, 1.),
        ];
        for (weight, expected) in expected {
            let scaled = scaled(weight);
            assert!((scaled - expected).abs() < 1e-10, "{weight} is {scaled}");
        }
    }

    /// Avenir Next has UltraLight and Regular, and 300 lies between them.
    #[test]
    fn a_tie_goes_away_from_regular() {
        let fonts = Fonts::new().unwrap();
        let [ultra_light, between, regular] =
            [100, 300, 400].map(|weight| fonts.of_family("Avenir Next", weight).unwrap());
        assert!(between == ultra_light);
        assert!(between != regular);
    }
}
