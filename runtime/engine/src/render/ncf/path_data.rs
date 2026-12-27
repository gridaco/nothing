//! Draws what path data describes.
use anyhow::{Result, ensure};
use nothing_format::ncf::curve::{Command, commands};
use nothing_picture::{Contour, Curve, Outline, Pen, Point, Rule};
use std::mem::take;

pub(crate) struct Drawn {
    pub(crate) outline: Outline,
    /// Whether it begins more than one contour. Another move does, and so does
    /// whatever follows a close, even one more close.
    pub(super) is_compound: bool,
}

fn at(point: kurbo::Point) -> Point {
    [point.x, point.y]
}

pub(crate) fn draw(data: &str, rule: Rule) -> Result<Drawn> {
    let mut pen = Pen::default();
    let mut last = None;
    let mut is_compound = false;
    commands(data, |command| {
        is_compound |=
            last == Some(Command::Close) || last.is_some() && matches!(command, Command::Move(_));
        last = Some(command);
        match command {
            Command::Move(to) => pen.start(at(to)),
            Command::Line(to) => pen.line(at(to)),
            Command::Quad(control, to) => pen.quad(at(control), at(to)),
            Command::Cubic(first, second, to) => pen.cubic(at(first), at(second), at(to)),
            Command::Arc(arc) => {
                for (control, to, weight) in arc.conics() {
                    pen.conic(at(control), at(to), weight);
                }
            }
            Command::Close => pen.close(),
        }
        Ok(())
    })
    .map_err(anyhow::Error::msg)?;
    let outline = Outline::Trace(pen.finish(rule));
    ensure!(outline.is_finite(), "nonfinite or invalid path geometry");
    Ok(Drawn {
        outline,
        is_compound,
    })
}

/// The contours that path data describes, with every digit of its numbers.
pub(super) fn contours(data: &str) -> Result<Vec<Contour>> {
    let mut contours = Vec::new();
    let mut curves: Vec<Curve> = Vec::new();
    let (mut start, mut here) = ([0.; 2], [0.; 2]);
    commands(data, |command| {
        match command {
            Command::Move(to) => {
                contours.extend(Contour::new(take(&mut curves), false));
                start = at(to);
            }
            Command::Line(to) => curves.push(Curve::line(here, at(to))),
            Command::Quad(control, to) => curves.push(Curve::quad(here, at(control), at(to))),
            Command::Cubic(first, second, to) => {
                curves.push(Curve::cubic(here, at(first), at(second), at(to)));
            }
            Command::Arc(arc) => {
                for (control, to, weight) in arc.conics() {
                    let from = curves.last().map_or(here, Curve::end);
                    curves.push(Curve::conic(from, at(control), at(to), weight));
                }
            }
            Command::Close => contours.extend(Contour::new(take(&mut curves), true)),
        }
        here = curves.last().map_or(start, Curve::end);
        Ok(())
    })
    .map_err(anyhow::Error::msg)?;
    contours.extend(Contour::new(curves, false));
    Ok(contours)
}

#[cfg(test)]
mod tests {
    use super::*;
    use nothing_picture::{Bounds, Place};

    fn outline(data: &str, rule: Rule) -> Result<Outline> {
        draw(data, rule).map(|drawn| drawn.outline)
    }

    #[test]
    fn a_move_and_whatever_follows_a_close_begin_a_contour() -> Result<()> {
        for (data, is_compound) in [
            ("M1 1H7", false),
            ("M1 1H7Z", false),
            ("M1 1H7ZM12 1H18", true),
            ("M0 0M1 1H7", true),
            ("M1 1H7ZH9", true),
            ("M1 1H7ZZ", true),
        ] {
            assert_eq!(
                draw(data, Rule::NonZero)?.is_compound,
                is_compound,
                "{data}"
            );
        }
        Ok(())
    }

    #[test]
    fn data_draws_with_round_arcs_and_goes_on_after_a_close() -> Result<()> {
        // Half a circle, closed, and a line from where that began.
        let half = outline("M10 0a10 10 0 0 1-20 0z l0-5", Rule::EvenOdd)?;
        assert_eq!(half.rule(), Rule::EvenOdd);
        let [round, line] = &half.contours()[..] else {
            panic!("two contours");
        };
        assert!(round.is_closed && !line.is_closed);
        assert_eq!(line.start, [10., 0.]);
        for curve in &round.curves {
            for share in [0., 0.3, 0.8] {
                let [x, y] = curve.at(share);
                assert!((x.hypot(y) - 10.).abs() < 1e-5 || y.abs() < 1e-6);
            }
        }
        let around = half.around(&Place::HERE);
        let expected = Bounds {
            min: [-10., -5.],
            max: [10., 10.],
        };
        assert!((0..2).all(|axis| {
            (around.min[axis] - expected.min[axis]).abs() < 1e-5
                && (around.max[axis] - expected.max[axis]).abs() < 1e-5
        }));
        Ok(())
    }

    #[test]
    fn an_arc_of_no_size_is_left_out_and_one_without_a_radius_is_a_line() -> Result<()> {
        let nowhere = outline("M3 4A5 5 0 1 0 3 4", Rule::NonZero)?;
        assert!(nowhere.contours()[0].curves.is_empty());
        let line = outline("M3 4A0 5 0 1 0 9 4", Rule::NonZero)?;
        assert_eq!(line, outline("M3 4H9", Rule::NonZero)?);
        Ok(())
    }

    #[test]
    fn contours_keep_every_digit_and_leave_out_what_draws_nothing() -> Result<()> {
        // Short numbers would hold neither of these.
        let (left, right) = (100_000_000.1, 100_000_000.3);
        let line = &contours(&format!("M{left} 0.1H{right}"))?[0];
        assert_eq!(line.start, [left, 0.1]);
        assert_eq!(line.curves, [Curve::line([left, 0.1], [right, 0.1])]);
        // Each arc is a circle, also after another one.
        let round = &contours("M10 0A10 10 0 0 1-10 0 10 10 0 0 1 10 0Z")?[0];
        assert!(round.is_closed && round.curves.len() >= 4);
        for curve in &round.curves {
            for share in [0., 0.3, 0.8, 1.] {
                let [x, y] = curve.at(share);
                assert!((x.hypot(y) - 10.).abs() < 1e-12);
            }
        }
        // A move by itself and an arc that ends where it starts draw nothing.
        // After a close the pen stands where the contour began.
        let several = contours("M0 0M1 2H7V5Zl3 4M9 9A5 5 0 1 0 9 9M3 3")?;
        let ends = several
            .iter()
            .map(|contour| (contour.start, contour.is_closed));
        assert_eq!(
            ends.collect::<Vec<_>>(),
            [([1., 2.], true), ([1., 2.], false)]
        );
        assert_eq!(several[1].curves, [Curve::line([1., 2.], [4., 6.])]);
        assert!(contours("M0 0H").is_err());
        Ok(())
    }

    #[test]
    fn a_point_that_short_numbers_cannot_hold_is_refused() {
        let error = outline("M0 0L1e39 0", Rule::NonZero).unwrap_err();
        assert_eq!(error.to_string(), "nonfinite or invalid path geometry");
    }
}
