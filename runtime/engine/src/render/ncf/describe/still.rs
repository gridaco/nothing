//! Shapes that look the same at every moment. If only the group around one moves,
//! as with words that follow a line, it is described once.
use super::{super::attach, first, walk};
use crate::{
    render::ncf::{
        Element,
        file::SceneFile,
        fonts::FontEnvironment,
        moment::Moment,
        recent::{Limits, Recent, hash},
    },
    render_policy,
};
use nothing_format::ncf::UnqualifiedAttributes;
use nothing_picture::Items;
use roxmltree::{Document, Node, NodeId};
use std::{
    ops::Range,
    sync::{Arc, Weak},
};

const LIMITS: Limits = Limits {
    all: 64 << 20,
    unused: 1 << 20,
};

/// All that decides how such a shape looks.
struct Key {
    file: Weak<SceneFile>,
    fonts: Weak<FontEnvironment>,
    shape: NodeId,
    /// See [`super::super::filter::effects`].
    boxed: bool,
}

/// Still shapes as they were described, or nothing for those that have to be
/// described each time.
pub(in crate::render::ncf) struct StillShapes(Recent<Key, Option<Arc<Items>>>);

impl Default for StillShapes {
    fn default() -> Self {
        Self(Recent::new(LIMITS))
    }
}

impl StillShapes {
    pub(in crate::render::ncf) fn begin_picture(&self) {
        (self.0).begin_picture(|key| key.file.strong_count() > 0 && key.fonts.strong_count() > 0);
    }
}

/// All that a shape shows, if that is the same at every moment.
pub(super) fn find(ctx: &Moment<'_>, shape: Element<'_, '_>, boxed: bool) -> Option<Arc<Items>> {
    let kept = &ctx.kept?.still_shapes.0;
    let is_edited = || {
        let range = shape.range();
        (ctx.pose).is_some_and(|pose| pose.touches(ctx.file.doc.path(), range))
    };
    if ctx.rig.is_some() || is_edited() {
        return None;
    }
    let addresses = (Arc::as_ptr(ctx.file).addr(), Arc::as_ptr(ctx.fonts).addr());
    let hash = hash((addresses, shape.id().get_usize(), boxed));
    let is = |key: &Key| {
        key.file.as_ptr() == Arc::as_ptr(ctx.file)
            && key.fonts.as_ptr() == Arc::as_ptr(ctx.fonts)
            && (key.shape, key.boxed) == (shape.id(), boxed)
    };
    if let Some(found) = kept.find(hash, is) {
        return found;
    }
    let items = describe(ctx, shape, boxed).map(Arc::new);
    let key = Key {
        file: Arc::downgrade(ctx.file),
        fonts: Arc::downgrade(ctx.fonts),
        shape: shape.id(),
        boxed,
    };
    let bytes = items.as_deref().map_or(0, first::bytes);
    kept.keep(hash, key, &items, bytes);
    items
}

/// Describe a shape without telling when it is seen, where, or how large. If it
/// has a mistake or a warning, it is described each time, so that it says so
/// each time.
fn describe(ctx: &Moment<'_>, shape: Element<'_, '_>, boxed: bool) -> Option<Items> {
    // The shape itself may stand on something that changes. All that is in it
    // stands on the shape.
    if has_locator(shape) || ctx.file.restless.is_in(shape.range()) {
        return None;
    }
    let host = attach::Host::plane();
    let ctx = Moment::asked(ctx.file, ctx.fonts, None, ctx.viewport, &host);
    let (items, said) = render_policy::capture(|| walk::alone(&ctx, shape, boxed));
    let is_complete = said.is_empty() && !ctx.fonts.lacks_fallback();
    items.ok().filter(|_| is_complete)
}

/// Where a file has something that doesn't look the same at every moment and
/// wherever it stands.
pub(in crate::render::ncf) struct Restless(Vec<usize>);

