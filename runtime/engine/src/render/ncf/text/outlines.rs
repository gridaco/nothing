//! The outlines of a text's glyphs, joined into one. They are kept for when the
//! same glyphs stand at the same places again.
use super::paragraph::PositionedText;
use crate::render::{
    face,
    ncf::{
        finite_scalar,
        fonts::ResolvedFace,
        geometry::around,
        moment::Moment,
        recent::{Limits, Recent, hash},
    },
};
use anyhow::{Result, ensure};
use nothing_picture::{Bounds, Merge, Outline, Shared};
use std::sync::{Arc, Weak};

const LIMITS: Limits = Limits {
    all: 64 << 20,
    unused: 1 << 20,
};

/// What a text shows.
#[derive(Clone)]
pub(super) struct Joined {
    pub(super) region: Shared<Outline>,
    /// The box around it.
    pub(super) around: Bounds,
    /// What each fill covers, if there are several.
    pub(super) inks: Arc<[Shared<Outline>]>,
}

impl Joined {
    pub(super) fn new(
        ctx: &Moment<'_>,
        layout: &PositionedText<'_, '_>,
        appearance: bool,
        editing: bool,
    ) -> Result<Self> {
        let mut inks = Vec::new();
        if has_inks(layout, appearance) {
            inks.resize_with(layout.paragraph.fills.len(), Vec::new);
        }
        let glyphs = glyphs(ctx, layout, &mut inks, appearance, editing)?;
        let region = Shared::new(joined(glyphs));
        Ok(Self {
            around: around(&region),
            region,
            inks: (inks.into_iter())
                .map(|glyphs| Shared::new(joined(glyphs)))
                .collect(),
        })
    }

    fn bytes(&self) -> usize {
        let inks = self.inks.iter().map(|ink| size_of_val(ink) + ink.bytes());
        self.region.bytes() + inks.sum::<usize>()
    }
}

/// Whether the glyphs of each fill are joined on their own as well.
fn has_inks(layout: &PositionedText<'_, '_>, appearance: bool) -> bool {
    appearance && layout.paragraph.fills.len() > 1
}

/// Everything that decides the outline of a glyph.
#[derive(Clone, Copy, PartialEq, Hash)]
struct Placed {
    /// The address of its face.
    face: usize,
    id: u16,
    position: [u64; 3],
    /// Whether a box stands in for it.
    missing: bool,
    /// Whether it may have no outline.
    blank: bool,
    /// The fill that covers it, if there are several.
    ink: Option<usize>,
}

struct Key {
    glyphs: Vec<Placed>,
    /// While these are here, nothing else gets the address of one of the faces.
    faces: Vec<Weak<ResolvedFace>>,
}

/// Every glyph where it stands, or nothing if a cluster has two fills.
fn placed(layout: &PositionedText<'_, '_>, appearance: bool, editing: bool) -> Option<Vec<Placed>> {
    let paragraph = &layout.paragraph;
    let has_inks = has_inks(layout, appearance);
    let mut placed = Vec::with_capacity(layout.lines.iter().map(|line| line.glyphs.len()).sum());
    for (i, line) in layout.lines.iter().enumerate() {
        let [left, baseline] = layout.line_origin(i, line.width);
        for glyph in &line.glyphs {
            let ink = if has_inks {
                let runs =
                    paragraph.run_at(glyph.cluster.start)..=paragraph.run_at(glyph.cluster.end - 1);
                let mut inks = paragraph.runs[runs].iter().map(|run| run.style.ink);
                let ink = inks.next()?;
                if inks.any(|other| other != ink) {
                    return None;
                }
                paragraph.fills[ink].map(|_| ink)
            } else {
                None
            };
            placed.push(Placed {
                face: Arc::as_ptr(&glyph.face).addr(),
                id: glyph.id.0,
                position: [left + glyph.x, baseline - glyph.y, glyph.scale].map(f64::to_bits),
                missing: glyph.missing,
                blank: editing || is_blank(&paragraph.copy[glyph.cluster.clone()]),
                ink,
            });
        }
    }
    Some(placed)
}

