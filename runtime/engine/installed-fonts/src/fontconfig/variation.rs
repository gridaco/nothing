//! Fontconfig names the styles of a variable font, but not their axis values.
//! They are in the font.

use crate::Axis;
use ttf_parser::{RawFace, Tag};

/// Where the font at this position stands on its axes. None if it has none.
///
/// The lower half of the position is the number of the font in its file. The
/// upper half is the number of a style that the font names, from 1. Without
/// one all axes stand at their defaults.
pub fn axes(bytes: &[u8], position: u32) -> Option<Vec<Axis>> {
    let font = RawFace::parse(bytes, position & 0xffff).ok()?;
    let table = font.table(Tag::from_bytes(b"fvar"))?;
    let number = |at: usize| {
        Some(usize::from(u16::from_be_bytes(
            *table.get(at..)?.first_chunk()?,
        )))
    };
    let fixed = |at: usize| Some(i32::from_be_bytes(*table.get(at..)?.first_chunk()?));
    let [first_axis, axis_count, axis_size] = [number(4)?, number(8)?, number(10)?];
    let [style_count, style_size] = [number(12)?, number(14)?];

    let style = match (position >> 16) as usize {
        0 => None,
        style if style <= style_count => {
            // Its coordinates follow a name and flags.
            Some(first_axis + axis_count * axis_size + (style - 1) * style_size + 4)
        }
        _ => return None,
    };
    (0..axis_count)
        .map(|number| {
            let axis = first_axis + number * axis_size;
            let value = match style {
                Some(coordinates) => fixed(coordinates + 4 * number)?,
                // Follows a tag and the lowest value.
                None => fixed(axis + 8)?,
            };
            Some(Axis {
                tag: *table.get(axis..)?.first_chunk()?,
                value: value as f32 / 65536.,
            })
        })
        .collect()
}