impl Restless {
    pub(in crate::render::ncf) fn read(document: &Document<'_>) -> Self {
        let mut restless = Vec::new();
        let mut boolean = 0;
        for node in document.descendants().filter(Node::is_element) {
            let range = node.range();
            if node.has_tag_name("boolean") {
                boolean = boolean.max(range.end);
            }
            // The shapes that one is made of stand on the same thing as that one.
            let is_part = range.start < boolean;
            if !is_still(node.tag_name().name()) || is_part && has_locator(node) {
                restless.push(range.start);
            }
        }
        Self(restless)
    }

    /// Whether a part of the file has one.
    fn is_in(&self, part: Range<usize>) -> bool {
        let first = self.0.partition_point(|&at| at < part.start);
        self.0.get(first).is_some_and(|&at| at < part.end)
    }
}

/// Whether nothing about an element depends on the time or on the pixels that it
/// gets. Brushes and images are made for these pixels.
fn is_still(name: &str) -> bool {
    matches!(
        name,
        "shape"
            | "group"
            | "rect"
            | "circle"
            | "ellipse"
            | "line"
            | "polyline"
            | "polygon"
            | "path"
            | "boolean"
            | "text"
            | "span"
            | "fill"
            | "stroke"
            | "trim"
            | "paint"
            | "solid"
            | "gradient"
            | "stop"
            | "mask"
            | "filter"
            | "backdrop-filter"
            | "blur"
            | "drop-shadow"
            | "inner-shadow"
            | "box-shadow"
    )
}

/// Whether it depends on what an element stands on.
fn has_locator(node: Element<'_, '_>) -> bool {
    let has = |name| node.unqualified_attribute(name).is_some();
    ["u", "v", "along", "vertex"].into_iter().any(has)
}

#[cfg(test)]
mod tests {
    use super::super::super::testing::*;
    use super::*;
    use crate::{
        graphics::SampleTime,
        project::FrameRate,
        render::ncf::{ArtworkPatch, Scene},
    };
    use anyhow::Result;
    use nothing_picture::Picture;

    const RED: &str = r##"<fill><paint><solid color="#FF0000FF"/></paint></fill>"##;

    fn scene(content: &str) -> Result<Scene> {
        let open = r#"<scene width="200" height="120" frame-rate="24">"#;
        let scene = format!("{open}{content}</scene>");
        let mark = r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10">
          <path d="M0 0H20L10 10Z"/></svg>"#;
        files(&[("scene.nothing", &scene), ("mark.svg", mark)])
    }

    /// Describe the next picture, and get its warnings too.
    fn describe(
        scene: &Scene,
        frame: u32,
        kept: &Kept,
        pose: Option<&ArtworkPatch>,
    ) -> Result<(Picture, usize)> {
        kept.begin_frame([]);
        let moment = (SampleTime::at(frame, None, 0), FrameRate(24, 1));
        let shown = shown([200, 120], true, moment);
        let (picture, said) = render_policy::capture(|| scene.describe(shown, kept, pose));
        Ok((picture?, said.len()))
    }

    /// How many outlines are the same ones in two pictures, and how many there
    /// are. Each picture is the same as without anything kept.
    fn count(content: &str) -> Result<[usize; 2]> {
        let scene = scene(content)?;
        let kept = Kept::default();
        let [first, second] = [0, 12].map(|frame| -> Result<_> {
            let (picture, said) = describe(&scene, frame, &kept, None)?;
            let fresh = describe(&scene, frame, &Kept::default(), None)?;
            assert!((&picture, said) == (&fresh.0, fresh.1), "{content}");
            Ok(picture)
        });
        let [first, second] = [first?, second?];
        assert!(first != second, "{content}");
        let [first, second] = [&first, &second].map(addresses);
        assert_eq!(first.len(), second.len());
        let same = first.iter().zip(&second).filter(|(a, b)| a == b).count();
        Ok([same, first.len()])
    }

