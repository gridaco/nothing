//! How each piece of a contour carries the artwork: where a part of it lands,
//! and how wide the mark is there.
use super::{Brush, profile::Profile, progressive};
use anyhow::{Result, bail, ensure};
use skia_safe::{ContourMeasure, ContourMeasureIter, Matrix, Path};
use std::borrow::Cow;

/// Longest edge a fitted outline may keep straight, in fit units (the
/// smaller of a local unit and one device pixel).
pub(super) const STEP: f32 = 0.5;
/// Farthest, in fit units, that a fitted arc may stray from its chord.
pub(super) const CHORD: f32 = 0.01;
/// How finely a piece is measured. A curve is read as chords that stray
/// from it by at most half a unit over this.
pub(super) const MEASURE: f32 = 256.;

/// How one piece carries the artwork: the distance along the piece that
/// each artwork x lands on, and the width of the mark at each distance.
pub(super) struct Fit<'a> {
    pub(super) length: f32,
    pub(super) size: [f32; 2],
    width: f32,
    profile: Option<&'a Profile>,
    /// The stretched middle in artwork coordinates and in distances along the piece.
    pub(super) middle: ([f32; 2], [f32; 2]),
    /// The local units along the piece that one unit of an end spans: the
    /// scale across, or less where the piece is too short for both ends.
    end_scale: f32,
    /// Only partially revealed contours need an artwork clip and a
    /// distance interval for the tonal mesh.
    pub(super) reveal: Option<progressive::Window>,
    pub(super) visible: [f32; 2],
}

/// The artwork coordinate and full width of one mesh column.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct ToneSample {
    pub(super) x: f32,
    pub(super) width: f32,
}

impl Fit<'_> {
    fn new<'a>(brush: &'a Brush<'_>, contour: &ContourMeasure, width: f32) -> Fit<'a> {
        let size = brush.art.size();
        let length = contour.length();
        let [head, tail] = brush.ends;
        let protected = head + tail;
        let scale = width / size[1];
        let (end_scale, span) = if protected == 0. {
            (0., [0., length])
        } else if scale >= length / protected {
            // The ends meet. Computing each boundary separately can leave
            // a sliver of middle artwork or even reverse the two distances.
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
        Fit {
            length,
            size,
            width,
            profile: brush.profile.as_ref(),
            middle: ([head, size[0] - tail], span),
            end_scale,
            reveal: None,
            visible: [0., length],
        }
    }

    /// The distance along the piece where artwork x lands.
    pub(super) fn distance(&self, x: f32) -> f32 {
        let ([from, to], [near, far]) = self.middle;
        if x <= from {
            x * self.end_scale
        } else if x >= to {
            self.length - (self.size[0] - x) * self.end_scale
        } else {
            near + (x - from) * (far - near) / (to - from)
        }
    }

    /// The artwork x that lands at a distance along the piece.
    pub(super) fn x(&self, distance: f32) -> f32 {
        let ([from, to], [near, far]) = self.middle;
        if distance < near && self.end_scale > 0. {
            distance / self.end_scale
        } else if distance > far && self.end_scale > 0. {
            self.size[0] - (self.length - distance) / self.end_scale
        } else if far > near {
            from + (distance - near) * (to - from) / (far - near)
        } else {
            from
        }
    }

    /// Incoming and outgoing samples at a station. Interpolating across
    /// either jump would stretch the change over a whole neighboring band.
    pub(super) fn tone_samples(&self, distance: f32) -> [ToneSample; 2] {
        let mut incoming = ToneSample {
            x: self.x(distance),
            width: self.width(distance),
        };
        let mut outgoing = incoming;
        let ([head, tail], [near, far]) = self.middle;
        if near == far && distance == near {
            incoming.x = head;
            outgoing.x = tail;
        }
        if let Some(profile) = self.profile {
            // Compare in the same units as knots(), so a rounded distance
            // need not divide back to exactly the authored fraction.
            let first = profile
                .stops
                .partition_point(|stop| stop[0] * self.length < distance);
            let after = profile
                .stops
                .partition_point(|stop| stop[0] * self.length <= distance);
            if first < after {
                incoming.width = self.width * profile.stops[first][1];
                outgoing.width = self.width * profile.stops[after - 1][1];
            }
        }
        [incoming, outgoing]
    }

    /// The width of the mark at a distance along the piece.
    pub(super) fn width(&self, distance: f32) -> f32 {
        self.profile.map_or(self.width, |profile| {
            self.width * profile.at(distance / self.length)
        })
    }

    pub(super) fn widest(&self) -> f32 {
        self.profile
            .map_or(self.width, |profile| self.width * profile.widest())
    }

    /// The signed offset from the contour of artwork y at a distance.
    pub(super) fn offset(&self, distance: f32, y: f32) -> f32 {
        (y - self.size[1] / 2.) * self.width(distance) / self.size[1]
    }

    /// The most local units that one unit of artwork spans, either way.
    pub(super) fn scale(&self) -> f32 {
        let ([from, to], [near, far]) = self.middle;
        ((far - near) / (to - from))
            .max(self.end_scale)
            .max(self.widest() / self.size[1])
    }

    /// Distances strictly inside the piece where the fit changes its slope:
    /// the knots of the width profile and the edges of the stretched middle.
    pub(super) fn knots(&self) -> Vec<f32> {
        let mut knots: Vec<f32> = self
            .profile
            .map(|profile| {
                profile
                    .stops
                    .iter()
                    .map(|stop| stop[0] * self.length)
                    .collect()
            })
            .unwrap_or_default();
        if self.end_scale > 0. {
            let (_, [near, far]) = self.middle;
            knots.extend([near, far]);
        }
        knots.retain(|distance| *distance > 0. && *distance < self.length);
        knots.sort_by(f32::total_cmp);
        knots.dedup();
        knots
    }
}

