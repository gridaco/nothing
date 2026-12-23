//! Skia works out where outlines run. A picture gets them as plain data.
use nothing_picture::{Bounds, Outline, Rule, Shared, Trace, Verb};
use skia_safe::{Path, PathFillType, PathVerb, Rect};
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
        min: [rect.left, rect.top],
        max: [rect.right, rect.bottom],
    }
}

pub(super) fn outline(path: &Path) -> Outline {
    if let Some(oval) = path.is_oval() {
        return Outline::Ellipse(bounds(oval));
    }
    if let Some(round) = path.is_rrect() {
        let radii = round.radii_ref();
        if radii.iter().all(|radius| radius.x == radius.y) {
            return Outline::Box {
                bounds: bounds(*round.bounds()),
                radii: radii.map(|radius| radius.x),
            };
        }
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
    use skia_safe::{PathDirection, PathOp, Point, RRect};

    #[test]
    fn ellipses_and_round_corners_stay_exact() {
        let oval = Rect::new(1., 2., 9., 6.);
        let ellipse = Outline::Ellipse(bounds(oval));
        let round = RRect::new_rect_radii(oval, &[1., 2., 0., 2.].map(|r| Point::new(r, r)));
        let corners = Outline::Box {
            bounds: bounds(oval),
            radii: [1., 2., 0., 2.],
        };
        for (path, expected) in [
            (
                Path::oval_with_start_index(oval, PathDirection::CW, 1),
                ellipse,
            ),
            (
                Path::rrect_with_start_index(round, PathDirection::CW, 0),
                corners,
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
}
