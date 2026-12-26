//! Skia works out where outlines run. A picture gets them as plain data.
use nothing_picture::{Bounds, Outline, Place, Rule, Shared, Trace, Verb};
use skia_safe::{Matrix, Path, PathFillType, PathVerb, Rect};
use std::cell::OnceCell;

/// A region to work with, and the same region as a picture shows it.
#[derive(Clone, Default)]
pub(super) struct Region {
    pub(super) path: Path,
    outline: OnceCell<Shared<Outline>>,
}

impl Region {
    /// The outline of a shape that is known exactly.
    pub(super) fn exact(path: Path, outline: Outline) -> Self {
        Self {
            path,
            outline: OnceCell::from(Shared::new(outline)),
        }
    }

    pub(super) fn outline(&self) -> Shared<Outline> {
        let known = || Shared::new(outline(&self.path));
        self.outline.get_or_init(known).clone()
    }
}

impl From<Path> for Region {
    fn from(path: Path) -> Self {
        Self {
            path,
            outline: OnceCell::new(),
        }
    }
}

pub(super) fn bounds(rect: Rect) -> Bounds {
    Bounds {
        min: [rect.left, rect.top].map(f64::from),
        max: [rect.right, rect.bottom].map(f64::from),
    }
}

pub(super) fn rect(bounds: &Bounds) -> Rect {
    let [[left, top], [right, bottom]] = [bounds.min, bounds.max].map(|end| end.map(|n| n as f32));
    Rect::new(left, top, right, bottom)
}

pub(super) fn matrix(place: &Place) -> Matrix {
    let [[a, b, c], [d, e, f]] = [place.across, place.down].map(|row| row.map(|n| n as f32));
    Matrix::new_all(a, b, c, d, e, f, 0., 0., 1.)
}

pub(super) fn outline(path: &Path) -> Outline {
    if let Some(oval) = path.is_oval() {
        return Outline::Ellipse(bounds(oval));
    }
    if let Some(round) = path.is_rrect() {
        return Outline::Box {
            bounds: bounds(*round.bounds()),
            radii: round
                .radii_ref()
                .map(|radius| [radius.x, radius.y].map(f64::from)),
        };
    }
    let verbs = path
        .verbs()
        .iter()
        .map(|verb| match verb {
            PathVerb::Move => Verb::Move,
            PathVerb::Line => Verb::Line,
            PathVerb::Quad => Verb::Quad,
            PathVerb::Conic => Verb::Conic,
            PathVerb::Cubic => Verb::Cubic,
            PathVerb::Close => Verb::Close,
        })
        .collect();
    let points = path.points().iter().map(|point| [point.x, point.y]);
    let rule = match path.fill_type() {
        PathFillType::EvenOdd | PathFillType::InverseEvenOdd => Rule::EvenOdd,
        PathFillType::Winding | PathFillType::InverseWinding => Rule::NonZero,
    };
    let trace = Trace::new(verbs, points.collect(), path.conic_weights().to_vec(), rule);
    Outline::Trace(trace.expect("a path has the points its verbs need"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use skia_safe::{
        Matrix, Paint, PaintJoin, PaintStyle, PathBuilder, PathDirection, PathOp, Point, RRect,
        path_utils,
    };

    #[test]
    fn ellipses_and_round_corners_stay_exact() {
        let oval = Rect::new(1., 2., 9., 6.);
        let ellipse = Outline::Ellipse(bounds(oval));
        let round = RRect::new_rect_radii(oval, &[1., 2., 0., 2.].map(|r| Point::new(r, r)));
        let round = Path::rrect_with_start_index(round, PathDirection::CW, 0);
        // A stretched corner is a quarter of an ellipse.
        let stretched = round.with_transform(&Matrix::scale((3., 0.5)));
        for (path, expected) in [
            (
                Path::oval_with_start_index(oval, PathDirection::CW, 1),
                ellipse,
            ),
            (
                round,
                Outline::Box {
                    bounds: bounds(oval),
                    radii: [[1.; 2], [2.; 2], [0.; 2], [2.; 2]],
                },
            ),
            (
                stretched,
                Outline::Box {
                    bounds: bounds(Rect::new(3., 1., 27., 3.)),
                    radii: [[3., 0.5], [6., 1.], [0.; 2], [6., 1.]],
                },
            ),
        ] {
            assert_eq!(outline(&path), expected);
            // A union with nothing is still the same shape.
            let same = Path::new().op(&path, PathOp::Union).unwrap();
            assert_eq!(outline(&same), expected);
        }
        let Outline::Trace(trace) = outline(&Path::rect(oval, None)) else {
            panic!("a box without round corners is its four lines");
        };
        assert_eq!(trace.points()[0], [1., 2.]);
    }

    #[test]
    fn a_wide_stroke_around_a_box_is_a_box_with_round_corners() {
        let mut pen = Paint::default();
        pen.set_style(PaintStyle::Stroke)
            .set_stroke_width(12.6)
            .set_stroke_join(PaintJoin::Round);
        let edge = Path::rect(Rect::from_xywh(74.85, 55.8, 50.3, 8.4), None);
        let mut stroke = PathBuilder::new();
        assert!(path_utils::fill_path_with_paint(
            &edge,
            &pen,
            &mut stroke,
            None,
            None
        ));
        let Outline::Box { radii, .. } = outline(&stroke.detach()) else {
            panic!("the corners have become curves");
        };
        // Skia works them out from points, a rounding error apart.
        assert!(radii.iter().any(|[across, down]| across != down));
        assert!(radii.as_flattened().iter().all(|r| (r - 6.3).abs() < 1e-4));
    }
}
