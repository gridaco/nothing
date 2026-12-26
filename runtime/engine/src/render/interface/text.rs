//! Short text on one line.
use super::filled;
use crate::render::face::{self, ResolvedFace};
use nothing_installed_fonts::InstalledFonts;
use nothing_picture::{Cap, Color, Items, Join, Merge, Outline, Place, Shared, Stroke};
use rustybuzz::{Face, ttf_parser::GlyphId};
use std::{collections::HashMap, sync::Mutex};

/// The edge of a letter stands so far out from where the font has it, as a
/// share of the font's size. Without that, small light letters look thin on a
/// color. macOS makes them about as bold.
const BOLDER: f64 = 1. / 70.;

/// A font for what an app shows around a film.
pub struct InterfaceFont {
    face: ResolvedFace,
    /// What was written with it so far.
    letters: Mutex<HashMap<GlyphId, Letter>>,
}

/// A glyph in the units of its font.
struct Letter {
    /// How far away the next one begins.
    advance: f64,
    /// How far up and how far down it goes from the line, as the font has it.
    rows: [f64; 2],
    /// A space has none.
    outline: Option<Shared<Outline>>,
}

impl Letter {
    fn of(face: &Face<'_>, id: GlyphId) -> Self {
        let stroke = Stroke {
            width: 2. * BOLDER * f64::from(face.units_per_em()),
            cap: Cap::Butt,
            join: Join::Miter,
            limit: 4.,
        };
        let outline = face::glyph(face, id, [0.; 2], 1.);
        let around = outline.as_ref().map(|outline| outline.around(&Place::HERE));
        Self {
            advance: f64::from(face.glyph_hor_advance(id).unwrap_or(0)),
            rows: around.map_or([0.; 2], |around| [around.min[1], around.max[1]]),
            outline: outline.map(|outline| {
                let edge = outline.stroked(&stroke);
                Outline::merged(&[&outline, &edge], Merge::Union).into()
            }),
        }
    }
}

impl InterfaceFont {
    /// The font of a family that is installed. Without one it is the font that
    /// the system takes by itself. `None` if no font can be read.
    pub fn installed(family: Option<&str>) -> Option<Self> {
        let fonts = InstalledFonts::new().ok()?;
        let named = family.and_then(|family| fonts.of_family(family, 400));
        let mut fonts = named.into_iter().chain(fonts.defaults(400));
        fonts
            .find_map(|font| ResolvedFace::installed(&font))
            .map(Self::new)
    }

    fn new(face: ResolvedFace) -> Self {
        Self {
            face,
            letters: Mutex::default(),
        }
    }

    /// A line of text in this size. Each character has a glyph of its own, one
    /// after the other. Nothing else is done for a script that needs more, and
    /// no other font helps out where a glyph is missing.
    pub fn text(&self, text: &str, size: f64) -> Text {
        let face = self.face.face();
        let units = f64::from(face.units_per_em());
        let pixels = |length: f64| length * size / units;
        let mut letters = self.letters.lock().unwrap();
        let mut line = Text {
            scale: size / units,
            glyphs: Vec::new(),
            width: 0.,
            rows: [0.; 2],
        };
        for character in text.chars() {
            // The first glyph of a font says that a character is missing.
            let id = face.glyph_index(character).unwrap_or(GlyphId(0));
            let letter = letters.entry(id).or_insert_with(|| Letter::of(&face, id));
            if let Some(outline) = &letter.outline {
                line.glyphs.push((line.width, outline.clone()));
            }
            line.width += pixels(letter.advance);
            let [top, bottom] = letter.rows.map(pixels);
            line.rows = [
                line.rows[0].min(top.floor()),
                line.rows[1].max(bottom.ceil()),
            ];
        }
        line
    }
}

/// A line of text that is ready to be painted.
pub struct Text {
    /// Pixels for each unit of the font.
    scale: f64,
    /// How many pixels each glyph is away from the start of the line.
    glyphs: Vec<(f64, Shared<Outline>)>,
    width: f64,
    rows: [f64; 2],
}

