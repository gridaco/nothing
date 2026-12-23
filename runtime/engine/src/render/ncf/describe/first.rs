//! The first things of a scene often stay as they are, while it plays or while
//! something above them is edited. Describing keeps them.
use super::super::{ArtworkPatch, Kept, Scene, file::SceneFile, fonts::FontEnvironment};
use crate::{
    RenderDiagnostic, graphics::SampleTime, project::FrameRate, render_policy,
    render_snapshot::RenderViewport,
};
use anyhow::Result;
use nothing_picture::{Content, Drawing, Item, Items, Kind, Outline, Shape};
use std::{
    cell::RefCell,
    collections::VecDeque,
    sync::{Arc, Weak},
};

/// This many parts are kept, at most.
const PARTS: usize = 64;
/// And this much memory for all of them, unless the latest alone takes more.
const BYTES: usize = 64 << 20;

/// How much of a scene stays as it is.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::render) struct FirstPart {
    /// How many of its elements, in file order. Some may show nothing.
    pub(super) elements: usize,
    /// The only moment at which they look like this. Nothing if they never
    /// change.
    held: Option<(SampleTime, FrameRate)>,
}

impl FirstPart {
    /// When it is described. That can't depend on which frame asks first.
    pub(super) fn moment(&self) -> (SampleTime, FrameRate) {
        self.held
            .unwrap_or((SampleTime::at(0, None, 0), FrameRate(1, 1)))
    }
}

impl Scene {
    /// What the next frames show again, if there is any. While an edit holds a
    /// moment, that is everything below what it changes.
    fn first_part(
        &self,
        moment: (SampleTime, FrameRate),
        pose: Option<&ArtworkPatch>,
    ) -> Option<FirstPart> {
        let still = self.static_prefix();
        let elements = match pose {
            Some(pose) => self.held_prefix(pose),
            // Nothing in it ever changes, so one frame is enough for all.
            None if self.is_still() => 0,
            None => still,
        };
        (elements > 0).then(|| FirstPart {
            elements,
            held: (elements > still).then_some(moment),
        })
    }
}

impl Kept {
    /// The first part of a picture that was just described, and how many
    /// things it is. Skia's painter starts from an image of them. This goes
    /// when that painter goes.
    pub(in crate::render) fn first_part(
        &self,
        scene: &Scene,
        viewport: RenderViewport,
        scale_to_output: bool,
        moment: (SampleTime, FrameRate),
        pose: Option<&ArtworkPatch>,
    ) -> Option<(FirstPart, usize)> {
        let key = Key::new(scene, viewport, scale_to_output, moment, pose)?;
        let parts = self.first_parts.0.borrow();
        let entry = parts.iter().rev().find(|entry| entry.key.is(&key))?;
        Some((key.part, entry.items.iter().count()))
    }
}

/// What the description of a first part depends on.
pub(super) struct Key {
    pub(super) part: FirstPart,
    file: Weak<SceneFile>,
    fonts: Weak<FontEnvironment>,
    inputs: Arc<[String]>,
    viewport: RenderViewport,
    scale_to_output: bool,
}

impl Key {
    /// Nothing if every frame has to describe everything.
    pub(super) fn new(
        scene: &Scene,
        viewport: RenderViewport,
        scale_to_output: bool,
        moment: (SampleTime, FrameRate),
        pose: Option<&ArtworkPatch>,
    ) -> Option<Self> {
        Some(Self {
            part: scene.first_part(moment, pose)?,
            file: Arc::downgrade(&scene.file),
            fonts: Arc::downgrade(&scene.fonts),
            inputs: Arc::clone(&scene.inputs),
            viewport,
            scale_to_output,
        })
    }

    fn is(&self, other: &Self) -> bool {
        self.part == other.part
            && self.file.ptr_eq(&other.file)
            && self.fonts.ptr_eq(&other.fonts)
            && self.inputs == other.inputs
            && self.viewport == other.viewport
            && self.scale_to_output == other.scale_to_output
    }
}

struct Entry {
    key: Key,
    items: Items,
    bytes: usize,
    diagnostics: Vec<RenderDiagnostic>,
}

/// Described first parts. The one that was used last is at the end.
#[derive(Default)]
pub(in crate::render::ncf) struct FirstParts(RefCell<VecDeque<Entry>>);

impl FirstParts {
    /// A first part, with the warnings that belong to it. It is described only
    /// if it isn't kept yet.
    pub(super) fn get(&self, key: Key, describe: impl FnOnce() -> Result<Items>) -> Result<Items> {
        if let Some(items) = self.find(&key) {
            return Ok(items);
        }
        let (items, diagnostics) = render_policy::capture(describe);
        let items = items?;
        self.keep(Entry {
            key,
            items: items.clone(),
            bytes: bytes(&items),
            diagnostics,
        });
        Ok(items)
    }