/// Whether nothing of it shows.
fn is_blank(copy: &str) -> bool {
    copy.chars().all(|ch| ch.is_whitespace() || ch.is_control())
}

pub(in crate::render::ncf) struct Outlines(Recent<Key, Joined>);

impl Default for Outlines {
    fn default() -> Self {
        Self(Recent::new(LIMITS))
    }
}

impl Outlines {
    pub(in crate::render::ncf) fn begin_picture(&self) {
        let is_here = |face: &Weak<ResolvedFace>| face.strong_count() > 0;
        self.0.begin_picture(|key| key.faces.iter().all(is_here));
    }

    /// What a text shows. It is joined only if that isn't kept yet.
    pub(super) fn get(
        &self,
        layout: &PositionedText<'_, '_>,
        appearance: bool,
        editing: bool,
        join: impl FnOnce() -> Result<Joined>,
    ) -> Result<Joined> {
        let Some(glyphs) = placed(layout, appearance, editing) else {
            return join();
        };
        let hash = hash(&glyphs);
        if let Some(joined) = self.0.find(hash, |key| key.glyphs == glyphs) {
            #[cfg(test)]
            HITS.set(HITS.get() + 1);
            return Ok(joined);
        }
        let joined = join()?;
        let mut faces: Vec<Weak<ResolvedFace>> = Vec::new();
        for glyph in layout.lines.iter().flat_map(|line| &line.glyphs) {
            let address = Arc::as_ptr(&glyph.face);
            if !faces.iter().any(|face| face.as_ptr() == address) {
                faces.push(Arc::downgrade(&glyph.face));
            }
        }
        let bytes = size_of_val(&*glyphs) + size_of_val(&*faces) + joined.bytes();
        self.0.keep(hash, Key { glyphs, faces }, &joined, bytes);
        Ok(joined)
    }
}

/// Every glyph that shows, where it stands. `ink` gets those of each fill as
/// well, if there are several.
fn glyphs(
    ctx: &Moment<'_>,
    layout: &PositionedText<'_, '_>,
    ink: &mut [Vec<Outline>],
    appearance: bool,
    editing: bool,
) -> Result<Vec<Outline>> {
    let paragraph = &layout.paragraph;
    let mut glyphs = Vec::new();
    for (i, line) in layout.lines.iter().enumerate() {
        let [left, baseline] = layout.line_origin(i, line.width);
        for glyph in &line.glyphs {
            let run = paragraph.run_at(glyph.cluster.start);
            let first = &paragraph.runs[run];
            if appearance {
                for run in &paragraph.runs[run..=paragraph.run_at(glyph.cluster.end - 1)] {
                    ensure!(
                        first.style.ink == run.style.ink,
                        "{}",
                        ctx.error(
                            run.owner,
                            "a shaped glyph cluster crosses a span fill boundary"
                        )
                    );
                }
            }
            let source = &paragraph.copy[glyph.cluster.clone()];
            let face = glyph.face.face();
            let at @ [x, y] = [left + glyph.x, baseline - glyph.y];
            let outline = if let Some(outline) = face::glyph(&face, glyph.id, at, glyph.scale) {
                outline
            } else if glyph.missing {
                let em = glyph.scale * f64::from(face.units_per_em());
                let bounds = Bounds {
                    min: [x + em * 0.1, y - em * 0.7],
                    max: [x + em * 0.5, y],
                };
                for end in bounds.corners().as_flattened() {
                    finite_scalar(*end)?;
                }
                bounds.into()
            } else {
                ensure!(
                    editing || is_blank(source),
                    "{}",
                    ctx.error(
                        first.owner,
                        format!(
                            "glyph has no usable monochrome outline at text bytes {}..{}",
                            paragraph.source_offset(glyph.cluster.start),
                            paragraph.source_offset(glyph.cluster.end),
                        )
                    )
                );
                continue;
            };
            ensure!(
                outline.is_finite(),
                "{}",
                ctx.error(first.owner, "glyph exceeds native coordinates")
            );
            if !ink.is_empty() && paragraph.fills[first.style.ink].is_some() {
                ink[first.style.ink].push(outline.clone());
            }
            glyphs.push(outline);
        }
    }
    Ok(glyphs)
}