    #[test]
    fn only_what_looks_the_same_wherever_it_stands_is_described_once() -> Result<()> {
        let path = r#"<path d="M0 0L9 0L4 7Z"/>"#;
        let line = r#"<path d="M0 40L90 40"/>"#;
        let stroke =
            r##"<stroke stroke-width="2"><paint><solid color="#0000FFFF"/></paint></stroke>"##;
        let bow = r#"<path d="M0 40C30 0 60 0 90 40"><animate attributeName="d">
          <key frame="0" value="M0 40C30 0 60 0 90 40" ease="linear"/>
          <key frame="24" value="M0 40C30 80 60 80 90 40"/></animate></path>"#;
        let shadows = r##"<box-shadow dx="2" dy="0" sigma="1" color="#00000080"/>"##;
        let image = r#"<fill><paint><image href="mark.svg"/></paint></fill>"#;
        let box_ = r#"<rect width="20" height="10"/>"#;
        for (content, expected) in [
            // The group moves, and what stands in it stays as it is.
            (
                format!("<shape opacity='0.5' rotate='9'>{path}{RED}{stroke}</shape>"),
                [2, 2],
            ),
            (
                format!("<group skew-x='9'><shape>{path}{RED}</shape></group>"),
                [1, 1],
            ),
            (
                format!("<shape>{box_}{RED}{shadows}<filter><blur sigma='2'/></filter></shape>"),
                [1, 1],
            ),
            // It is made for the pixels that it gets.
            (
                format!("<group scale-x='3' scale-y='3'><shape>{box_}{image}</shape></group>"),
                [0, 1],
            ),
            // It changes by itself.
            (format!("<shape>{path}{RED}{MOVES}</shape>"), [0, 1]),
            (format!("<shape>{bow}{stroke}</shape>"), [0, 1]),
            // What stands on it is described with it, unless that changes.
            (
                format!("<shape>{line}{stroke}<shape along='0.3'>{path}{RED}</shape></shape>"),
                [2, 2],
            ),
            (
                format!(
                    "<shape>{line}{stroke}<shape along='0.3'>{path}{RED}{MOVES}</shape></shape>"
                ),
                [0, 2],
            ),
            // It stands on something that changes.
            (
                format!("<shape>{bow}{stroke}<shape along='0.3'>{path}{RED}</shape></shape>"),
                [0, 2],
            ),
            (
                format!(
                    "<shape>{bow}{stroke}<group along='0.3'><shape>{path}{RED}</shape></group></shape>"
                ),
                [1, 2],
            ),
            // So does a shape that this one is made of.
            (
                format!(
                    "<shape>{bow}{stroke}<shape><boolean type='union'><shape>{path}</shape>\
                     <shape along='0.3'>{path}</shape></boolean>{RED}</shape></shape>"
                ),
                [0, 2],
            ),
        ] {
            let content = format!("<group>{MOVES}{content}</group>");
            assert_eq!(count(&content)?, expected, "{content}");
        }
        Ok(())
    }