impl Text {
    /// In pixels.
    pub fn width(&self) -> f64 {
        self.width
    }

    /// Where the first row of pixels begins that a glyph of the font touches,
    /// and where the last one ends, if the line stands on whole pixels. They are
    /// counted down from the line.
    pub fn rows(&self) -> [f64; 2] {
        self.rows
    }

    /// Write it from the zero point of `place` on. If that isn't slanted, each
    /// glyph stands on whole pixels, so that equal ones look the same.
    pub fn write(&self, items: &mut Items, place: &Place, color: Color) {
        for (along, outline) in &self.glyphs {
            let mut place = place.after(&Place::HERE.moved([*along, 0.]));
            if place.is_upright() {
                for row in [&mut place.across, &mut place.down] {
                    row[2] = row[2].round();
                }
            }
            let place = place.after(&Place::scaled([self.scale; 2]));
            items.push(place, filled(outline.clone(), color));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::interface::rgb;
    use nothing_picture::{Drawing, Kind, Shape};

    /// Each letter is a box from the line up to 0.6 of the size and down to
    /// 0.05 of it. It is as wide as the letter, 0.6 of the size.
    fn boxes() -> InterfaceFont {
        let bytes: &[u8] =
            include_bytes!("../../../../../ncf/conformance/attached-drawables/arithmetic.ttf");
        InterfaceFont::new(ResolvedFace::new("Boxes".into(), bytes.into(), 0).unwrap())
    }

    /// Where the letters of a text stand once it is written: left, top, right
    /// and bottom, in thousandths of a pixel.
    fn written(text: &Text, place: &Place) -> Vec<[i32; 4]> {
        let mut items = Items::default();
        text.write(&mut items, place, rgb(1, 2, 3));
        (items.iter())
            .map(|thing| match &thing.item.kind {
                Kind::Drawing(Drawing {
                    shape: Shape::Outline(outline),
                    ..
                }) => {
                    let around = outline.around(&thing.item.place);
                    let sides = [around.min[0], around.min[1], around.max[0], around.max[1]];
                    sides.map(|side| (side * 1000.).round() as i32)
                }
                _ => unreachable!("a letter is an outline"),
            })
            .collect()
    }

    #[test]
    fn a_line_is_as_long_as_its_characters_and_as_high_as_its_letters() {
        let font = boxes();
        // The font has no letter for the last two, and still they take room.
        let text = font.text("A B字\u{301}", 20.);
        assert_eq!(text.width(), 60.);
        assert_eq!(text.rows(), [-12., 1.]);
        assert_eq!(font.text(" ", 20.).rows(), [0., 0.]);
        assert_eq!(font.text("", 20.).width(), 0.);
        // Half of a row counts as a row.
        assert_eq!(font.text("A", 11.).rows(), [-7., 1.]);
    }

    #[test]
    fn letters_stand_on_whole_pixels_unless_the_line_is_slanted() {
        // In this size a letter is half a pixel bolder on each side.
        let text = boxes().text("A B", 35.);
        let start = [3.3, 40.6];
        assert_eq!(
            written(&text, &Place::HERE.moved(start)),
            [
                [2_500, 19_500, 24_500, 43_250],
                [44_500, 19_500, 66_500, 43_250]
            ]
        );
        // The same goes for a line that runs down.
        assert_eq!(
            written(&text, &Place::turned(90.).moved(start)),
            [
                [750, 40_500, 24_500, 62_500],
                [750, 82_500, 24_500, 104_500]
            ]
        );
        let slanted = Place::turned(30.).moved(start);
        let left = slanted.at([-0.5, 2.25])[0];
        assert_eq!(
            written(&text, &slanted)[0][0],
            (left * 1000.).round() as i32
        );
    }

    #[test]
    fn another_font_helps_out_for_a_family_that_is_not_installed() {
        let named = InterfaceFont::installed(Some("There is no such family"));
        let width = |font: InterfaceFont| font.text("12 × 7", 11.).width();
        assert_eq!(named.map(width), InterfaceFont::installed(None).map(width));
    }
}
