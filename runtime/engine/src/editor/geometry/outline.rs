//! What the editor draws to say which layer is meant. A layer is always
//! outlined by its box, cut to what its ancestors leave showing. On top of the
//! box come marks that say what kind of layer it is. Each kind has a rule, the
//! rules are tried in order, and a layer no rule knows keeps the box alone.
use super::coverage::{Clip, LeafGeometry, Point, corners};
use crate::{graphics::Content, render::affine::LayerSpace};
use nothing_editor_hud::primitives::{Outline as HudOutline, Stroke};
use serde::Serialize;
use skia_safe::Matrix;

/// The outline of one layer at one frame, in picture pixels.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Outline {
    /// The layer's box where masks and wipes above it leave it showing: the
    /// corners of a convex polygon, or nothing where none of it shows.
    pub showing: Vec<Point>,
    /// What says which kind of layer this is. Empty for a layer its box describes.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<Mark>,
    /// The part of the picture the same masks and wipes leave. Marks are drawn inside it.
    #[serde(skip)]
    pub(in crate::editor) window: Vec<Point>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Mark {
    /// The edge of a vector shape, as SVG path data.
    Contour { d: String },
    /// The line a row of text sits on, from its left to its right.
    Baseline { from: Point, to: Point },
}

impl Outline {
    /// Adapt the sampled layer's outline to drawable HUD geometry.
    pub(in crate::editor) fn hud(
        &self,
    ) -> HudOutline<'_, impl ExactSizeIterator<Item = Stroke<'_, &str>>> {
        HudOutline {
            boundary: &self.showing,
            detail_clip: &self.window,
            details: self.marks.iter().map(|mark| match mark {
                Mark::Contour { d } => Stroke::Path(d.as_str()),
                Mark::Baseline { from, to } => Stroke::Segment([*from, *to]),
            }),
        }
    }
}

/// A layer as the painter sampled it, for a rule to look at.
pub(super) struct Subject<'a> {
    pub content: &'a Content,
    pub space: LayerSpace,
    /// Nothing for a group, whose children are drawables of their own.
    pub leaf: Option<&'a LeafGeometry>,
}

/// One way of saying what a layer is. A rule that does not know the layer's
/// kind, or cannot work its shape out, answers nothing and the next is asked.
type Rule = fn(&Subject<'_>) -> Option<Vec<Mark>>;

/// Tried in order. Add a kind of layer by adding its rule here.
// TODO(editor): Trace an imported SVG, the opaque part of an image and the
// silhouette of a 3D object. Each is a rule here once its source can supply a
// contour. Cut by the shape of a mask and not by its bounds.
const RULES: &[Rule] = &[text_baselines, vector_contour];

fn text_baselines(subject: &Subject<'_>) -> Option<Vec<Mark>> {
    let Content::Label { .. } = subject.content else {
        return None;
    };
    let lines = &subject.leaf?.baselines;
    (!lines.is_empty()).then(|| {
        lines
            .iter()
            .map(|&[left, right, y]| Mark::Baseline {
                from: subject.space.to_composition([left, y]),
                to: subject.space.to_composition([right, y]),
            })
            .collect()
    })
}

fn vector_contour(subject: &Subject<'_>) -> Option<Vec<Mark>> {
    let path = match subject.content {
        Content::Rect(rect) => rect.contour().ok()?,
        Content::Path(path) => crate::render::path::contour(path).ok()?,
        _ => return None,
    };
    // A plain rectangle is its box, which is drawn already.
    if path.is_empty() || path.is_rect().is_some() {
        return None;
    }
    let [[a, b, x], [c, d, y]] = subject.space.rows().map(|row| row.map(|v| v as f32));
    let placed = path.with_transform(&Matrix::new_all(a, b, x, c, d, y, 0., 0., 1.));
    placed
        .is_finite()
        .then(|| vec![Mark::Contour { d: placed.to_svg() }])
}

/// `quad` is the layer's box in the picture and `clips` are the masks and
/// wipes from its ancestors through the layer itself.
pub(super) fn describe(
    subject: &Subject<'_>,
    quad: [Point; 4],
    clips: &[Clip],
    canvas: [u32; 2],
) -> Outline {
    let cut = |polygon: Vec<Point>| {
        clips
            .iter()
            .fold(polygon, |polygon, clip| clip.shape(polygon))
    };
    let [width, height] = canvas.map(f64::from);
    Outline {
        showing: cut(quad.to_vec()),
        marks: RULES
            .iter()
            .find_map(|rule| rule(subject))
            .unwrap_or_default(),
        window: cut(corners([0., 0., width, height]).to_vec()),
    }
}
