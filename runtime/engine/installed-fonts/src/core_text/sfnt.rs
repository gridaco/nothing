//! Core Text hands out the tables of a font one by one. This puts them into
//! one file again.

/// The formats that `kCTFontFormatAttribute` names.
const POSTSCRIPT_OUTLINES: i32 = 1;
const TRUETYPE_OUTLINES: i32 = 2;
const TRUETYPE: i32 = 3;
const POSTSCRIPT: i32 = 4;
const BITMAP: i32 = 5;

type Tag = [u8; 4];

/// A font file with these tables, in this order.
pub fn file(format: Option<i32>, tables: &[(Tag, Vec<u8>)]) -> Vec<u8> {
    let count = tables.len() as u16;
    // Half of what the format asks for if the count is 2, 4, 8 and so on, or one
    // more than that. Nobody reads these three numbers, and Skia writes the same
    // ones.
    let mut selector = 0;
    while 1 << selector < count >> 1 {
        selector += 1;
    }
    let range = 16 << selector;

    let mut file = Vec::new();
    file.extend(kind(format, tables));
    for number in [count, range, selector, (count << 4).wrapping_sub(range)] {
        file.extend(number.to_be_bytes());
    }
    let mut offset = 12 + 16 * tables.len();
    for (tag, table) in tables {
        file.extend(tag);
        for number in [checksum(table), offset as u32, table.len() as u32] {
            file.extend(number.to_be_bytes());
        }
        offset += table.len().next_multiple_of(4);
    }
    for (_, table) in tables {
        file.extend(table);
        file.resize(file.len().next_multiple_of(4), 0);
    }
    file
}

/// The first four bytes, which say what kind of outlines the font has.
fn kind(format: Option<i32>, tables: &[(Tag, Vec<u8>)]) -> Tag {
    let has = |wanted: [&Tag; 2]| tables.iter().any(|(tag, _)| wanted.contains(&tag));
    match format {
        Some(POSTSCRIPT_OUTLINES) => *b"OTTO",
        Some(TRUETYPE_OUTLINES) => [0, 1, 0, 0],
        Some(TRUETYPE | BITMAP) => *b"true",
        // Core Text also says this about fonts that aren't Type 1.
        Some(POSTSCRIPT) if has([b"TYP1", b"CID "]) => *b"typ1",
        Some(POSTSCRIPT) => *b"OTTO",
        _ if has([b"CFF ", b"CFF2"]) => *b"OTTO",
        _ => [0, 1, 0, 0],
    }
}

fn checksum(table: &[u8]) -> u32 {
    table.chunks(4).fold(0, |sum: u32, chunk| {
        let mut word = [0; 4];
        word[..chunk.len()].copy_from_slice(chunk);
        sum.wrapping_add(u32::from_be_bytes(word))
    })
}

#[cfg(test)]
mod tests {
    use super::{BITMAP, POSTSCRIPT, POSTSCRIPT_OUTLINES, TRUETYPE, TRUETYPE_OUTLINES, file};
    use ttf_parser::{RawFace, Tag};

    #[test]
    fn every_table_stays_as_it_was() {
        let fonts: [&[u8]; 2] = [
            include_bytes!("../../../../fixtures/fonts/NothingGridSans.ttf"),
            include_bytes!("../../../../fixtures/fonts/Aileron-Black.otf"),
        ];
        for original in fonts {
            let original = RawFace::parse(original, 0).unwrap();
            let table = |tag| original.table(tag).unwrap().to_vec();
            let tables: Vec<_> = original
                .table_records
                .into_iter()
                .map(|record| (record.tag.to_bytes(), table(record.tag)))
                .collect();

            let copy = file(None, &tables);
            let copy = RawFace::parse(&copy, 0).unwrap();
            assert_eq!(copy.table_records.len() as usize, tables.len());
            for (before, after) in original.table_records.into_iter().zip(copy.table_records) {
                assert_eq!(before.tag, after.tag);
                assert_eq!(original.table(before.tag), copy.table(after.tag));
                // This one holds a sum of the whole file, which its own sum
                // leaves out in the original.
                if before.tag != Tag::from_bytes(b"head") {
                    assert_eq!(before.check_sum, after.check_sum);
                }
            }
        }
    }

    /// After the count of the tables: 16 times a power of two, which power that
    /// is, and what is left of 16 times the count.
    #[test]
    fn the_head_has_the_numbers_of_skia() {
        for expected in [
            [1, 16, 0, 0],
            [2, 16, 0, 16],
            [5, 32, 1, 48],
            [6, 64, 2, 32],
            [8, 64, 2, 64],
            [10, 128, 3, 32],
        ] {
            let count = expected[0] as usize;
            let file = file(None, &vec![(*b"glyf", Vec::new()); count]);
            let numbers = file[4..12].chunks(2);
            let numbers = numbers.map(|bytes| u16::from_be_bytes([bytes[0], bytes[1]]));
            assert!(numbers.eq(expected), "{count} tables");
        }
    }

    #[test]
    fn the_first_bytes_say_what_kind_of_outlines_there_are() {
        let kinds = [
            (Some(TRUETYPE_OUTLINES), b"glyf", *b"\0\x01\0\0"),
            (Some(TRUETYPE), b"glyf", *b"true"),
            (Some(BITMAP), b"sbix", *b"true"),
            (Some(POSTSCRIPT_OUTLINES), b"CFF ", *b"OTTO"),
            (Some(POSTSCRIPT), b"CFF ", *b"OTTO"),
            (Some(POSTSCRIPT), b"TYP1", *b"typ1"),
            (None, b"CFF2", *b"OTTO"),
            (None, b"glyf", *b"\0\x01\0\0"),
        ];
        for (format, table, expected) in kinds {
            let file = file(format, &[(*table, Vec::new())]);
            assert_eq!(file[..4], expected, "{format:?}, {table:?}");
        }
    }
}
