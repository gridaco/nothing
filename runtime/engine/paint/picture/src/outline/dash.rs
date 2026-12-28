//! Cut the center line by distance before widening it. A run can cross a
//! corner or the start of a closed path without acquiring caps there.
use super::{Contour, Heading, Outline, Pen, Route, Rule, Stroke};

#[derive(Debug, PartialEq)]
enum Run {
    Line(Contour),
    Dot(Heading),
}

impl Outline {
    /// Alternating runs of ink and gaps, in the units of the outline. The
    /// phase starts anew on each contour. A positive offset advances into the
    /// pattern. Returns `None` for an invalid pattern or if it would take more
    /// than `limit` runs to draw, including zero-length ones.
    pub fn dashed(
        &self,
        stroke: &Stroke,
        pattern: &[f32],
        offset: f32,
        limit: usize,
    ) -> Option<Self> {
        let mut pen = Pen::default();
        for run in self.runs(pattern, offset, limit)? {
            if stroke.width > 0. {
                match run {
                    Run::Line(line) if line.is_finite() => stroke.widen(&line, &mut pen),
                    Run::Line(_) => {}
                    Run::Dot(end) => stroke.dot(end, &mut pen),
                }
            }
        }
        Some(Self::Trace(pen.finish(Rule::NonZero)))
    }

    fn runs(&self, pattern: &[f32], offset: f32, limit: usize) -> Option<Vec<Run>> {
        let total = pattern.iter().map(|&v| f64::from(v)).sum::<f64>();
        if !offset.is_finite()
            || total <= 0.
            || !total.is_finite()
            || pattern.iter().any(|&v| v < 0.)
        {
            return None;
        }
        let count = pattern.len() * (1 + pattern.len() % 2);
        let period = total * (1 + pattern.len() % 2) as f64;
        let width = |i: usize| f64::from(pattern[i % pattern.len()]);
        let mut phase = f64::from(offset).rem_euclid(period);
        let mut first = 0;
        while phase > 0. && first < count && phase >= width(first) {
            phase -= width(first);
            first += 1;
        }
        let mut dashed = Vec::new();
        let mut remaining = limit;
        for contour in self.contours() {
            let Some(route) = Route::along(&contour) else {
                if first % 2 == 0 {
                    remaining = remaining.checked_sub(1)?;
                    dashed.push(Run::Line(contour));
                }
                continue;
            };
            let length = route.length();
            if !length.is_finite()
                || (length / period).floor() * (count / 2) as f64 > remaining as f64 + 1.
            {
                return None;
            }
            let mut spans = Vec::new();
            let (mut at, mut index) = (-phase, first);
            while at < length {
                let step = width(index);
                let end = at + step;
                if step > 0. && end <= at {
                    return None;
                }
                if index % 2 == 0 {
                    remaining = remaining.checked_sub(1)?;
                    spans.push([at.max(0.), end.min(length)]);
                }
                at = end;
                index = (index + 1) % count;
            }
            if contour.is_closed
                && spans.first().is_some_and(|s| s[0] == 0.)
                && spans.last().is_some_and(|s| s[1] == length)
            {
                if spans.len() == 1 {
                    dashed.push(Run::Line(contour));
                    continue;
                }
                let start = spans.pop()?[0];
                let end = spans.remove(0)[1];
                let mut joined = route.part(start, length);
                joined.extend(route.part(0., end));
                if let Some(run) = Contour::new(joined, false) {
                    dashed.push(Run::Line(run));
                }
            }
            for [a, b] in spans {
                if a == b {
                    dashed.push(Run::Dot(route.at(a)));
                } else if let Some(run) = Contour::new(route.part(a, b), false) {
                    dashed.push(Run::Line(run));
                }
            }
        }
        Some(dashed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Bounds, Cap, Join, Stroke};

    #[test]
    fn the_run_over_the_seam_has_one_join_and_two_caps() {
        let shape = Outline::from(Bounds::of([10.; 2]));
        let dashes = shape.runs(&[6., 4.], 3., 10).unwrap();
        assert_eq!(dashes.len(), 4);
        assert!(
            dashes
                .iter()
                .all(|d| matches!(d, Run::Line(line) if line.curves.len() == 2 && !line.is_closed))
        );
        assert!(
            matches!(&shape.runs(&[40., 5.], 0., 1).unwrap()[0], Run::Line(line) if line.is_closed)
        );
        assert_eq!(shape.runs(&[6., 4.], -7., 10).unwrap(), dashes);
        assert!(shape.runs(&[0.01, 0.01], 0., 2).is_none());
        assert!(shape.runs(&[0., 0.], 0., 2).is_none());
    }

    #[test]
    fn square_dots_follow_their_tangent() {
        let mut pen = Pen::default();
        pen.start([5.; 2]);
        pen.line([15.; 2]);
        let line = Outline::Trace(pen.finish(Rule::NonZero));
        let stroke = Stroke {
            width: 2.,
            cap: Cap::Square,
            join: Join::Bevel,
            limit: 4.,
        };
        for length in [0., 0.00001] {
            let dots = line.dashed(&stroke, &[length, 5.], 0., 10).unwrap();
            assert!(dots.holds([5., 6.25]));
            assert!(!dots.holds([5.9, 5.9]));
        }
    }

    #[test]
    fn round_caps_paint_dots_and_odd_patterns_repeat_twice() {
        let shape = Outline::from(Bounds::of([10.; 2]));
        let stroke = Stroke {
            width: 2.,
            cap: Cap::Round,
            join: Join::Round,
            limit: 4.,
        };
        let dots = shape.dashed(&stroke, &[0., 5.], 0., 10).unwrap();
        assert!(dots.holds([5., 0.]));
        assert!(!dots.holds([2., 0.]));
        assert_eq!(shape.runs(&[3.], 2., 10), shape.runs(&[3., 3.], 2., 10));
    }
}
