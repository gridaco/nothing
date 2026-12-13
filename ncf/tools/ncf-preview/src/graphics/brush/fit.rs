//! Sampled width and protected ends, shared by the outline and tone fits.
use super::{Context, Node, Piece, Reading, Result, Trace, UnqualifiedAttributes, windows};
use crate::progressive::Window;
use crate::schema::brush_list;

const WIDTHS: &str = "stroke-profile-widths";
const POSITIONS: &str = "stroke-profile-positions";

fn authored(stroke: Node, name: &str) -> bool {
    stroke.has_unqualified_attribute(name)
        || stroke.children().any(|node| {
            node.has_tag_name("animate")
                && node.unqualified_attribute("attributeName") == Some(name)
        })
}

pub(in super::super) fn unbrushed(ctx: &Context, stroke: Node) -> Result<()> {
    if authored(stroke, WIDTHS) || authored(stroke, POSITIONS) {
        return Err(ctx.error(stroke, "a width profile needs a brushed stroke"));
    }
    Ok(())
}

pub(super) fn slice(ctx: &Context, brush: Node, width: f64) -> Result<[f64; 2]> {
    let Some(raw) = ctx
        .sample
        .optional_string(brush, "slice")
        .map_err(|e| ctx.error(brush, &e))?
    else {
        return Ok([0.0; 2]);
    };
    let values = brush_list("slice", &raw).map_err(|e| ctx.error(brush, &e))?;
    let ends = [values[0], *values.last().unwrap()];
    if ends[0] + ends[1] >= width {
        return Err(ctx.error(brush, "the slices leave no artwork between them"));
    }
    Ok(ends)
}

/// (fraction of the piece, multiple of stroke-width). Empty means uniform.
#[derive(Default)]
pub(super) struct Profile(Vec<(f64, f64)>);

impl Profile {
    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(super) fn sample(ctx: &Context, stroke: Node) -> Result<Self> {
        let read = |name| {
            ctx.sample
                .optional_string(stroke, name)
                .map_err(|e| ctx.error(stroke, &e))
        };
        let positions = read(POSITIONS)?;
        let Some(widths) = read(WIDTHS)? else {
            if positions.is_some() || (authored(stroke, POSITIONS) && !authored(stroke, WIDTHS)) {
                return Err(ctx.error(stroke, &format!("{POSITIONS} needs {WIDTHS}")));
            }
            return Ok(Self::default());
        };
        let widths = brush_list(WIDTHS, &widths).map_err(|e| ctx.error(stroke, &e))?;
        let fractions = if let Some(raw) = positions {
            let fractions = brush_list(POSITIONS, &raw).map_err(|e| ctx.error(stroke, &e))?;
            if fractions.len() != widths.len() {
                return Err(ctx.error(
                    stroke,
                    &format!("{POSITIONS} gives one position for each width"),
                ));
            }
            fractions
        } else {
            let gaps = (widths.len() - 1).max(1) as f64;
            (0..widths.len()).map(|i| i as f64 / gaps).collect()
        };
        Ok(Self(fractions.into_iter().zip(widths).collect()))
    }
}

/// A piecewise linear map from the artwork's horizontal axis to distances
/// on one piece. The vertical scale is determined separately at each station.
pub(super) struct Fit<'a> {
    length: f64,
    pub(super) size: [f64; 2],
    /// Selected contour distances. The artwork and profile still use
    /// the entire length, including the hidden parts on either side.
    pub(super) range: [f64; 2],
    pub(super) reveal: Option<Window>,
    width: f64,
    profile: &'a Profile,
    widest: f64,
    /// Endpoints of the middle in artwork coordinates and in local distances.
    middle: ([f64; 2], [f64; 2]),
    end_scale: f64,
}

impl<'a> Fit<'a> {
    /// A refit arrives here as an already cut piece with a full window.
    /// Only a progressive trim has partial windows on the original runs.
    pub(super) fn each(
        pieces: &[Piece],
        window: [f64; 2],
        size: [f64; 2],
        width: f64,
        profile: &'a Profile,
        ends: [f64; 2],
        mut draw: impl FnMut(&Trace, &Self) -> Reading<()>,
    ) -> Reading<()> {
        for (piece, bounds) in pieces.iter().zip(windows(pieces, window, None)?) {
            if bounds[0] >= bounds[1] {
                continue;
            }
            let Some(trace) = piece.trace()? else {
                continue;
            };
            let fit = Self::new(size, trace.length, width, profile, ends, bounds);
            if fit.widest() > 0. {
                draw(&trace, &fit)?;
            }
        }
        Ok(())
    }

