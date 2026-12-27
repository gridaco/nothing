//! The lines that a text was set in, for when the same letters are asked for
//! again in the same styles. The diagnostics of a text are found anew.
use super::{
    paragraph::{Paragraph, Style},
    shape::Line,
};
use crate::render::ncf::{
    fonts::FontEnvironment,
    recent::{Limits, Recent, hash},
};
use anyhow::Result;
use std::sync::{Arc, Weak};
use unicode_bidi::Level;

const LIMITS: Limits = Limits {
    all: 32 << 20,
    unused: 1 << 20,
};

/// Everything that decides which glyphs there are and where a line ends.
struct Key {
    /// A letter that a font lacks is looked for in the others.
    fonts: Weak<FontEnvironment>,
    copy: Box<str>,
    /// Where each run ends, and its style.
    runs: Box<[(usize, Style)]>,
    width: Option<u64>,
    direction: Level,
}

/// All about a run that decides which glyphs its letters get. The fill doesn't.
fn setting(end: usize, style: &Style) -> (usize, usize, &str, u64, u16) {
    let face = Arc::as_ptr(&style.face).addr();
    (end, face, &style.family, style.size.to_bits(), style.weight)
}

/// A paragraph that is asked for.
pub(super) struct Asked<'a> {
    pub(super) fonts: &'a Arc<FontEnvironment>,
    pub(super) paragraph: &'a Paragraph<'a, 'a>,
    pub(super) width: Option<f64>,
    pub(super) direction: Level,
}

impl Asked<'_> {
    fn hash(&self) -> u64 {
        let Paragraph { copy, runs, .. } = self.paragraph;
        let settings = runs.iter().map(|run| setting(run.end, &run.style));
        let fonts = Arc::as_ptr(self.fonts).addr();
        let width = self.width.map(f64::to_bits);
        let of_all = hash((fonts, copy, width, self.direction.number()));
        settings.fold(of_all, |before, setting| hash((before, setting)))
    }

    fn is(&self, key: &Key) -> bool {
        let Paragraph { copy, runs, .. } = self.paragraph;
        let mut pairs = key.runs.iter().zip(runs);
        key.fonts.as_ptr() == Arc::as_ptr(self.fonts)
            && *key.copy == **copy
            && key.width == self.width.map(f64::to_bits)
            && key.direction == self.direction
            && key.runs.len() == runs.len()
            && pairs.all(|((end, style), run)| setting(*end, style) == setting(run.end, &run.style))
    }

    fn key(&self) -> Key {
        let Paragraph { copy, runs, .. } = self.paragraph;
        let runs = runs.iter().map(|run| (run.end, run.style.clone()));
        Key {
            fonts: Arc::downgrade(self.fonts),
            copy: copy.as_str().into(),
            runs: runs.collect(),
            width: self.width.map(f64::to_bits),
            direction: self.direction,
        }
    }
}

/// About how much memory these take.
fn bytes(key: &Key, lines: &[Line]) -> usize {
    let runs = key.runs.iter().map(|(_, style)| style.family.len());
    let lines = lines
        .iter()
        .map(|line| size_of_val(line) + size_of_val(&*line.glyphs));
    key.copy.len() + size_of_val(&*key.runs) + runs.sum::<usize>() + lines.sum::<usize>()
}

pub(in crate::render::ncf) struct Lines(Recent<Key, Arc<[Line]>>);

impl Default for Lines {
    fn default() -> Self {
        Self(Recent::new(LIMITS))
    }
}

impl Lines {
    pub(in crate::render::ncf) fn begin_picture(&self) {
        self.0.begin_picture(|key| key.fonts.strong_count() > 0);
    }

