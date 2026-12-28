mod fonts;

use super::{Config, Fonts, Turn, scaled, variation};
use crate::{Axis, InstalledFonts};
use fonts::{Font, aileron, collection};
use std::{
    ffi::CString,
    fs::{self, File},
    io,
    os::unix::ffi::OsStrExt,
    path::PathBuf,
    sync::mpsc,
    thread,
    time::{Duration, SystemTime},
};
use tempfile::TempDir;

/// A folder with fonts and rules. Nothing else is installed.
pub struct Folder(TempDir);

impl Folder {
    /// A family with a font for each weight, a variable one and one more. The
    /// order is that of the files.
    ///
    /// The first rule names a family that replaces another. The second suggests
    /// a family for whatever is asked. A font that has all letters of the
    /// user's language would come before that, so no language is preferred.
    pub fn new() -> Self {
        let folder = Self::empty(
            r#"<alias binding="same">
                <family>Replaced</family>
                <accept><family>Aileron</family></accept>
            </alias>
            <match>
                <edit name="family" mode="append_last"><string>Nothing Axis Sans</string></edit>
                <edit name="lang"><string>und</string></edit>
            </match>"#,
        );
        folder.add("1.ttf", &Font::grid_sans("Nothing Grid Sans", 700).file());
        folder.add("2.ttc", &variable_and_regular());
        folder.add("3.otf", aileron());
        folder
    }

