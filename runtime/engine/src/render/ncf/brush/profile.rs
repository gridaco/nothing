//! How the width of a stroke changes along its way.
use super::super::{Element, moment::Moment};
use anyhow::{Context, Result, ensure};
use nothing_format::ncf::UnqualifiedAttributes;

/// Names of the width profile on a stroke.
const WIDTHS: &str = "stroke-profile-widths";
const POSITIONS: &str = "stroke-profile-positions";

/// Width along a piece: multiples of the stroke width at fractions of the
/// piece's length, linear between them and held beyond the first and last.
#[derive(Clone, PartialEq)]
pub(super) struct Profile {
    /// Each stop's fraction and multiple, with fractions in order.
    pub(super) stops: Vec<[f64; 2]>,
}

impl Profile {
    /// The multiple at a fraction of the piece. At equal fractions the
    /// width arrives at the first stop's multiple and leaves at the last.
    pub(super) fn at(&self, fraction: f64) -> f64 {
        let after = self.stops.partition_point(|stop| stop[0] <= fraction);
        match (
            after.checked_sub(1).map(|i| self.stops[i]),
            self.stops.get(after).copied(),
        ) {
            (Some(a), Some(b)) => a[1] + (b[1] - a[1]) * (fraction - a[0]) / (b[0] - a[0]),
            (Some(stop), None) | (None, Some(stop)) => stop[1],
            (None, None) => 1.,
        }
    }

    pub(super) fn widest(&self) -> f64 {
        self.stops
            .iter()
            .fold(0., |widest, stop| widest.max(stop[1]))
    }
}

/// Whether a stroke authors a value or keys for it.
fn authored(stroke: Element<'_, '_>, name: &str) -> bool {
    stroke.has_unqualified_attribute(name)
        || stroke.children().any(|node| {
            node.has_tag_name("animate")
                && node.unqualified_attribute("attributeName") == Some(name)
        })
}

/// The width profile a stroke samples, if it authors one.
pub(super) fn profile(ctx: &Moment<'_>, stroke: Element<'_, '_>) -> Result<Option<Profile>> {
    let positions = ctx.sample.optional_string(stroke, POSITIONS)?;
    let Some(widths) = ctx.sample.optional_string(stroke, WIDTHS)? else {
        // Positions need a width profile both in the source and at this sample.
        ensure!(
            positions.is_none() && (!authored(stroke, POSITIONS) || authored(stroke, WIDTHS)),
            "{}",
            ctx.error(stroke, format!("{POSITIONS} needs {WIDTHS}"))
        );
        return Ok(None);
    };
    let numbers = |raw: &str| -> Option<Vec<f32>> {
        raw.split_ascii_whitespace()
            .map(|value| value.parse::<f32>().ok().filter(|value| value.is_finite()))
            .collect()
    };
    let widths = numbers(&widths)
        .filter(|widths| !widths.is_empty() && widths.iter().all(|width| *width >= 0.))
        .with_context(|| ctx.error(stroke, format!("{WIDTHS} lists nonnegative numbers")))?;
    let fractions = if let Some(positions) = positions {
        let fractions = numbers(&positions)
            .filter(|fractions| {
                fractions.iter().all(|at| (0. ..=1.).contains(at))
                    && fractions.windows(2).all(|pair| pair[0] <= pair[1])
            })
            .with_context(|| {
                ctx.error(
                    stroke,
                    format!("{POSITIONS} lists fractions from 0 to 1 in order"),
                )
            })?;
        ensure!(
            fractions.len() == widths.len(),
            "{}",
            ctx.error(
                stroke,
                format!("{POSITIONS} gives one position for each width")
            )
        );
        fractions
    } else {
        let gaps = widths.len().saturating_sub(1).max(1) as f32;
        (0..widths.len()).map(|index| index as f32 / gaps).collect()
    };
    let stops = fractions
        .into_iter()
        .zip(widths)
        .map(|(at, width)| [at, width].map(f64::from))
        .collect();
    Ok(Some(Profile { stops }))
}

/// Diagnose a width profile on a stroke without a brush. A band of changing
/// width would need rules for its caps and joins.
pub(in crate::render::ncf) fn unbrushed(ctx: &Moment<'_>, stroke: Element<'_, '_>) -> Result<()> {
    ensure!(
        !authored(stroke, WIDTHS) && !authored(stroke, POSITIONS),
        "{}",
        ctx.error(stroke, "a width profile needs a brushed stroke")
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_profile_is_linear_between_stops_and_holds_beyond_them() {
        let profile = Profile {
            stops: vec![[0.2, 0.5], [0.6, 1.5], [0.6, 0.5], [1., 1.]],
        };
        let near = |fraction: f64, multiple: f64| (profile.at(fraction) - multiple).abs() < 1e-9;
        assert!(near(0., 0.5) && near(0.2, 0.5) && near(0.4, 1.));
        // Two stops at one fraction: the width arrives at the first and
        // leaves at the last.
        assert!(near(0.599, 1.4975) && near(0.6, 0.5) && near(0.8, 0.75) && near(1., 1.));
        assert_eq!(profile.widest(), 1.5);
    }
}
