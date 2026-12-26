//! Brushes still work with the outlines of Skia.
use nothing_picture::{Bounds, Contour, Outline, Pen, Rule, Trace, Verb};
use skia_safe::{Path, PathBuilder, PathFillType, PathVerb, Rect};

fn bounds(rect: Rect) -> Bounds {
    Bounds {
        min: [rect.left, rect.top].map(f64::from),
        max: [rect.right, rect.bottom].map(f64::from),
    }
}

pub(super) fn path(contours: &[Contour]) -> Path {
    let mut pen = Pen::default();
    for contour in contours {
        pen.start(contour.start);
        let mut curves = contour.curves.iter().peekable();
        while let Some(curve) = curves.next() {
            // Closing it draws the last line.
            let closes = contour.is_closed && curve.is_line() && curves.peek().is_none();
            if !closes {
                pen.curve(curve);
            }
        }
        if contour.is_closed {
            pen.close();
        }
    }
    let trace = pen.finish(Rule::NonZero);
    let mut points = trace.points().iter().map(|&[x, y]| (x, y));
    let mut weights = trace.weights().iter();
    let mut next = || points.next().expect("a verb has its points");
    let mut path = PathBuilder::new();
    for verb in trace.verbs() {
        match verb {
            Verb::Move => path.move_to(next()),
            Verb::Line => path.line_to(next()),
            Verb::Quad => path.quad_to(next(), next()),
            Verb::Conic => path.conic_to(next(), next(), *weights.next().unwrap()),
            Verb::Cubic => path.cubic_to(next(), next(), next()),
            Verb::Close => path.close(),
        };
    }
    path.detach()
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