    fn find(&self, key: &Key) -> Option<Items> {
        let mut parts = self.0.borrow_mut();
        let index = parts.iter().position(|entry| entry.key.is(key))?;
        let entry = parts.remove(index)?;
        for diagnostic in &entry.diagnostics {
            render_policy::record(diagnostic.clone());
        }
        let items = entry.items.clone();
        parts.push_back(entry);
        Some(items)
    }

    fn keep(&self, entry: Entry) {
        let mut parts = self.0.borrow_mut();
        parts.push_back(entry);
        let mut bytes: usize = parts.iter().map(|entry| entry.bytes).sum();
        while parts.len() > PARTS || (parts.len() > 1 && bytes > BYTES) {
            bytes -= parts.pop_front().expect("more than one part").bytes;
        }
    }

    /// Let go of the scenes that are gone.
    pub(in crate::render::ncf) fn sweep(&self) {
        self.0.borrow_mut().retain(|Entry { key, .. }| {
            key.file.strong_count() > 0 && key.fonts.strong_count() > 0
        });
    }
}

/// About how much memory a list holds on to. Frames of movies are by far the
/// largest things in one.
fn bytes(items: &Items) -> usize {
    let outline = |outline: &Outline| match outline {
        Outline::Trace(trace) => size_of_val(trace.points()),
        Outline::Ellipse(_) | Outline::Box { .. } => 0,
    };
    let held = |item: &Item| match &item.kind {
        Kind::Footage(frame) => frame.bytes().len(),
        Kind::Drawing(Drawing { shape, .. }) => match shape {
            Shape::Outline(edge) => outline(edge),
            Shape::Mark(mark) => outline(&mark.footprint),
        },
        Kind::Scene(scene) => match &scene.content {
            Content::Flat { items, .. } => bytes(items),
            Content::Space(space) => space.planes.iter().map(|plane| bytes(&plane.items)).sum(),
        },
        Kind::BoxShadow(_) | Kind::Bent(_) | Kind::Group(_) => 0,
    };
    let things = items.iter().deep();
    things.map(|item| size_of::<Item>() + held(item)).sum()
}

#[cfg(test)]
mod tests {
    use super::super::super::testing::*;
    use super::*;
    use nothing_format::{fonts::FontBindings, ncf::NcfDocument};
    use nothing_picture::{Picture, Shared};

    /// A still shape, one that nobody sees, one that moves, and one that
    /// stands on them.
    const SCENE: &str = r##"<scene width="40" height="20" frame-rate="24" background="#101010FF">
      <shape opacity="0"><rect width="9" height="9"/><fill><paint><solid color="#FFFFFFFF"/></paint></fill></shape>
      <shape><path d="M0 0L9 0L4 7Z"/><fill><paint><solid color="#FF0000FF"/></paint></fill></shape>
      <shape><path d="M9 9L9 0L4 7Z"/><fill><paint><solid color="#00FF00FF"/></paint></fill>
        <animate attributeName="translate-x"><key frame="0" value="0" ease="linear"/><key frame="24" value="24"/></animate>
      </shape>
      <shape><path d="M2 2L9 2L4 7Z"/><fill><paint><solid color="#0000FFFF"/></paint></fill></shape>
    </scene>"##;

    fn at(frame: u32) -> (SampleTime, FrameRate) {
        (SampleTime::at(frame, None, 0), FrameRate(24, 1))
    }

    fn describe(
        scene: &Scene,
        frame: u32,
        kept: &Kept,
        pose: Option<&ArtworkPatch>,
    ) -> Result<Picture> {
        scene.describe([40, 20].into(), true, at(frame), kept, pose)
    }

    /// Where in memory the outline of each shape is.
    fn addresses(picture: &Picture) -> Vec<*const Outline> {
        let Content::Flat { items, .. } = &picture.scene.content else {
            unreachable!("the scene is flat");
        };
        let edge = |item: &Item| match &item.kind {
            Kind::Drawing(Drawing {
                shape: Shape::Outline(edge),
                ..
            }) => Some(Arc::as_ptr(Shared::arc(edge))),
            _ => None,
        };
        items.iter().deep().filter_map(edge).collect()
    }

