//! What the editor draws to say which layer is meant. A layer is outlined by
//! its box, cut to what shows of it. On top of the box come marks that say what
//! kind of layer it is.
use super::polygon::Point;
use nothing_editor_hud::primitives::{Outline as HudOutline, Stroke};
use serde::Serialize;

/// The outline of one layer at one frame, in picture pixels.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Outline {
    /// The layer's box where it shows: the corners of a convex polygon, or
    /// nothing where none of it does.
    // TODO(editor): Cut it by the masks above the layer.
    pub showing: Vec<Point>,
    /// What says which kind of layer this is. Empty for a layer its box describes.
    // TODO(editor): Read them from a scene: the baselines of a text, the
    // contour of a path or a rounded rectangle.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<Mark>,
    /// The part of the picture that the marks are drawn in.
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
