//! The first things of a scene often stay as they are, while it plays or while
//! something above them is edited. Describing keeps them.
use super::{
    super::{ArtworkPatch, Scene, file::SceneFile, fonts::FontEnvironment},
    Shown,
};
use crate::{
    RenderDiagnostic, graphics::SampleTime, project::FrameRate, render_policy,
    render_snapshot::RenderViewport,
};
use anyhow::Result;
use nothing_picture::{Content, Drawing, Item, Items, Kind, Mask, Outline, Shape};
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    sync::{Arc, Weak},
};

/// This many parts are kept, at most.
const PARTS: usize = 64;
/// And this much memory for all of them, unless the latest alone takes more.
const BYTES: usize = 64 << 20;

/// How much of a scene stays as it is.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct FirstPart {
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

/// What the description of a first part depends on.
pub(super) struct Key {
    pub(super) part: FirstPart,
    file: Weak<SceneFile>,
    fonts: Weak<FontEnvironment>,
    inputs: Arc<[String]>,
    viewport: RenderViewport,
    standalone: bool,
    shaders: bool,
}

impl Key {
    /// Nothing if every frame has to describe everything.
    pub(super) fn new(scene: &Scene, shown: &Shown, pose: Option<&ArtworkPatch>) -> Option<Self> {
        Some(Self {
            part: scene.first_part((shown.time, shown.fps), pose)?,
            file: Arc::downgrade(&scene.file),
            fonts: Arc::downgrade(&scene.fonts),
            inputs: Arc::clone(&scene.inputs),
            viewport: shown.viewport,
            standalone: shown.standalone,
            shaders: shown.shaders,
        })
    }

    fn is(&self, other: &Self) -> bool {
        self.part == other.part
            && self.file.ptr_eq(&other.file)
            && self.fonts.ptr_eq(&other.fonts)
            && self.inputs == other.inputs
            && self.viewport == other.viewport
            && self.standalone == other.standalone
            && self.shaders == other.shaders
    }
}

struct Entry {
    key: Key,
    items: Items,
    bytes: usize,
    diagnostics: Vec<RenderDiagnostic>,
}

/// Described first parts.
#[derive(Default)]
pub(in crate::render::ncf) struct FirstParts {
    /// The one that was used last is at the end.
    parts: RefCell<VecDeque<Entry>>,
    /// How many were found here since somebody asked.
    pub(in crate::render::ncf) hits: Cell<u32>,
}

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
        let mut parts = self.parts.borrow_mut();
        let index = parts.iter().position(|entry| entry.key.is(key))?;
        let entry = parts.remove(index)?;
        for diagnostic in &entry.diagnostics {
            render_policy::record(diagnostic.clone());
        }
        let items = entry.items.clone();
        parts.push_back(entry);
        self.hits.update(|hits| hits + 1);
        Some(items)
    }

    fn keep(&self, entry: Entry) {
        let mut parts = self.parts.borrow_mut();
        parts.push_back(entry);
        let mut bytes: usize = parts.iter().map(|entry| entry.bytes).sum();
        while parts.len() > PARTS || (parts.len() > 1 && bytes > BYTES) {
            bytes -= parts.pop_front().expect("more than one part").bytes;
        }
    }

    /// Let go of the scenes that are gone.
    pub(in crate::render::ncf) fn sweep(&self) {
        self.parts.borrow_mut().retain(|Entry { key, .. }| {
            key.file.strong_count() > 0 && key.fonts.strong_count() > 0
        });
    }
}

/// About how much memory a list holds on to. Frames of movies are by far the
/// largest things in one.
pub(super) fn bytes(items: &Items) -> usize {
    let outline = |outline: &Outline| match outline {
        Outline::Trace(trace) => size_of_val(trace.points()),
        Outline::Ellipse(_) | Outline::Box { .. } => 0,
    };
    let held = |item: &Item| match &item.kind {
        Kind::Footage(frame) => frame.bytes().len(),
        Kind::Drawing(Drawing { shape, inks }) => {
            let edge = match shape {
                Shape::Outline(edge) | Shape::Crisp(edge) => edge,
                Shape::Mark(mark) => &mark.footprint,
            };
            outline(edge) + size_of_val(&**inks)
        }
        Kind::Group(group) => {
            let mask = match &group.mask {
                Some(Mask::Outline { outline, .. }) => Some(outline),
                _ => None,
            };
            let glass = group.behind.as_ref().map(|behind| behind.within.as_ref());
            let edges = mask.into_iter().chain(glass.flatten());
            edges.map(|edge| outline(edge)).sum()
        }
        Kind::Scene(scene) => match &scene.content {
            Content::Flat { items, .. } => bytes(items),
            Content::Space(space) => space.planes.iter().map(|plane| bytes(&plane.items)).sum(),
        },
        Kind::BoxShadow(_) | Kind::Bent(_) => 0,
    };
    let things = items.iter().deep();
    things.map(|item| size_of::<Item>() + held(item)).sum()
}