    /// The lines of a paragraph. It is set only if they aren't kept yet.
    pub(super) fn get(
        &self,
        asked: Asked<'_>,
        set: impl FnOnce() -> Result<Vec<Line>>,
    ) -> Result<Arc<[Line]>> {
        let hash = asked.hash();
        if let Some(lines) = self.0.find(hash, |key| asked.is(key)) {
            return Ok(lines);
        }
        let lines: Arc<[Line]> = set()?.into();
        // A snapshot notes only now that it lacks a font for one of the letters.
        if !asked.fonts.lacks_fallback() {
            let key = asked.key();
            let bytes = bytes(&key, &lines);
            self.0.keep(hash, key, &lines, bytes);
        }
        Ok(lines)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::ncf::{
        Scene,
        testing::{BOXES, Kept, MOVES, describe_again, text_scene, text_scene_in},
    };

    /// A scene in the same fonts.
    fn like(scene: &Scene, text: &str) -> Result<Scene> {
        Ok(Scene {
            fonts: Arc::clone(&scene.fonts),
            ..text_scene(BOXES, text)?
        })
    }

    #[test]
    fn lines_are_set_anew_when_the_letters_or_their_style_change() -> Result<()> {
        let text = r##"<shape><text x="10" y="30" font-family="Boxes" font-size="20"
            inline-size="100" direction="ltr" text-anchor="start">Abc<span
            font-size="16">de<fill><paint><solid color="#FF0000FF"/></paint></fill></span>
            fé</text></shape>"##;
        let first = text_scene(BOXES, text)?;
        let kept = Kept::default();
        assert_eq!(describe_again(&first, &kept).unwrap().len(), 1);
        let mut sets = 1;
        assert_eq!(kept.lines.0.len(), sets);
        for (old, new, again) in [
            (r#"x="10""#, r#"x="30""#, false),
            (r#"y="30""#, r#"y="50" line-height="40""#, false),
            ("#FF0000FF", "#0000FFFF", false),
            (r#""start""#, r#""end""#, false),
            ("<span", "<!-- a remark --><span", false),
            ("Abc", "Abd", true),
            ("Abc", "Ab", true),
            // The same letters, but one more of them is smaller.
            (
                r#"c<span
            font-size="16">"#,
                r#"<span font-size="16">c"#,
                true,
            ),
            (r#""16""#, r#""17""#, true),
            (r#""20""#, r#""21""#, true),
            (r#""ltr""#, r#""rtl""#, true),
            (r#"inline-size="100""#, r#"inline-size="60""#, true),
            (r#"inline-size="100""#, "", true),
            (r#""16""#, r#""16" font-weight="700""#, true),
            (r#""Boxes""#, r#""Others""#, true),
        ] {
            assert_eq!(text.matches(old).count(), 1, "{old}");
            let changed = like(&first, &text.replace(old, new))?;
            let said = describe_again(&changed, &kept).unwrap();
            // The font never has the last letter.
            assert!(said.iter().any(|said| said.contains("missing glyph")));
            sets += usize::from(again);
            assert_eq!(kept.lines.0.len(), sets, "{new}");
            // The first ones are still there.
            describe_again(&first, &kept).unwrap();
            assert_eq!(kept.lines.0.len(), sets, "{new}");
        }
        Ok(())
    }

    #[test]
    fn lines_go_with_the_fonts_that_they_were_set_in() -> Result<()> {
        let text = r#"text font-family="Boxes" font-size="20""#;
        let text = format!("<shape><{text}>Abc</text>{MOVES}</shape>");
        let kept = Kept::default();
        let first = text_scene(BOXES, &text)?;
        describe_again(&first, &kept).unwrap();
        // After an edit the same name can stand for another font.
        let second = text_scene(BOXES, &text)?;
        describe_again(&second, &kept).unwrap();
        assert_eq!(kept.lines.0.len(), 2);
        drop(first);
        kept.begin_frame([]);
        assert_eq!(kept.lines.0.len(), 1);
        drop(second);
        kept.begin_frame([]);
        assert_eq!((kept.lines.0.len(), kept.lines.0.bytes()), (0, 0));
        Ok(())
    }

    #[test]
    fn a_snapshot_says_every_time_that_it_lacks_a_font_for_a_letter() -> Result<()> {
        let others = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../fixtures/fonts/Aileron-Black.otf"
        );
        let fonts = [("Boxes", BOXES), ("Others", &std::fs::read(others)?)];
        let text = r#"<text font-family="Boxes" font-size="20">Aé</text>"#;
        let scene = text_scene_in(&fonts, &format!("<shape>{text}{MOVES}</shape>"))?;
        let snapshot = Scene {
            fonts: Arc::new(scene.fonts.as_snapshot("Boxes", 400)),
            ..scene.clone()
        };
        let kept = Kept::default();
        // The fonts that it was taken of have one.
        assert_eq!(describe_again(&scene, &kept), Ok(Vec::new()));
        for _ in 0..2 {
            let error = describe_again(&snapshot, &kept).unwrap_err();
            assert!(error.contains("snapshot has no pinned fallback"), "{error}");
        }
        assert_eq!(kept.lines.0.len(), 1);
        Ok(())
    }
}
