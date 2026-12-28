//! The same questions on every system. A Mac and Windows are asked for fonts
//! that they come with, and Linux gets a folder with our own.

use crate::{InstalledFont, InstalledFonts};
use here::{Computer, FAMILY, LACKING, SECOND, VARIABLE};
use std::{collections::HashSet, thread};
use ttf_parser::{Face, name_id};

#[cfg(not(target_os = "linux"))]
mod here {
    use crate::InstalledFonts;

    /// Has a regular and a bold font.
    pub const FAMILY: &str = "Arial";
    /// A Gothic letter, which this family lacks and another one has. It takes
    /// two units in UTF-16.
    pub const LACKING: char = '𐌰';
    /// Can change its weight.
    pub const VARIABLE: &str = if cfg!(windows) { "Bahnschrift" } else { "Skia" };
    /// Its regular font isn't the first in its file.
    pub const SECOND: &str = if cfg!(windows) {
        "Cambria Math"
    } else {
        "Avenir Next"
    };

    pub struct Computer;

    impl Computer {
        pub fn new() -> Self {
            Self
        }

        pub fn fonts(&self) -> InstalledFonts {
            InstalledFonts::new().unwrap()
        }
    }
}

#[cfg(target_os = "linux")]
mod here {
    pub const FAMILY: &str = "Nothing Grid Sans";
    pub const LACKING: char = 'ß';
    pub const VARIABLE: &str = "Nothing Axis Sans";
    pub const SECOND: &str = FAMILY;

    pub use crate::fontconfig::tests::Folder as Computer;
}

fn open<T>(font: &InstalledFont, look: impl FnOnce(&Face) -> T) -> T {
    let data = font.read().unwrap();
    look(&Face::parse(&data.bytes, data.index).unwrap())
}

#[test]
fn a_family_has_a_font_for_each_weight() {
    let computer = Computer::new();
    let fonts = computer.fonts();
    for weight in [400, 700] {
        let font = fonts.of_family(FAMILY, weight).unwrap();
        assert_eq!(font.family(), FAMILY);
        let style = open(&font, |face| (face.weight().to_number(), face.is_italic()));
        assert_eq!(style, (weight, false));
        assert_eq!(font.read().unwrap().axes, []);
    }
}

/// A file can hold several fonts.
#[test]
fn the_position_is_that_of_the_font() {
    let computer = Computer::new();
    let font = computer.fonts().of_family(SECOND, 400).unwrap();
    let families: Vec<_> = open(&font, |face| {
        let names = face.names().into_iter();
        names
            .filter(|name| name.name_id == name_id::FAMILY)
            .filter_map(|name| name.to_string())
            .collect()
    });
    assert!(families.contains(&SECOND.to_owned()), "{families:?}");
}

#[test]
fn every_question_minds_the_weight() {
    let computer = Computer::new();
    let fonts = computer.fonts();
    let mut families = fonts.defaults(700).skip(1);
    let of_the_walk = families.find(|font| font.family() == FAMILY);
    for font in [of_the_walk, fonts.with_character(FAMILY, 700, 'a')] {
        assert_eq!(open(&font.unwrap(), |face| face.weight().to_number()), 700);
    }
}

#[test]
fn the_case_of_a_name_does_not_matter() {
    let computer = Computer::new();
    let fonts = computer.fonts();
    let font = fonts.of_family(FAMILY, 400);
    assert!(font.is_some());
    assert_eq!(fonts.of_family(&FAMILY.to_lowercase(), 400), font);
    assert_eq!(fonts.of_family(&FAMILY.to_uppercase(), 400), font);
}

#[test]
fn what_is_not_installed_has_no_font() {
    let computer = Computer::new();
    let fonts = computer.fonts();
    // A Mac does have the last two, but they only hold placeholders.
    for family in ["Not Installed", "", "LastResort", ".LastResort"] {
        assert_eq!(fonts.of_family(family, 400), None, "{family:?}");
    }
}

#[test]
fn the_default_comes_first_and_every_family_after_it() {
    let computer = Computer::new();
    let fonts = computer.fonts();
    let mut defaults = fonts.defaults(400);
    let first = defaults.next().unwrap();
    assert!(open(&first, |face| face.glyph_index('a').is_some()));
    let families: HashSet<_> = defaults.map(|font| font.family().to_owned()).collect();
    // The family of the default comes again when it is its turn.
    for family in [FAMILY, VARIABLE, first.family()] {
        assert!(families.contains(family), "{family}");
    }
}

#[test]
fn a_letter_that_a_family_lacks_comes_from_another() {
    let computer = Computer::new();
    let fonts = computer.fonts();
    let font = fonts.of_family(FAMILY, 400).unwrap();
    assert!(open(&font, |face| face.glyph_index(LACKING).is_none()));
    for family in [FAMILY, "Not Installed"] {
        let font = fonts.with_character(family, 400, LACKING).unwrap();
        assert!(open(&font, |face| face.glyph_index(LACKING).is_some()));
    }
    // What it has comes from itself.
    let font = fonts.with_character(FAMILY, 400, 'a').unwrap();
    assert_eq!(font.family(), FAMILY);
    // This one means nothing. A Mac would show a placeholder.
    assert_eq!(fonts.with_character(FAMILY, 400, '\u{378}'), None);
}

#[test]
fn a_variable_font_comes_with_its_values() {
    let computer = Computer::new();
    let fonts = computer.fonts();
    let [light, bold] = [300, 700].map(|weight| {
        let data = fonts.of_family(VARIABLE, weight).unwrap().read().unwrap();
        // The upper half is the number of a style, which is no position.
        let face = Face::parse(&data.bytes, data.index & 0xffff).unwrap();
        // Windows also knows axes that the font doesn't have.
        let tags: HashSet<_> = data.axes.iter().map(|axis| axis.tag).collect();
        let expected = face.variation_axes().into_iter();
        assert_eq!(tags, expected.map(|axis| axis.tag.to_bytes()).collect());
        let mut axes = data.axes.into_iter();
        axes.find(|axis| axis.tag == *b"wght").unwrap().value
    });
    assert!(light < bold, "{light} and {bold}");
}

#[test]
fn the_same_font_is_equal() {
    let computer = Computer::new();
    let answers = [400, 700, 400, 700].map(|weight| {
        let font = computer.fonts().of_family(FAMILY, weight);
        font.unwrap()
    });
    assert_eq!(answers[0], answers[2]);
    assert_ne!(answers[0], answers[1]);
    assert_eq!(HashSet::from(answers).len(), 2);
}

#[test]
fn a_copy_outlives_its_font() {
    let computer = Computer::new();
    let fonts = computer.fonts();
    let font = fonts.of_family(FAMILY, 400).unwrap();
    let copies = vec![font.clone(); 20];
    drop(font);
    let again = fonts.of_family(FAMILY, 400).unwrap();
    assert!(copies.iter().all(|copy| *copy == again));
}

#[test]
fn several_threads_get_the_same_answers() {
    let computer = Computer::new();
    let ask = |fonts: &InstalledFonts| {
        let mut answers = Vec::new();
        for weight in (100..=900).step_by(50) {
            answers.push(fonts.defaults(weight).next());
            for family in [FAMILY, VARIABLE, "Not Installed"] {
                answers.push(fonts.of_family(family, weight));
                for character in ['a', LACKING, '\u{378}'] {
                    answers.push(fonts.with_character(family, weight, character));
                }
            }
        }
        answers
    };
    let shared = computer.fonts();
    let expected = ask(&shared);
    thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| {
                assert!(ask(&shared) == expected);
                assert!(ask(&computer.fonts()) == expected);
            });
        }
    });
}