/// Only the final positions of scattered copies may narrow to Skia points.
/// The other two brushes fit artwork directly to the native path.
#[derive(Clone)]
pub(in crate::render::ncf) enum Pieces<'a> {
    Fit(Cow<'a, Path>),
    Scatter(&'a kurbo::BezPath),
}

impl<'a> From<&'a Path> for Pieces<'a> {
    fn from(path: &'a Path) -> Self {
        Self::Fit(Cow::Borrowed(path))
    }
}

impl<'a> From<&'a kurbo::BezPath> for Pieces<'a> {
    fn from(path: &'a kurbo::BezPath) -> Self {
        Self::Scatter(path)
    }
}

/// Fit in units fine enough for the largest magnification, keeping one
/// uniform scale for lengths, widths, corners, folds and the work budget.
/// Return geometry to local coordinates before the paint stack sees it.
pub(super) struct FitSpace<'a> {
    pub(super) pieces: Pieces<'a>,
    pub(super) width: f32,
    pub(super) unit: f32,
    pub(super) scatter_step: f32,
}

impl<'a> FitSpace<'a> {
    pub(super) fn new(mut pieces: Pieces<'a>, width: f32, pixel: f32) -> Result<Self> {
        // Device precision affects the stretch fit and the flattening of
        // scattered artwork, never the placement of the rigid copies.
        let mut unit = 1.;
        if let Pieces::Fit(path) = &mut pieces {
            unit = pixel.min(1.);
            if unit != 1. {
                *path = Cow::Owned(path.with_transform(&Matrix::scale((1. / unit, 1. / unit))));
            }
            ensure!(
                path.is_finite(),
                "brushed stroke exceeds native coordinates"
            );
        }
        let width = width / unit;
        ensure!(
            width.is_finite(),
            "brushed stroke exceeds native coordinates"
        );
        Ok(Self {
            pieces,
            width,
            unit,
            scatter_step: STEP * pixel.min(1.),
        })
    }

    pub(super) fn local(&self, outline: Path) -> Path {
        if self.unit == 1. {
            outline
        } else {
            outline.with_transform(&Matrix::scale((self.unit, self.unit)))
        }
    }
}

/// Both the outline and the tonal mesh use the same fit and window.
/// Each subpath carries its own artwork. An authored trim measures total
/// drawn distance, excluding pen lifts, before selecting within each one.
pub(super) fn stretch_contours<'a>(
    brush: &'a Brush<'_>,
    space: &FitSpace,
    window: Option<[f64; 2]>,
    mut visit: impl FnMut(ContourMeasure, Fit<'a>) -> Result<()>,
) -> Result<()> {
    let Pieces::Fit(path) = &space.pieces else {
        bail!("stretch requires a native path");
    };
    let contours = || ContourMeasureIter::new(path, false, Some(MEASURE));
    let [start, end] = window.unwrap_or([0., 1.]);
    if !brush.progressive() || [start, end] == [0., 1.] {
        for contour in contours() {
            if contour.length() > 0. {
                let fit = Fit::new(brush, &contour, space.width);
                visit(contour, fit)?;
            }
        }
        return Ok(());
    }
    let contours: Vec<_> = contours().filter(|c| c.length() > 0.).collect();
    let total = contours.iter().map(|c| f64::from(c.length())).sum::<f64>();
    ensure!(total.is_finite(), "nonfinite measured path length");
    let mut offset = 0.;
    for contour in contours {
        let length = f64::from(contour.length());
        let from = offset;
        offset += length;
        // Compare fractions first so landing on a pen lift never exposes
        // a sliver of the following contour.
        if end <= from / total || start >= offset / total {
            continue;
        }
        let lo = if start <= from / total {
            0.
        } else {
            start * total - from
        };
        let hi = if end >= offset / total {
            length
        } else {
            end * total - from
        };
        let mut fit = Fit::new(brush, &contour, space.width);
        fit.visible = [lo as f32, hi as f32];
        if fit.visible[0] >= fit.visible[1] {
            continue;
        }
        if fit.visible != [0., fit.length] {
            fit.reveal = Some(progressive::Window::new(
                fit.size.map(f64::from),
                length,
                f64::from(space.width),
                brush.ends.map(f64::from),
                [lo / length, hi / length],
            ));
        }
        visit(contour, fit)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::{
        Artwork, Kind,
        tests::{ENDS, artwork},
    };
    use super::*;

    #[test]
    fn the_fit_inverts_across_its_parts() {
        let art = Artwork::Ink(artwork(100., 20., ENDS));
        let brush = Brush {
            art: &art,
            kind: Kind::Stretch,
            profile: None,
            ends: [10., 30.],
        };
        let pieces = Path::from_svg("M0 0H500").unwrap();
        let contour = ContourMeasureIter::new(&pieces, false, None)
            .next()
            .unwrap();
        let fit = Fit::new(&brush, &contour, 40.);
        for x in [0., 5., 10., 40., 69.9, 70., 85., 100.] {
            assert!((fit.x(fit.distance(x)) - x).abs() < 1e-3, "{x}");
        }
        assert_eq!(fit.knots(), vec![20., 440.]);
    }
}