    #[test]
    fn a_warning_about_a_still_shape_comes_with_every_picture() -> Result<()> {
        let kept = Kept::default();
        for (font, warnings) in [("Boxes", 0), ("Others", 1)] {
            let text = format!(r#"<text font-family="{font}" font-size="9">A</text>"#);
            let content = format!("<group>{MOVES}<shape>{text}{RED}</shape></group>");
            let scene = text_scene(BOXES, &content)?;
            for frame in 0..3 {
                let (picture, said) = describe(&scene, frame, &kept, None)?;
                assert_eq!(said, warnings, "{font}");
                let fresh = describe(&scene, frame, &Kept::default(), None)?;
                assert!((picture, said) == fresh);
            }
        }
        Ok(())
    }

    /// A rig still moves what it hides, and may refuse to. So there, a mistake
    /// counts even if nobody sees the shape.
    #[test]
    fn a_mistake_in_a_hidden_shape_counts_in_a_file_with_a_rig() -> Result<()> {
        // A line has no inside that another shape could add to.
        let line = "<shape><path d='M0 0L9 9'/></shape>";
        let mistake = format!("<boolean type='union'>{line}{line}</boolean>");
        let hidden = format!("<shape opacity='0'>{mistake}{RED}</shape>");
        for (rig, counts) in [("", false), ("<morph id='grown' weight='0'/>", true)] {
            let scene = scene(&format!("<group>{MOVES}{rig}{hidden}</group>"))?;
            let kept = Kept::default();
            for frame in 0..2 {
                assert_eq!(
                    describe(&scene, frame, &kept, None).is_err(),
                    counts,
                    "{rig}"
                );
            }
        }
        Ok(())
    }

    #[cfg(feature = "host-audio")]
    #[test]
    fn an_edit_shows_in_a_still_shape_and_the_others_stay_as_they_are() -> Result<()> {
        use crate::render::ncf::POSE_ATTRIBUTES;
        let text = r#"<text y="30" font-family="Boxes" font-size="20">A</text>"#;
        let shapes = format!(
            r#"<shape><rect width="20" height="10"/>{RED}</shape><shape>{text}{RED}</shape>"#
        );
        let scene = text_scene(BOXES, &format!("<group>{MOVES}{shapes}</group>"))?;
        let path = scene.document().path();
        let xml = scene.file.xml();
        let at = |name| {
            let mut nodes = xml.descendants();
            nodes
                .find(|it| it.has_tag_name(name))
                .unwrap()
                .range()
                .start
        };
        let mut values = [None; POSE_ATTRIBUTES.len()];
        values[0] = Some(5.);
        let mut edits = [const { None }; 3].map(Option::<ArtworkPatch>::unwrap_or_default);
        edits[0].add(path, at("shape"), 0, values);
        edits[1].add_boxed_geometry(path, at("rect"), 0, [Some(30.), None]);
        edits[2].add_copy(path, at("text"), 0, "AB".into());

        let kept = Kept::default();
        let before = describe(&scene, 3, &kept, None)?.0;
        let [rect, letter] = addresses(&before)[..] else {
            panic!("two shapes");
        };
        for (edit, [rect_stays, letter_stays]) in
            edits
                .iter()
                .zip([[false, true], [false, true], [true, false]])
        {
            let edited = describe(&scene, 3, &kept, Some(edit))?.0;
            assert!(edited != before);
            assert!(edited == describe(&scene, 3, &Kept::default(), Some(edit))?.0);
            let now = addresses(&edited);
            assert_eq!(
                [now[0] == rect, now[1] == letter],
                [rect_stays, letter_stays]
            );
            // It was only tried.
            let again = describe(&scene, 3, &kept, None)?.0;
            assert_eq!(addresses(&again), [rect, letter]);
            assert!(again == before);
        }
        Ok(())
    }

    #[test]
    fn still_shapes_go_with_their_scene_and_leave_little_behind() -> Result<()> {
        let text = r#"<text font-family="Boxes" font-size="20">A</text>"#;
        let page = |count| {
            let shapes = format!("<shape>{text}{RED}</shape>").repeat(count);
            text_scene(BOXES, &format!("<group>{MOVES}{shapes}</group>"))
        };
        let kept = Kept::default();
        let shapes = &kept.still_shapes.0;
        let first = page(4000)?;
        for frame in 0..2 {
            describe(&first, frame, &kept, None)?;
            assert_eq!(shapes.len(), 4000);
        }
        let all = shapes.bytes();
        assert!(all > LIMITS.unused);

        // After a jump to another scene only a little of this one is left.
        let second = page(100)?;
        for frame in 0..3 {
            describe(&second, frame, &kept, None)?;
        }
        assert!((LIMITS.unused..=LIMITS.unused + all / 40).contains(&shapes.bytes()));

        // Nothing is left of it once it is gone.
        drop(first);
        describe(&second, 0, &kept, None)?;
        assert_eq!(shapes.len(), 100);

        // The same file can stand in other fonts, where all looks different.
        let others = Scene {
            fonts: page(0)?.fonts,
            ..second.clone()
        };
        describe(&others, 0, &kept, None)?;
        assert_eq!(shapes.len(), 200);
        drop(others);
        kept.begin_frame([]);
        assert_eq!(shapes.len(), 100);
        drop(second);
        kept.begin_frame([]);
        assert_eq!((shapes.len(), shapes.bytes()), (0, 0));
        Ok(())
    }
}
