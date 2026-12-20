//! Borrowed picture-space geometry. A presenter projects it into its view.

pub type Point = [f64; 2];

/// Drawable geometry for a stroke. The caller supplies the path representation.
pub enum Stroke<'a, Path> {
    Segment([Point; 2]),
    ClosedPolygon(&'a [Point]),
    Path(Path),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Emphasis {
    Selection,
    Hover,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrokeRole {
    SelectionBoundary,
    Detail,
    Hover,
}

/// The already clipped boundary plus optional detail strokes in picture space.
/// The painter clips the details together against the supplied polygon.
pub struct Outline<'a, Details> {
    pub boundary: &'a [Point],
    pub detail_clip: &'a [Point],
    pub details: Details,
}

#[derive(Debug, PartialEq, Eq)]
pub struct OutlineStyle {
    pub boundary: Option<StrokeRole>,
    pub details: Option<StrokeRole>,
}

impl<Details: ExactSizeIterator> Outline<'_, Details> {
    pub fn style(&self, emphasis: Emphasis) -> OutlineStyle {
        let has_details = self.details.len() > 0;
        let (boundary, details) = match emphasis {
            Emphasis::Selection => (
                Some(StrokeRole::SelectionBoundary),
                has_details.then_some(StrokeRole::Detail),
            ),
            Emphasis::Hover if has_details => (None, Some(StrokeRole::Hover)),
            Emphasis::Hover => (Some(StrokeRole::Hover), None),
        };
        OutlineStyle { boundary, details }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOX: &[Point] = &[[0., 0.], [10., 0.], [10., 10.], [0., 10.]];

    #[test]
    fn geometry_alone_gets_a_selection_or_hover_boundary() {
        let outline = Outline {
            boundary: BOX,
            detail_clip: BOX,
            details: std::iter::empty::<Stroke<'_, ()>>(),
        };
        assert_eq!(
            outline.style(Emphasis::Selection),
            OutlineStyle {
                boundary: Some(StrokeRole::SelectionBoundary),
                details: None
            }
        );
        assert_eq!(
            outline.style(Emphasis::Hover),
            OutlineStyle {
                boundary: Some(StrokeRole::Hover),
                details: None
            }
        );
    }

    #[test]
    fn detail_strokes_share_a_clip_and_hover_uses_them_as_the_outline() {
        let clip = &BOX[..3];
        let curve = [[2., 3.], [8., 9.]];
        let outline = Outline {
            boundary: BOX,
            detail_clip: clip,
            details: [Stroke::Segment([[0., 5.], [10., 5.]]), Stroke::Path(&curve)].into_iter(),
        };
        assert_eq!(outline.detail_clip, clip);
        assert_eq!(
            outline.style(Emphasis::Selection),
            OutlineStyle {
                boundary: Some(StrokeRole::SelectionBoundary),
                details: Some(StrokeRole::Detail)
            }
        );
        assert_eq!(
            outline.style(Emphasis::Hover),
            OutlineStyle {
                boundary: None,
                details: Some(StrokeRole::Hover)
            }
        );
        assert_eq!(outline.details.len(), 2);
    }
}
