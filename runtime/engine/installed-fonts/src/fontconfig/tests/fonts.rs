//! Fonts to install, made from the ones of this repository.

use std::collections::BTreeMap;
use ttf_parser::{RawFace, Tag};

/// Aileron Black. It has two names for its family.
pub fn aileron() -> &'static [u8] {
    include_bytes!("../../../../../fixtures/fonts/Aileron-Black.otf")
}

/// Its tables.
pub struct Font(BTreeMap<Tag, Vec<u8>>);

impl Font {
    /// Grid Sans under a name of the same length, and with another weight. It
    /// still looks the same.
    pub fn grid_sans(family: &str, weight: u16) -> Self {
        let file = include_bytes!("../../../../../fixtures/fonts/NothingGridSans.ttf");
        let font = RawFace::parse(file, 0).unwrap();
        let tables = font.table_records.into_iter().map(|record| {
            let table = font.table(record.tag).unwrap();
            (record.tag, table.to_vec())
        });
        let mut font = Self(tables.collect());
        font.table(b"OS/2")[4..6].copy_from_slice(&weight.to_be_bytes());
        let names = font.table(b"name");
        replace(names, "Nothing Grid Sans".as_bytes(), family.as_bytes());
        replace(names, &utf16("Nothing Grid Sans"), &utf16(family));
        font
    }

    /// Calls it narrow. It still looks the same.
    pub fn narrow(mut self) -> Self {
        self.table(b"OS/2")[6..8].copy_from_slice(&3_u16.to_be_bytes());
        self
    }

    /// Calls it slanted. It still looks the same.
    pub fn slanted(mut self) -> Self {
        self.table(b"OS/2")[62..64].copy_from_slice(&1_u16.to_be_bytes());
        self
    }

    pub fn with_version(mut self, number: u16) -> Self {
        self.table(b"head")[4..6].copy_from_slice(&number.to_be_bytes());
        self
    }

    /// Lets the weight go from 100 to 900 and names a style with one of them.
    /// 400 stays the default.
    pub fn with_style(mut self, weight: u16) -> Self {
        let glyphs = u16::from_be_bytes(self.table(b"maxp")[4..6].try_into().unwrap());
        // Version 1.0, where the axes are, how many of which size, and the
        // same for the styles.
        let mut fvar = numbers(&[1, 0, 16, 2, 1, 20, 1, 8]);
        fvar.extend(b"wght");
        // From, default, to, no flags, and any name.
        fvar.extend(numbers(&[100, 0, 400, 0, 900, 0, 0, 2]));
        // Any name, no flags, and the weight.
        fvar.extend(numbers(&[2, 0, weight, 0]));
        // Version 1.0, one axis, nothing shared, and no change to any glyph.
        let end = 20 + 2 * (glyphs + 1);
        let mut gvar = numbers(&[1, 0, 1, 0, 0, end, glyphs, 0, 0, end]);
        gvar.resize(end.into(), 0);
        self.0.insert(Tag::from_bytes(b"fvar"), fvar);
        self.0.insert(Tag::from_bytes(b"gvar"), gvar);
        self
    }

    fn table(&mut self, tag: &[u8; 4]) -> &mut Vec<u8> {
        self.0.get_mut(&Tag::from_bytes(tag)).unwrap()
    }

    pub fn file(&self) -> Vec<u8> {
        self.from(0)
    }

    /// As it has to be if it starts at this place in a file.
    fn from(&self, start: usize) -> Vec<u8> {
        let mut head = numbers(&[1, 0, self.0.len() as u16, 0, 0, 0]);
        let mut data = Vec::new();
        for (tag, table) in &self.0 {
            let place = start + 12 + 16 * self.0.len() + data.len();
            head.extend(tag.to_bytes());
            // Nobody looks at the checksum.
            for number in [0, place, table.len()] {
                head.extend((number as u32).to_be_bytes());
            }
            data.extend(table);
            data.resize(data.len().next_multiple_of(4), 0);
        }
        head.extend(data);
        head
    }
}

/// Several fonts in one file.
pub fn collection(fonts: &[Font]) -> Vec<u8> {
    let mut head = b"ttcf".to_vec();
    head.extend(numbers(&[1, 0, 0, fonts.len() as u16]));
    let mut data = Vec::new();
    for font in fonts {
        let place = 12 + 4 * fonts.len() + data.len();
        head.extend((place as u32).to_be_bytes());
        data.extend(font.from(place));
    }
    head.extend(data);
    head
}

fn numbers(numbers: &[u16]) -> Vec<u8> {
    numbers
        .iter()
        .flat_map(|number| number.to_be_bytes())
        .collect()
}

fn utf16(text: &str) -> Vec<u8> {
    numbers(&text.encode_utf16().collect::<Vec<_>>())
}

/// Replaces every occurrence. Both have the same length.
fn replace(bytes: &mut [u8], old: &[u8], new: &[u8]) {
    for start in 0..=bytes.len() - old.len() {
        let part = &mut bytes[start..start + old.len()];
        if part == old {
            part.copy_from_slice(new);
        }
    }
}