/// Glyphs count as one shape, and once where they overlap.
fn joined(mut glyphs: Vec<Outline>) -> Outline {
    if glyphs.len() < 2 {
        return glyphs.pop().unwrap_or_default();
    }
    let glyphs: Vec<_> = glyphs.iter().collect();
    Outline::merged(&glyphs, Merge::Union)
}

#[cfg(test)]
thread_local! {static HITS:std::cell::Cell<usize>=const{std::cell::Cell::new(0)};}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::ncf::{
        Scene,
        testing::{BOXES, Kept, MOVES, describe_again, shown, text_scene},
    };

    /// Letters that stand in rows, one shape for each.
    fn page(letters: &str, count: usize) -> String {
        let places = (0..count).map(|index| [index % 100, index / 100]);
        let text = |([x, y], letter): ([usize; 2], char)| {
            let text = r#"text font-family="Boxes" font-size="3""#;
            format!(r#"<shape><{text} x="{x}" y="{y}">{letter}</text>{MOVES}</shape>"#)
        };
        places.zip(letters.chars().cycle()).map(text).collect()
    }

    #[test]
    fn all_letters_of_a_page_stay_for_the_next_picture() -> Result<()> {
        let kept = Kept::default();
        let first = text_scene(BOXES, &page("abc", 4000))?;
        for hits in [0, 4000, 4000] {
            HITS.set(0);
            describe_again(&first, &kept).unwrap();
            assert_eq!(HITS.get(), hits);
            assert_eq!(kept.outlines.0.len(), 4000);
        }
        let all = kept.outlines.0.bytes();
        assert!(all > LIMITS.unused);

        // After a jump to another page only a little of this one is left.
        let second = text_scene(BOXES, &page("d", 100))?;
        for _ in 0..3 {
            describe_again(&second, &kept).unwrap();
        }
        let left = kept.outlines.0.bytes();
        assert!((LIMITS.unused..=LIMITS.unused + all / 40).contains(&left));

        // Nothing is left of it once the scene is gone.
        drop(first);
        describe_again(&second, &kept).unwrap();
        assert_eq!(kept.outlines.0.len(), 100);
        Ok(())
    }

    #[test]
    fn each_fill_of_a_text_stays_with_the_glyphs_that_it_covers() -> Result<()> {
        let fill = |color| format!(r##"<fill><paint><solid color="#{color}"/></paint></fill>"##);
        let [red, blue] = ["FF0000FF", "0000FFFF"].map(fill);
        let kept = Kept::default();
        let fonts = text_scene(BOXES, "")?.fonts;
        for (copy, hits) in [
            (format!("ab<span>cd{blue}</span>e"), 0),
            (format!("ab<span>cd{red}</span>e"), 1),
            // Another letter has the same glyph, and another span the same fill.
            (format!("xy<span>zz{blue}</span><span>a</span>"), 1),
            (format!("ab<span>c{blue}</span>de"), 0),
            ("abcde".to_owned(), 0),
            ("ab<span>cd</span>e".to_owned(), 1),
            // The second fill covers nothing, and the third what it did before.
            (format!("ab<span>{red}</span><span>cd{blue}</span>e"), 0),
        ] {
            let text = r#"text x="9" y="30" font-family="Boxes" font-size="20""#;
            let shape = format!("<shape><{text}>{copy}</text>{red}{MOVES}</shape>");
            let scene = Scene {
                fonts: Arc::clone(&fonts),
                ..text_scene(BOXES, &shape)?
            };
            HITS.set(0);
            describe_again(&scene, &kept).unwrap();
            assert_eq!(HITS.get(), hits, "{copy}");
        }
        Ok(())
    }

    #[test]
    fn a_letter_needs_an_outline_even_if_a_space_with_that_glyph_did_not() -> Result<()> {
        // This font has the same blank glyph for both.
        let font = include_bytes!("../../../../../../fixtures/fonts/Adobe_Blank/AdobeBlank.ttf");
        let text = |copy| {
            let text = r#"text font-family="Boxes" font-size="20""#;
            text_scene(
                font,
                &format!("<shape><{text}>{copy}</text>{MOVES}</shape>"),
            )
        };
        let kept = Kept::default();
        let space = text("&#x20;")?;
        describe_again(&space, &kept).unwrap();
        assert_eq!(kept.outlines.0.len(), 1);
        let dagger = Scene {
            fonts: Arc::clone(&space.fonts),
            ..text("&#x2020;")?
        };
        let error = describe_again(&dagger, &kept).unwrap_err();
        assert!(error.contains("no usable monochrome outline"), "{error}");
        Ok(())
    }

    #[test]
    fn only_the_ordered_outlines_survive_a_paint_change() -> Result<()> {
        use crate::{FrameRate, graphics::SampleTime, render_policy};
        use nothing_format::{fonts::FontBindings, ncf::NcfDocument};

        let dir = tempfile::tempdir()?;
        let root = dir.path();
        std::fs::write(
            root.join("arithmetic.ttf"),
            include_bytes!("../../../../../../ncf/conformance/attached-drawables/arithmetic.ttf"),
        )?;
        std::fs::write(
            root.join("ncf-fonts.json"),
            r#"[{"family":"NCF Arithmetic","weight":400,"path":"arithmetic.ttf"}]"#,
        )?;
        let source = r##"<scene width="200" height="80" frame-rate="24">
            <shape>
              <text x="10" y="36" font-family="NCF Arithmetic" font-size="20">ABC<animate attributeName="font-size" fill="freeze">
                <key frame="0" value="20" ease="hold"/><key frame="2" value="25"/>
              </animate><animate attributeName="value" fill="freeze">
                <key frame="0" value="ABC" ease="hold"/><key frame="3" value="CBA" ease="hold"/><key frame="4" value="C A"/>
              </animate><animate attributeName="x" fill="freeze">
                <key frame="0" value="10" ease="hold"/><key frame="5" value="13.5"/>
              </animate></text>
              <fill><paint><solid color="#FF0000FF">
               <animate attributeName="color" fill="freeze">
                <key frame="0" value="#FF0000FF" ease="hold"/><key frame="1" value="#0000FFFF"/>
               </animate>
              </solid></paint></fill>
            </shape>
        </scene>"##;
        let prepare = || {
            Scene::prepare(
                Arc::new(NcfDocument::parse(
                    root.join("caption.nothing"),
                    source.to_owned(),
                )?),
                Arc::new(FontBindings::load(root, &mut |_| {})?),
                &mut |_| unreachable!(),
                &mut |_| {},
            )
        };
        let scene = prepare()?;
        let kept = Kept::default();
        let render = |kept: &Kept, scene: &Scene, frame, hit| -> Result<_> {
            let describe = |kept: &Kept| -> Result<_> {
                let time = (SampleTime::at(frame, None, 0), FrameRate(24, 1));
                let (picture, said) = render_policy::capture(|| {
                    scene.describe(shown([200, 80], true, time), kept, None)
                });
                Ok((picture?, said))
            };
            HITS.set(0);
            let fresh = describe(&Kept::default())?;
            let again = describe(kept)?;
            assert_eq!(HITS.get(), usize::from(hit), "frame {frame}");
            assert!(again == fresh);
            Ok(again.0)
        };
        let red = render(&kept, &scene, 0, false)?;
        let blue = render(&kept, &scene, 1, true)?;
        assert!(red != blue);
        let bigger = render(&kept, &scene, 2, false)?;
        assert!(bigger != blue);
        // This face maps A, B and C to the same box glyph. Reversing
        // the copy keeps the outline, replacing a box with a space does not.
        assert!(bigger == render(&kept, &scene, 3, true)?);
        let changed = render(&kept, &scene, 4, false)?;
        assert!(bigger != changed);
        let moved = render(&kept, &scene, 5, false)?;
        assert!(changed != moved);
        assert!(changed == render(&kept, &scene, 4, true)?);
        // A newly bound face has a different identity, even with identical bytes.
        assert!(red == render(&kept, &prepare()?, 0, false)?);
        assert!(red == render(&kept, &scene, 0, true)?);
        assert!(red == render(&Kept::default(), &scene, 0, false)?);
        Ok(())
    }
}