    /// Only with rules.
    fn empty(rules: &str) -> Self {
        let folder = Self(tempfile::tempdir().unwrap());
        fs::create_dir(folder.path("fonts")).unwrap();
        let rules = format!(
            "<fontconfig><dir>{}</dir><cachedir>{}</cachedir>{rules}</fontconfig>",
            folder.path("fonts").display(),
            folder.path("cache").display(),
        );
        fs::write(folder.path("fonts.conf"), rules).unwrap();
        folder
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    fn add(&self, name: &str, font: &[u8]) {
        fs::write(self.path("fonts").join(name), font).unwrap();
    }

    /// Everything that is in the folder now.
    pub fn fonts(&self) -> InstalledFonts {
        let rules = CString::new(self.path("fonts.conf").to_str().unwrap()).unwrap();
        let turn = Turn::wait();
        InstalledFonts(Fonts::of(Config::from_file(&rules, &turn), &turn))
    }
}

/// A file with two fonts. Fontconfig 2.13.1 only knows the styles of variable
/// fonts in such a file if the first one is variable.
fn variable_and_regular() -> Vec<u8> {
    collection(&[
        Font::grid_sans("Nothing Axis Sans", 400).with_style(700),
        Font::grid_sans("Nothing Grid Sans", 400),
    ])
}

#[test]
fn a_rule_can_name_another_family() {
    let folder = Folder::new();
    let font = folder.fonts().of_family("Replaced", 400).unwrap();
    assert_eq!(font.family(), "Aileron");
    // The other rule suggests a family for this one too. That's no answer.
    assert_eq!(folder.fonts().of_family("Not Installed", 400), None);
}

/// The families in the order of their files. The default can be a style of a
/// variable font, whose number is in the upper half of the position. The
/// engine doesn't open those today, so what comes next matters.
#[test]
fn the_families_follow_the_default_in_their_order() {
    let folder = Folder::new();
    let answers: Vec<_> = folder
        .fonts()
        .defaults(700)
        .map(|font| (font.family().to_owned(), font.read().unwrap().index))
        .collect();
    let expected = [
        ("Nothing Axis Sans", 1 << 16),
        ("Nothing Grid Sans", 0),
        ("Nothing Axis Sans", 1 << 16),
        ("Aileron", 0),
        // The last font has two names.
        ("Aileron", 0),
    ];
    assert_eq!(
        answers,
        expected.map(|(name, index)| (name.to_owned(), index))
    );
}

#[test]
fn a_variable_font_stands_at_its_defaults_or_at_a_style() {
    let folder = Folder::new();
    for (weight, index, value) in [(400, 0, 400.), (700, 1 << 16, 700.)] {
        let font = folder
            .fonts()
            .of_family("Nothing Axis Sans", weight)
            .unwrap();
        let data = font.read().unwrap();
        assert_eq!((data.index, data.axes), (index, vec![weight_axis(value)]));
    }
}

#[test]
fn both_halves_of_a_position_count() {
    let files = [
        variable_and_regular(),
        collection(&[
            Font::grid_sans("Nothing Grid Sans", 400),
            Font::grid_sans("Nothing Axis Sans", 400).with_style(700),
        ]),
    ];
    for (variable, file) in files.iter().enumerate() {
        let variable = variable as u32;
        let axes = |position| variation::axes(file, position);
        assert_eq!(axes(variable), Some(vec![weight_axis(400.)]));
        assert_eq!(axes(1 << 16 | variable), Some(vec![weight_axis(700.)]));
        // There is only one style, only two fonts, and the other has no axes.
        for position in [2 << 16 | variable, 2, 1 - variable] {
            assert_eq!(axes(position), None);
        }
    }
    // A broken file is no reason to stop.
    let file = &files[0];
    for length in 0..file.len() {
        variation::axes(&file[..length], 1 << 16);
    }
}

fn weight_axis(value: f32) -> Axis {
    let tag = *b"wght";
    Axis { tag, value }
}

/// The rules get to know that the font should be upright and that no language
/// is preferred, but not which character it is. The family of the text only
/// suggests itself, so the one that a rule names comes before it.
#[test]
fn a_rule_can_name_the_family_for_a_character() {
    let folder = Folder::empty(
        r#"<match>
            <test name="lang"><string>und</string></test>
            <test name="slant"><int>0</int></test>
            <test name="width"><int>100</int></test>
            <edit name="family" mode="append_last" binding="strong">
                <string>Nothing Dark Sans</string>
            </edit>
        </match>
        <match>
            <test name="charset" compare="contains"><charset><int>0x61</int></charset></test>
            <edit name="family" mode="assign" binding="strong">
                <string>Nothing Late Sans</string>
            </edit>
        </match>"#,
    );
    for family in [
        "Nothing Grid Sans",
        "Nothing Dark Sans",
        "Nothing Late Sans",
    ] {
        folder.add(family, &Font::grid_sans(family, 400).file());
    }
    let fonts = folder.fonts();
    let font = fonts.with_character("Nothing Grid Sans", 400, 'a').unwrap();
    assert_eq!(font.family(), "Nothing Dark Sans");
}

/// Many systems have such a rule for families without a bold font.
#[test]
fn a_font_that_a_rule_makes_bolder_is_another_one() {
    let folder = Folder::empty(
        r#"<match target="font">
            <test target="pattern" name="weight" compare="more_eq"><const>bold</const></test>
            <edit name="embolden" mode="assign"><bool>true</bool></edit>
        </match>"#,
    );
    folder.add("1.ttf", &Font::grid_sans("Nothing Grid Sans", 400).file());
    let fonts = folder.fonts();
    let [regular, bolder] =
        [400, 700].map(|weight| fonts.of_family("Nothing Grid Sans", weight).unwrap());
    assert_ne!(regular, bolder);
    assert_eq!(regular.read().unwrap(), bolder.read().unwrap());
}

/// Two versions of a font can be installed, as part of the system and by hand.
#[test]
fn the_newer_version_answers() {
    let folder = Folder::empty("");
    let version = |number| Font::grid_sans("Nothing Grid Sans", 400).with_version(number);
    for (name, number) in [("1.ttf", 1), ("2.ttf", 3), ("3.ttf", 2)] {
        folder.add(name, &version(number).file());
    }
    let found = folder.fonts().of_family("Nothing Grid Sans", 400).unwrap();
    assert!(found.read().unwrap().bytes == version(3).file());
}

/// Other fonts of the family are narrow or slanted, as in DejaVu Sans.
#[test]
fn a_family_answers_upright_and_in_normal_width() {
    let folder = Folder::empty("");
    let font = || Font::grid_sans("Nothing Grid Sans", 400);
    folder.add("1.ttf", &font().narrow().file());
    folder.add("2.ttf", &font().slanted().file());
    folder.add("3.ttf", &font().file());
    let found = folder.fonts().of_family("Nothing Grid Sans", 400).unwrap();
    assert!(found.read().unwrap().bytes == font().file());
}

#[test]
fn a_font_that_comes_later_needs_a_new_value() {
    let folder = Folder::new();
    // Fontconfig only looks into a folder again if its time has changed, and
    // two quick changes can have the same one. So the first was a while ago.
    let a_while_ago = SystemTime::now() - Duration::from_secs(60);
    let fonts = File::open(folder.path("fonts")).unwrap();
    fonts.set_modified(a_while_ago).unwrap();

    let before = folder.fonts();
    folder.add("4.ttf", &Font::grid_sans("Nothing Late Sans", 400).file());
    assert_eq!(before.of_family("Nothing Late Sans", 400), None);
    assert!(folder.fonts().of_family("Nothing Late Sans", 400).is_some());
}

#[test]
fn a_font_that_is_gone_says_so() {
    let folder = Folder::new();
    let fonts = folder.fonts();
    let font = fonts.of_family("Aileron", 900).unwrap();
    let file = folder.path("fonts/3.otf");
    fs::remove_file(&file).unwrap();

    let error = font.read().unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::NotFound);
    assert!(error.to_string().starts_with(file.to_str().unwrap()));
    assert_eq!(fonts.of_family("Aileron", 900), None);
}