    #[test]
    fn what_never_changes_is_described_once_and_every_frame_is_whole() -> Result<()> {
        let scene = source(SCENE)?;
        let kept = Kept::default();
        let early = describe(&scene, 0, &kept, None)?;
        let late = describe(&scene, 12, &kept, None)?;
        let [a, b] = [&early, &late].map(addresses);
        assert_eq!((a.len(), a[0]), (3, b[0]));
        assert!(a[1] != b[1] && a[2] != b[2]);
        assert_eq!(late, describe(&scene, 12, &Kept::default(), None)?);
        assert_ne!(early, late);
        // Two elements never change, but only one of them shows.
        let part = kept.first_part(&scene, [40, 20].into(), true, at(12), None);
        assert_eq!(
            part.map(|(part, things)| (part.elements, things)),
            Some((2, 1))
        );
        Ok(())
    }

    #[cfg(feature = "host-audio")]
    #[test]
    fn an_edit_keeps_what_is_below_it_at_the_moment_it_holds() -> Result<()> {
        use super::super::super::POSE_ATTRIBUTES;
        let scene = source(SCENE)?;
        let kept = Kept::default();
        let edited = SCENE.rfind("<shape>").unwrap();
        let moved = |to| {
            let mut values = [None; POSE_ATTRIBUTES.len()];
            values[0] = Some(to);
            let mut patch = ArtworkPatch::default();
            patch.add(scene.document().path(), edited, 3, values);
            patch
        };
        let first = describe(&scene, 12, &kept, Some(&moved(1.)))?;
        let second = describe(&scene, 12, &kept, Some(&moved(2.)))?;
        let later = describe(&scene, 13, &kept, Some(&moved(2.)))?;
        let [a, b, c] = [&first, &second, &later].map(addresses);
        assert_eq!(a[..2], b[..2]);
        assert!(a[2] != b[2] && b[0] != c[0] && b[1] != c[1]);
        assert_ne!(first, second);
        let fresh = Kept::default();
        assert_eq!(second, describe(&scene, 12, &fresh, Some(&moved(2.)))?);
        assert_eq!(later, describe(&scene, 13, &fresh, Some(&moved(2.)))?);
        Ok(())
    }

    #[test]
    fn a_warning_from_a_kept_part_comes_with_every_frame() -> Result<()> {
        let folder = tempfile::tempdir()?;
        std::fs::write(
            folder.path().join("arithmetic.ttf"),
            include_bytes!("../../../../../../ncf/conformance/attached-drawables/arithmetic.ttf"),
        )?;
        std::fs::write(
            folder.path().join("ncf-fonts.json"),
            r#"[{"family":"NCF Arithmetic","weight":400,"path":"arithmetic.ttf"}]"#,
        )?;
        let text = r##"<shape><text x="1" y="9" font-size="8" line-height="1" font-family="Another">A</text>
          <fill><paint><solid color="#FF0000FF"/></paint></fill></shape><shape><path d="M9 9L9 0L4 7Z"/>"##;
        let document = NcfDocument::parse(
            folder.path().join("text.nothing"),
            SCENE.replacen(r#"<shape><path d="M9 9L9 0L4 7Z"/>"#, text, 1),
        )?;
        let scene = Scene::prepare(
            Arc::new(document),
            Arc::new(FontBindings::load(folder.path(), &mut |_| {})?),
            &mut |_| unreachable!(),
            &mut |_| {},
        )?;
        let kept = Kept::default();
        let said = |frame| -> Result<_> {
            let (picture, said) = render_policy::capture(|| describe(&scene, frame, &kept, None));
            Ok((addresses(&picture?), said))
        };
        let [(a, early), (b, late)] = [said(0)?, said(12)?];
        assert_eq!(a[..2], b[..2]);
        assert_eq!(early.len(), 1);
        assert_eq!(early[0].code, "missing_font_family");
        assert_eq!(early, late);
        Ok(())
    }

    #[test]
    fn only_so_many_parts_are_kept_and_none_of_a_scene_that_is_gone() -> Result<()> {
        let scene = source(SCENE)?;
        let kept = Kept::default();
        let at_width = |width: u32| scene.describe([width, 20].into(), true, at(0), &kept, None);
        let first = addresses(&at_width(40)?)[0];
        for width in 41..41 + PARTS as u32 {
            at_width(width)?;
        }
        let parts = &kept.first_parts;
        assert_eq!(parts.0.borrow().len(), PARTS);
        assert_ne!(addresses(&at_width(40)?)[0], first);
        parts.sweep();
        assert_eq!(parts.0.borrow().len(), PARTS);
        drop(scene);
        parts.sweep();
        assert!(parts.0.borrow().is_empty());
        Ok(())
    }
}