    fn new(
        size: [f64; 2],
        length: f64,
        width: f64,
        profile: &'a Profile,
        [head, tail]: [f64; 2],
        bounds: [f64; 2],
    ) -> Self {
        let protected = head + tail;
        let scale = width / size[1];
        let (end_scale, span) = if protected == 0. {
            (0., [0., length])
        } else if scale >= length / protected {
            // Compute the meeting distance once. A short mark has no sliver
            // of middle artwork, even when one slice takes the entire length.
            let compressed = length / protected;
            let join = if tail == 0. {
                length
            } else {
                head * compressed
            };
            (compressed, [join, join])
        } else {
            (scale, [head * scale, length - tail * scale])
        };
        let widest = width
            * profile
                .0
                .iter()
                .map(|(_, w)| *w)
                .reduce(f64::max)
                .unwrap_or(1.);
        Self {
            length,
            size,
            range: bounds.map(|f| f * length),
            reveal: (bounds != [0., 1.])
                .then(|| Window::new(size, length, width, [head, tail], bounds)),
            width,
            profile,
            widest,
            middle: ([head, size[0] - tail], span),
            end_scale,
        }
    }

    pub(super) fn widest(&self) -> f64 {
        self.widest
    }

    pub(super) fn scale(&self) -> f64 {
        let ([from, to], [near, far]) = self.middle;
        ((far - near) / (to - from))
            .max(self.end_scale)
            .max(self.widest / self.size[1])
    }

    pub(super) fn distance(&self, x: f64) -> f64 {
        let ([from, to], [near, far]) = self.middle;
        if x < from {
            x * self.end_scale
        } else if x > to {
            self.length - (self.size[0] - x) * self.end_scale
        } else if x == to {
            far
        } else {
            near + (x - from) / (to - from) * (far - near)
        }
    }

    pub(super) fn x(&self, distance: f64) -> f64 {
        let ([from, to], [near, far]) = self.middle;
        if distance < near {
            distance / self.end_scale
        } else if distance > far {
            self.size[0] - (self.length - distance) / self.end_scale
        } else if far > near {
            from + (distance - near) / (far - near) * (to - from)
        } else {
            from
        }
    }

    /// At a step, the preceding interval ends at the first width, and the
    /// following one begins at the last. Compare distances in the same units
    /// as knots(), so roundoff cannot move a stop to the wrong side.
    fn widths(&self, distance: f64) -> [f64; 2] {
        let stops = &self.profile.0;
        let at = stops.partition_point(|&(f, _)| f * self.length < distance);
        if at < stops.len() && stops[at].0 * self.length == distance {
            let after = stops.partition_point(|&(f, _)| f * self.length <= distance);
            return [self.width * stops[at].1, self.width * stops[after - 1].1];
        }
        let w = match (at.checked_sub(1).map(|i| stops[i]), stops.get(at).copied()) {
            (Some((a, left)), Some((b, right))) => {
                let t = (distance - a * self.length) / (b * self.length - a * self.length);
                left + (right - left) * t
            }
            (Some((_, w)), None) | (None, Some((_, w))) => w,
            _ => 1.,
        };
        [self.width * w; 2]
    }

    pub(super) fn width(&self, distance: f64) -> f64 {
        self.widths(distance)[1]
    }

    /// (artwork x, full width) on the two sides of a station. No band
    /// should interpolate across a width step or a collapsed middle.
    pub(super) fn columns(&self, distance: f64) -> [(f64, f64); 2] {
        let ([head, tail], [near, far]) = self.middle;
        let [before, after] = self.widths(distance);
        if near == far && distance == near {
            [(head, before), (tail, after)]
        } else {
            let x = self.x(distance);
            [(x, before), (x, after)]
        }
    }

    pub(super) fn offset(&self, distance: f64, y: f64) -> f64 {
        (y / self.size[1] - 0.5) * self.width(distance)
    }

    /// Distances strictly inside the piece where the fit changes slope or jumps.
    pub(super) fn knots(&self) -> Vec<f64> {
        let mut knots: Vec<_> = self
            .profile
            .0
            .iter()
            .map(|&(p, _)| p * self.length)
            .collect();
        knots.extend(self.middle.1);
        knots.retain(|distance| *distance > 0.0 && *distance < self.length);
        knots.sort_by(f64::total_cmp);
        knots.dedup();
        knots
    }
}