/// Fontconfig itself ignores the case of a path when it compares.
#[test]
fn two_files_are_two_fonts() {
    let folder = Folder::new();
    let font = folder.fonts().0.of_family("Aileron", 900).unwrap();
    let mut other = font.clone();
    assert!(font == other);
    other.file = folder.path("fonts/3.OTF");
    assert!(font != other);
}

/// Some systems keep all files under another folder, which the paths leave out.
/// What isn't there counts all the same.
#[test]
fn a_file_can_lie_under_a_root() {
    let folder = Folder::new();
    let (root, file) = (folder.path("root"), folder.path("fonts/3.otf"));
    let below = root.join(file.strip_prefix("/").unwrap());
    fs::create_dir_all(below.parent().unwrap()).unwrap();
    fs::copy(file, &below).unwrap();

    let mut fonts = folder.fonts().0;
    fonts.root = root.as_os_str().as_bytes().to_owned();
    let file_of = |family| fonts.of_family(family, 400).unwrap().file;
    assert_eq!(file_of("Aileron"), below);
    assert_eq!(file_of("Nothing Grid Sans"), folder.path("fonts/2.ttc"));
}

#[test]
fn a_font_with_placeholders_is_no_answer() {
    let folder = Folder::empty("");
    folder.add("1.ttf", &Font::grid_sans(".Last Resort", 400).file());
    let fonts = folder.fonts();
    assert_eq!(fonts.of_family(".Last Resort", 400), None);
    assert_eq!(fonts.with_character("Not Installed", 400, 'a'), None);
    assert_eq!(fonts.defaults(400).next(), None);
}

/// Asking from several threads can go well without turns too, even with an old
/// Fontconfig. So this looks at the turns themselves.
#[test]
fn only_one_thread_has_its_turn() {
    let folder = Folder::new();
    let [fonts, dropped_fonts] = [folder.fonts(), folder.fonts()];
    let font = fonts.of_family("Aileron", 900).unwrap();
    let [copy, dropped_copy] = [font.clone(), font.clone()];
    has_to_wait(|| fonts.of_family("Aileron", 900));
    has_to_wait(|| font.clone());
    has_to_wait(|| font == copy);
    has_to_wait(|| drop(dropped_copy));
    has_to_wait(|| drop(dropped_fonts));
}

/// Another thread can't do this as long as it is the turn of this one.
fn has_to_wait<T>(work: impl FnOnce() -> T + Send) {
    let turn = Turn::wait();
    let (sender, receiver) = mpsc::channel();
    thread::scope(|scope| {
        scope.spawn(move || {
            // Dropped after the message.
            let _result = work();
            sender.send(()).unwrap();
        });
        let done = receiver.recv_timeout(Duration::from_millis(50));
        drop(turn);
        assert!(done.is_err());
        receiver.recv().unwrap();
    });
}

/// Whatever is installed here, even if that is nothing.
#[test]
fn the_fonts_of_this_computer_can_be_read() {
    for font in InstalledFonts::new().unwrap().defaults(400).take(5) {
        assert!(!font.read().unwrap().bytes.is_empty());
    }
}

#[test]
fn weights_have_the_scale_of_fontconfig() {
    let weights = [1, 100, 150, 350, 380, 390, 400, 450, 650, 700, 1000, 2000];
    let expected = [0, 0, 20, 55, 75, 77, 80, 90, 190, 200, 215, 215];
    assert_eq!(weights.map(scaled), expected);
}
