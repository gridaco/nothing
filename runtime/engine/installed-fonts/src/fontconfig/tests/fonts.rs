//! Fonts to install, made from the ones of this repository.

use std::collections::BTreeMap;
use ttf_parser::{RawFace, Tag, name_id};

/// Aileron Black. It has two names for its family.
pub fn aileron() -> &'static [u8] {
    include_bytes!("../../../../../fixtures/fonts/Aileron-Black.otf")
}

/// Its tables.
pub struct Font(BTreeMap<Tag, Vec<u8>>);

impl Font {
    /// Grid Sans under another name and weight. It still looks the same.
    pub fn grid_sans(family: &str, weight: u16) -> Self {
        let file = include_bytes!("../../../../../fixtures/fonts/NothingGridSans.ttf");
        let font = RawFace::parse(file, 0).unwrap();
        let tables = font.table_records.into_iter().map(|record| {
            let table = font.table(record.tag).unwrap();
            (record.tag, table.to_vec())
        });
        let mut font = Self(tables.collect());
        font.table(b"OS/2")[4..6].copy_from_slice(&weight.to_be_bytes());
        rename(font.table(b"name"), family);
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

/// Grid Sans has Mac Roman and Windows Unicode names. Point both the family
/// and full name records at new strings so short names like ".Last Resort"
/// keep their exact spelling even when the original name changes length.
fn rename(table: &mut Vec<u8>, family: &str) {
    assert!(family.is_ascii());
    let count = u16::from_be_bytes([table[2], table[3]]) as usize;
    let strings = u16::from_be_bytes([table[4], table[5]]) as usize;
    let mut append = |bytes: &[u8]| {
        let offset = u16::try_from(table.len() - strings).unwrap();
        table.extend_from_slice(bytes);
        numbers(&[u16::try_from(bytes.len()).unwrap(), offset])
    };
    let mac = append(family.as_bytes());
    let windows = append(&numbers(&family.encode_utf16().collect::<Vec<_>>()));
    for record in table[6..].chunks_exact_mut(12).take(count) {
        let id = u16::from_be_bytes([record[6], record[7]]);
        if matches!(id, name_id::FAMILY | name_id::FULL_NAME) {
            let replacement = match u16::from_be_bytes([record[0], record[1]]) {
                1 => &mac,
                3 => &windows,
                other => panic!("unexpected platform {other} in Grid Sans"),
            };
            record[8..12].copy_from_slice(replacement);
        }
    }
}
