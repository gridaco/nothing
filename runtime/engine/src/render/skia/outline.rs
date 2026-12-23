//! Places, colors and outlines as Skia holds them.
use nothing_picture::{Bounds, Color, Outline, Place, Rule, Shared, Trace, Verb};
use skia_safe::{Color4f, Matrix, Path, PathDirection, PathFillType, PathVerb, Point, RRect, Rect};
use std::{
    cell::RefCell,
    collections::HashMap,
    sync::{Arc, Weak},
};

pub(super) fn matrix(place: &Place) -> Matrix {
    let ([a, b, c], [d, e, f]) = (place.across, place.down);
    Matrix::new_all(a, b, c, d, e, f, 0., 0., 1.)
}

pub(super) fn color(color: &Color) -> Color4f {
    Color4f::new(color.red, color.green, color.blue, color.alpha)
}

pub(super) fn rect(bounds: &Bounds) -> Rect {
    let ([left, top], [right, bottom]) = (bounds.min, bounds.max);
    Rect::new(left, top, right, bottom)
}

/// Skia draws a path it knows to be an oval or a rounded box in its own way.
/// So they have to be made as such.
pub(super) fn path(outline: &Outline) -> Path {
    match outline {
        Outline::Ellipse(bounds) => Path::oval_with_start_index(rect(bounds), PathDirection::CW, 1),
        Outline::Box { bounds, radii } if *radii == [[0.; 2]; 4] => Path::rect(rect(bounds), None),
        Outline::Box { bounds, radii } => {
            let rounded =
                RRect::new_rect_radii(rect(bounds), &radii.map(|[x, y]| Point::new(x, y)));
            Path::rrect_with_start_index(rounded, PathDirection::CW, 0)
        }
        Outline::Trace(trace) => traced(trace),
    }
}

fn traced(trace: &Trace) -> Path {
    let points: Vec<_> = trace
        .points()
        .iter()
        .map(|&[x, y]| Point::new(x, y))
        .collect();
    let verbs: Vec<_> = trace
        .verbs()
        .iter()
        .map(|verb| match verb {
            Verb::Move => PathVerb::Move,
            Verb::Line => PathVerb::Line,
            Verb::Quad => PathVerb::Quad,
            Verb::Conic => PathVerb::Conic,
            Verb::Cubic => PathVerb::Cubic,
            Verb::Close => PathVerb::Close,
        })
        .collect();
    let rule = match trace.rule() {
        Rule::NonZero => PathFillType::Winding,
        Rule::EvenOdd => PathFillType::EvenOdd,
    };
    Path::raw(&points, &verbs, trace.weights(), rule, None)
}

/// An outline that stands somewhere, in the units of what holds it.
pub(super) fn traced_at(paths: &Paths, place: &Place, outline: &Shared<Outline>) -> Path {
    let path = paths.path(outline);
    if *place == Place::HERE {
        path
    } else {
        path.make_transform(&matrix(place))
    }
}

/// Paths of outlines that outlive a picture. Skia knows a path by a number
/// of its own and keeps small shapes it has drawn for that number, so an
/// unchanged outline has to come back as the same path.
#[derive(Default)]
pub(super) struct Paths(RefCell<HashMap<*const Outline, (Weak<Outline>, Path)>>);

impl Paths {
    /// Let go of the paths whose outlines are gone.
    pub(super) fn sweep(&self) {
        self.0
            .borrow_mut()
            .retain(|_, (outline, _)| outline.strong_count() > 0);
    }

    pub(super) fn path(&self, outline: &Shared<Outline>) -> Path {
        let outline = outline.arc();
        let key = Arc::as_ptr(outline);
        if let Some((_, path)) = self.0.borrow().get(&key) {
            return path.clone();
        }
        let path = path(outline);
        // Nobody else can bring back an outline that only the picture holds.
        if Arc::strong_count(outline) > 1 {
            self.0
                .borrow_mut()
                .insert(key, (Arc::downgrade(outline), path.clone()));
        }
        path
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_outline_somebody_keeps_comes_back_as_the_same_path() {
        let paths = Paths::default();
        let outline = Shared::new(Outline::Ellipse(Bounds {
            min: [0.; 2],
            max: [4., 2.],
        }));
        let once = paths.path(&outline).generation_id();
        assert_ne!(once, paths.path(&outline).generation_id());
        let kept = outline.clone();
        let first = paths.path(&outline).generation_id();
        assert_eq!(first, paths.path(&kept).generation_id());
        paths.sweep();
        assert_eq!(first, paths.path(&kept).generation_id());
        drop((outline, kept));
        paths.sweep();
        assert!(paths.0.borrow().is_empty());
    }

    #[test]
    fn boxes_keep_both_radii_of_every_corner() {
        let radii = [[3., 0.5], [6., 1.], [0.; 2], [2., 2.000_001]];
        let made = path(&Outline::Box {
            bounds: Bounds {
                min: [3., 1.],
                max: [27., 9.],
            },
            radii,
        });
        let corners = made
            .is_rrect()
            .expect("a rounded box")
            .radii_ref()
            .to_owned();
        assert_eq!(corners.map(|corner| [corner.x, corner.y]), radii);
    }

    #[test]
    fn traces_keep_every_curve_and_their_rule() {
        let source =
            Path::from_svg("M1 2L3 4Q5 6 7 8A3 2 10 0 1 11 12C1 2 3 4 5 6Z M9 9L8 1").unwrap();
        let trace = Trace::new(
            source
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
                .collect(),
            source.points().iter().map(|p| [p.x, p.y]).collect(),
            source.conic_weights().to_vec(),
            Rule::EvenOdd,
        )
        .unwrap();
        assert!(!trace.weights().is_empty());
        assert_eq!(
            path(&Outline::Trace(trace)),
            source.with_fill_type(PathFillType::EvenOdd)
        );
    }
}