#[cfg(test)]
mod tests {
    use super::super::super::testing::*;
    use super::*;
    use nothing_picture::Picture;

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
        scene.describe(shown([40, 20], true, at(frame)), kept, pose)
    }

    #[test]
    fn what_never_changes_is_described_once_and_every_frame_is_whole() -> Result<()> {
        let scene = source(SCENE)?;
        let kept = Kept::default();
        let early = describe(&scene, 0, &kept, None)?;
        let late = describe(&scene, 12, &kept, None)?;
        let [a, b] = [&early, &late].map(addresses);
        assert_eq!((a.len(), a[0]), (3, b[0]));
        assert_ne!(a[1], b[1]);
        // The last one is still too, see [`super::super::still`].
        assert_eq!(a[2], b[2]);
        assert_eq!(late, describe(&scene, 12, &Kept::default(), None)?);
        assert_ne!(early, late);
        // Two elements never change, but only one of them shows.
        let parts = kept.first_parts.parts.borrow();
        let kept = parts
            .iter()
            .map(|part| (part.key.part.elements, part.items.iter().count()));
        assert!(kept.eq([(2, 1)]));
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
        assert!(a[2] != b[2] && b[1] != c[1]);
        assert_ne!(first, second);
        let fresh = Kept::default();
        assert_eq!(second, describe(&scene, 12, &fresh, Some(&moved(2.)))?);
        assert_eq!(later, describe(&scene, 13, &fresh, Some(&moved(2.)))?);
        Ok(())
    }

    #[test]
    fn an_outline_counts_in_a_shape_in_a_mask_and_in_glass() -> Result<()> {
        let taken = |content: &str| -> Result<usize> {
            let open = r#"<scene width="40" height="20" frame-rate="24">"#;
            let scene = source(&format!("{open}{content}</scene>"))?;
            let picture = describe(&scene, 0, &Kept::default(), None)?;
            let Content::Flat { items, .. } = &picture.scene.content else {
                unreachable!("the scene is flat");
            };
            Ok(bytes(items))
        };
        let shape = |points: usize, look: &str| {
            let zigzag: String = (1..points).map(|at| format!("L{at} {}", at % 2)).collect();
            format!(r#"<shape><path d="M0 0{zigzag}Z"/>{look}</shape>"#)
        };
        let red = r##"<fill><paint><solid color="#FF0000FF"/></paint></fill>"##;
        let glass = r#"<backdrop-filter><blur sigma="2"/></backdrop-filter>"#;
        let mask = |points| format!(r#"<mask type="geometry">{}</mask>"#, shape(points, ""));
        for of in [
            &|points| shape(points, red) as String,
            &|points| shape(points, glass),
            &|points| format!("<group>{}{}</group>", mask(points), shape(3, red)),
        ] as [&dyn Fn(usize) -> String; 3]
        {
            let [few, many] = [taken(&of(3))?, taken(&of(1003))?];
            assert!(many >= few + 1000 * size_of::<[f32; 2]>(), "{few} {many}");
        }
        Ok(())
    }

    #[test]
    fn a_warning_from_a_kept_part_comes_with_every_frame() -> Result<()> {
        let text = r##"<shape><text x="1" y="9" font-size="8" line-height="1" font-family="Another">A</text>
          <fill><paint><solid color="#FF0000FF"/></paint></fill></shape><shape><path d="M9 9L9 0L4 7Z"/>"##;
        let source = SCENE.replacen(r#"<shape><path d="M9 9L9 0L4 7Z"/>"#, text, 1);
        let shapes = source.split_once('>').unwrap().1;
        let scene = text_scene(BOXES, shapes.strip_suffix("</scene>").unwrap())?;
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
    fn a_kept_part_with_a_shader_is_only_for_who_may_run_it() -> Result<()> {
        let still = r##"<solid color="#FF0000FF"/></paint></fill>"##;
        let filter = r#"<filter><shader href="keep.wgsl"/></filter>"#;
        let scene = SCENE.replacen(still, &format!("{still}{filter}"), 1);
        let keep = "fn effect(p: vec2f, color: vec4f) -> vec4f { return color; }";
        let scene = files(&[("main.nothing", &scene), ("keep.wgsl", keep)])?;
        let kept = Kept::default();
        let describe = |shaders| {
            let shown = Shown {
                shaders,
                ..shown([40, 20], true, at(0))
            };
            scene.describe(shown, &kept, None)
        };
        describe(true)?;
        assert!(describe(false).is_err());
        // It is still there for the others.
        assert_eq!(
            addresses(&describe(true)?)[0],
            addresses(&describe(true)?)[0]
        );
        Ok(())
    }

    #[test]
    fn only_so_many_parts_are_kept_and_none_of_a_scene_that_is_gone() -> Result<()> {
        let scene = source(SCENE)?;
        let kept = Kept::default();
        let at_width = |width: u32| scene.describe(shown([width, 20], true, at(0)), &kept, None);
        for width in 40..41 + PARTS as u32 {
            at_width(width)?;
        }
        let parts = &kept.first_parts;
        assert_eq!(parts.parts.borrow().len(), PARTS);
        // The one that nobody asked for the longest is gone, and no other.
        for (width, hits) in [(41, 1), (40, 1), (42, 1)] {
            at_width(width)?;
            assert_eq!(parts.hits.get(), hits, "{width}");
        }
        parts.sweep();
        assert_eq!(parts.parts.borrow().len(), PARTS);
        drop(scene);
        parts.sweep();
        assert!(parts.parts.borrow().is_empty());
        Ok(())
    }
}
