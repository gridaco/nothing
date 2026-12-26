//! A font that was read, and the outlines of its glyphs.
use nothing_installed_fonts::InstalledFont;
use nothing_picture::{Outline, Pen, Point, Rule};
use rustybuzz::{
    Face, Variation,
    ttf_parser::{GlyphId, OutlineBuilder, Tag},
};
use std::sync::Arc;

pub(crate) struct ResolvedFace {
    pub(crate) family: String,
    bytes: Arc<[u8]>,
    index: u32,
    variations: Vec<Variation>,
}

impl ResolvedFace {
    /// `None` if these bytes hold no such face.
    pub(crate) fn new(family: String, bytes: Arc<[u8]>, index: u32) -> Option<Self> {
        Face::from_slice(&bytes, index)?;
        Some(Self {
            family,
            bytes,
            index,
            variations: Vec::new(),
        })
    }

    /// `None` if it can't be read.
    pub(crate) fn installed(font: &InstalledFont) -> Option<Self> {
        let data = font.read().ok()?;
        let mut face = Self::new(font.family().to_owned(), data.bytes.into(), data.index)?;
        if face.face().is_variable() {
            let axes = data.axes.iter().map(|axis| Variation {
                tag: Tag::from_bytes(&axis.tag),
                value: axis.value,
            });
            face.variations = axes.collect();
        }
        Some(face)
    }

    pub(crate) fn same_font(&self, other: &Self) -> bool {
        self.index == other.index
            && Arc::ptr_eq(&self.bytes, &other.bytes)
            && self.variations == other.variations
    }

    pub(crate) fn face(&self) -> Face<'_> {
        let mut face = Face::from_slice(&self.bytes, self.index).expect("validated face");
        face.set_variations(&self.variations);
        face
    }
}

/// A glyph where it stands, with so many units for each of the font's. `None`
/// if the font has no outline for it.
pub(crate) fn glyph(face: &Face<'_>, id: GlyphId, at: Point, scale: f64) -> Option<Outline> {
    let mut glyph = Glyph {
        pen: Pen::default(),
        at,
        scale,
    };
    face.outline_glyph(id, &mut glyph)?;
    Some(Outline::Trace(glyph.pen.finish(Rule::NonZero)))
}

/// Draws a glyph where it stands.
struct Glyph {
    pen: Pen,
    at: Point,
    scale: f64,
}

impl Glyph {
    fn point(&self, x: f32, y: f32) -> Point {
        // A font counts upwards.
        let [right, down] = self.at;
        let [x, y] = [x, y].map(|n| f64::from(n) * self.scale);
        [right + x, down - y]
    }
}

impl OutlineBuilder for Glyph {
    fn move_to(&mut self, x: f32, y: f32) {
        self.pen.start(self.point(x, y));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.pen.line(self.point(x, y));
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.pen.quad(self.point(x1, y1), self.point(x, y));
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.pen
            .cubic(self.point(x1, y1), self.point(x2, y2), self.point(x, y));
    }

    fn close(&mut self) {
        self.pen.close();
    }
}
