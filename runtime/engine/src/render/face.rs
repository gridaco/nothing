//! A font that was read, and the outlines of its glyphs.
use nothing_installed_fonts::InstalledFont;
use nothing_picture::{Outline, Pen, Point, Rule};
use rustybuzz::{
    Direction, Face, Language, Script, ShapePlan, Variation,
    ttf_parser::{GlyphId, OutlineBuilder, Tag},
};
use std::sync::{Arc, Mutex, PoisonError};
use yoke::{Yoke, Yokeable};

#[derive(Yokeable)]
struct Tables<'a>(Face<'a>);

pub(crate) struct ResolvedFace {
    pub(crate) family: String,
    /// The file, and what was read from it. That takes longer than to set a
    /// line, so it's done once.
    tables: Yoke<Tables<'static>, Arc<[u8]>>,
    index: u32,
    variations: Vec<Variation>,
    /// One for each script and direction that somebody asked for.
    plans: Mutex<Vec<(Script, Direction, Arc<ShapePlan>)>>,
}

impl ResolvedFace {
    /// `None` if these bytes hold no such face.
    pub(crate) fn new(family: String, bytes: Arc<[u8]>, index: u32) -> Option<Self> {
        Self::varied(family, bytes, index, Vec::new())
    }

    /// The same for a place on the axes of a variable font.
    fn varied(
        family: String,
        bytes: Arc<[u8]>,
        index: u32,
        mut variations: Vec<Variation>,
    ) -> Option<Self> {
        let tables = Yoke::try_attach_to_cart(bytes, |bytes| {
            let mut face = Face::from_slice(bytes, index).ok_or(())?;
            if !face.is_variable() {
                variations.clear();
            }
            face.set_variations(&variations);
            Ok::<_, ()>(Tables(face))
        });
        Some(Self {
            family,
            tables: tables.ok()?,
            index,
            variations,
            plans: Mutex::default(),
        })
    }

    /// `None` if it can't be read.
    pub(crate) fn installed(font: &InstalledFont) -> Option<Self> {
        let data = font.read().ok()?;
        let axes = data.axes.iter().map(|axis| Variation {
            tag: Tag::from_bytes(&axis.tag),
            value: axis.value,
        });
        let family = font.family().to_owned();
        Self::varied(family, data.bytes.into(), data.index, axes.collect())
    }

    pub(crate) fn same_font(&self, other: &Self) -> bool {
        let [bytes, others] = [self, other].map(|face| face.tables.backing_cart());
        self.index == other.index
            && Arc::ptr_eq(bytes, others)
            && self.variations == other.variations
    }

    pub(crate) fn face(&self) -> &Face<'_> {
        &self.tables.get().0
    }

    /// Which rules of the font apply to a script. Finding that out takes longer
    /// than setting a word.
    pub(crate) fn plan(&self, script: Script, direction: Direction) -> Arc<ShapePlan> {
        let mut plans = self.plans.lock().unwrap_or_else(PoisonError::into_inner);
        let known = plans.iter().find(|it| (it.0, it.1) == (script, direction));
        if let Some((.., plan)) = known {
            return Arc::clone(plan);
        }
        let plan = ShapePlan::new(self.face(), direction, Some(script), Some(&language()), &[]);
        let plan = Arc::new(plan);
        plans.push((script, direction, Arc::clone(&plan)));
        plan
    }
}

/// A text doesn't say which language it is in.
pub(crate) fn language() -> Language {
    "und".parse().expect("OpenType language")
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

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::Result;
    use nothing_picture::Place;
    use std::path::Path;

    #[test]
    fn a_variable_font_has_the_weight_that_was_asked_for() -> Result<()> {
        let fonts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/fonts");
        let read = |path| std::fs::read(fonts.join(path)).map(Arc::<[u8]>::from);
        let at = |bytes: &Arc<[u8]>, value| {
            let weight = Variation {
                tag: Tag::from_bytes(b"wght"),
                value,
            };
            ResolvedFace::varied("Font".into(), Arc::clone(bytes), 0, vec![weight]).unwrap()
        };
        let stem = |face: &ResolvedFace| {
            let face = face.face();
            let id = face.glyph_index('l').unwrap();
            let letter = glyph(face, id, [0.; 2], 1.).unwrap();
            let [width, _] = letter.around(&Place::HERE).sides();
            width
        };

        let inter = read("Inter/Inter-VariableFont_opsz,wght.ttf")?;
        let [regular, same, bold] = [400., 400., 700.].map(|weight| at(&inter, weight));
        assert!(regular.same_font(&same) && !regular.same_font(&bold));
        assert_eq!(stem(&regular), stem(&same));
        assert!(stem(&bold) > 1.3 * stem(&regular));

        // Most fonts have only one.
        let blank = read("Adobe_Blank/AdobeBlank.ttf")?;
        assert!(at(&blank, 400.).same_font(&at(&blank, 700.)));
        Ok(())
    }
}
