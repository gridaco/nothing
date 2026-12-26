//! Brushed strokes: artwork laid along each piece of contour a stroke keeps.
//!
//! Stretch refits each piece by default. Progressive reveal and scatter
//! select ink or copies along the original contour before overlap.
mod artwork;
mod contour;
mod fit;
mod fold;
mod layout;
#[path = "../../../../../ncf/shared/scatter.rs"]
mod placement;
mod polygons;
mod profile;
#[path = "../../../../../ncf/shared/progressive.rs"]
mod progressive;
mod scatter;
mod stretch;
mod strips;

pub(super) use artwork::Artwork;
pub(crate) use layout::BrushLayouts;
pub(super) use profile::unbrushed;
pub(super) use scatter::authored;

use super::{Element, child, moment::Moment};
use anyhow::{Context, Result, bail, ensure};
use fit::{FitSpace, stretch_contours};
use nothing_format::ncf::UnqualifiedAttributes;
use nothing_picture::{
    Contour, Mark, Outline, Pen, Piece, Place, Point, Ribbon, Route, Rule, Shared,
};
use polygons::Budget;
use profile::{Profile, profile};
use scatter::Scatter;
use stretch::stretch;

enum Kind {
    /// One copy of the artwork spans each piece.
    Stretch,
    /// Fit one strip to the original contour and reveal part of it.
    Progressive,
    /// Place whole copies at fixed distances from each authored subpath's start.
    Scatter(Scatter),
}

pub(super) struct Brush<'a> {
    art: &'a Artwork,
    kind: Kind,
    profile: Option<Profile>,
    /// The lengths of artwork at its start and its end that keep their
    /// proportions while the middle stretches.
    ends: [f32; 2],
}

impl Brush<'_> {
    pub(super) fn progressive(&self) -> bool {
        matches!(self.kind, Kind::Progressive)
    }

    pub(super) fn scatters(&self) -> bool {
        matches!(self.kind, Kind::Scatter(_))
    }
}

/// The protected ends a brush names with `slice`, in artwork units.
fn slice(ctx: &Moment<'_>, node: Element<'_, '_>, size: [f32; 2]) -> Result<[f32; 2]> {
    let Some(raw) = ctx.sample.optional_string(node, "slice")? else {
        return Ok([0., 0.]);
    };
    let values: Option<Vec<f32>> = raw
        .split_ascii_whitespace()
        .map(|value| {
            value
                .parse::<f32>()
                .ok()
                .filter(|value| value.is_finite() && *value >= 0.)
        })
        .collect();
    let ends = match values.as_deref() {
        Some(&[both]) => [both, both],
        Some(&[head, tail]) => [head, tail],
        _ => bail!(
            "{}",
            ctx.error(node, "slice lists one or two nonnegative numbers")
        ),
    };
    // Something has to stretch.
    ensure!(
        ends[0] + ends[1] < size[0],
        "{}",
        ctx.error(node, "the slices leave no artwork between them")
    );
    Ok(ends)
}

/// The reference a node makes to brush artwork.
pub(super) fn href<'a>(node: Element<'a, '_>) -> Option<&'a str> {
    node.has_tag_name("brush")
        .then(|| node.unqualified_attribute("href"))
        .flatten()
}

/// The sampled brush of a stroke, if it has one.
pub(super) fn of<'a>(ctx: &Moment<'a>, stroke: Element<'_, '_>) -> Result<Option<Brush<'a>>> {
    let Some(node) = child(stroke, "brush") else {
        return Ok(None);
    };
    let href = node
        .unqualified_attribute("href")
        .with_context(|| ctx.error(node, "brush needs href"))?;
    let art = ctx
        .file
        .brushes
        .get(href)
        .with_context(|| ctx.error(node, "missing prepared brush artwork"))?;
    let kind = match ctx.string(node, "type", "")?.as_str() {
        "stretch" => Kind::Stretch,
        "stretch-progressive" => Kind::Progressive,
        "scatter" => Kind::Scatter(Scatter::of(ctx, node)?),
        other => bail!(
            "{}",
            ctx.error(node, format!("unknown brush type {other:?}"))
        ),
    };
    let profile = profile(ctx, stroke)?;
    // A sampled copy scale is independent of the stretch profile.
    ensure!(
        !matches!(kind, Kind::Scatter(_)) || profile.is_none(),
        "{}",
        ctx.error(stroke, "a width profile needs a stretch brush")
    );
    // Scattered copies are not stretched, so slices have no effect there.
    let ends = match kind {
        Kind::Stretch | Kind::Progressive => slice(ctx, node, art.size())?,
        Kind::Scatter(_) => [0.; 2],
    };
    Ok(Some(Brush {
        art,
        kind,
        profile,
        ends,
    }))
}

/// Refit takes trimmed pieces. Progressive and scatter take the original
/// contours with an optional trim interval. For tonal artwork the result is
/// the footprint, the region where the tone may lay paint.
pub(super) fn coverage(
    brush: &Brush<'_>,
    contours: &[Contour],
    width: f64,
    pixel: f64,
    window: Option<[f64; 2]>,
) -> Result<Outline> {
    let space = FitSpace::new(brush, contours, width, pixel);
    Ok(lay(brush, &space, window, &mut Budget::default())?.footprint)
}

/// What a brush leaves along some contours.
#[derive(Default)]
struct Laid {
    footprint: Outline,
    /// For tonal artwork the columns along each contour, and the reveal that
    /// limits the end of its artwork.
    pieces: Vec<(Piece, Option<progressive::Window>)>,
    copies: Vec<Place>,
}

fn lay(
    brush: &Brush<'_>,
    space: &FitSpace,
    window: Option<[f64; 2]>,
    budget: &mut Budget,
) -> Result<Laid> {
    let mut laid = Laid::default();
    let footprint;
    let (art, tonal) = match brush.art {
        Artwork::Ink(art) => (art, false),
        Artwork::Tone(tone) => {
            footprint = tone.footprint();
            (&footprint, true)
        }
    };
    if space.width <= 0. || art.edges.is_empty() {
        return Ok(laid);
    }
    let mut pen = Pen::default();
    match &brush.kind {
        Kind::Stretch | Kind::Progressive => {
            let mut draw = |polygon: &[Point]| {
                pen.polygon(polygon.iter().map(|point| point.map(|at| at * space.unit)));
            };
            stretch_contours(brush, space, window, |route, fit| {
                let ends_early = fit.visible[1] < fit.length && brush.ends[1] > 0.;
                let limit = fit.reveal.filter(|_| ends_early);
                let piece = stretch(&mut draw, art, &route, &fit, budget, tonal)?;
                laid.pieces.extend(piece.map(|piece| (piece, limit)));
                Ok(())
            })?;
        }
        Kind::Scatter(scatter) => {
            laid.copies = scatter.lay(art, space, window, budget)?;
            let edges = art.edges.iter().map(Route::curves);
            let edges: Vec<Vec<_>> = edges
                .map(|curves| curves.map(|(curve, _)| curve).collect())
                .collect();
            for copy in &laid.copies {
                for edge in &edges {
                    let placed: Vec<_> = edge.iter().map(|curve| curve.placed(copy)).collect();
                    pen.ring(&placed);
                }
            }
        }
    }
    laid.footprint = Outline::Trace(pen.finish(Rule::NonZero));
    ensure!(
        laid.footprint.is_finite(),
        "brushed stroke exceeds native coordinates"
    );
    Ok(laid)
}

/// A brushed mark of tonal artwork, and the region that no part of it leaves.
pub(super) struct ToneMark {
    pub(super) footprint: Shared<Outline>,
    pub(super) mark: Mark,
}

impl ToneMark {
    fn new(footprint: Shared<Outline>, tone: nothing_picture::Tone) -> Self {
        let mark = Mark {
            footprint: footprint.clone(),
            tone,
        };
        Self { footprint, mark }
    }
}

/// The mark of a brushed stroke whose artwork is tone, or nothing for ink.
/// `pixel` is the length of one device pixel in local units.
pub(super) fn tone(
    brush: &Brush<'_>,
    contours: &[Contour],
    width: f64,
    pixel: f64,
    window: Option<[f64; 2]>,
    layouts: Option<&BrushLayouts>,
) -> Result<Option<ToneMark>> {
    let Artwork::Tone(tone) = brush.art else {
        return Ok(None);
    };
    let space = FitSpace::new(brush, contours, width, pixel);
    // Refit trims are already part of the contours. Progressive windows and
    // scattered placements have inputs of their own.
    if let (Kind::Stretch, None, Some(layouts)) = (&brush.kind, window, layouts) {
        let (footprint, strips) = layouts.fit(brush, &space)?;
        let artwork = tone.artwork.clone();
        let tone = nothing_picture::Tone::Bent(vec![Ribbon { artwork, strips }]);
        return Ok(Some(ToneMark::new(footprint, tone)));
    }
    let mut budget = Budget::default();
    let laid = lay(brush, &space, window, &mut budget)?;
    let tone = if let Kind::Scatter(scatter) = &brush.kind {
        nothing_picture::Tone::Scattered {
            artwork: tone.artwork.clone(),
            copies: Shared::new(laid.copies),
            overlap: scatter.overlap,
        }
    } else {
        let ribbons = strips::ribbons(tone, space.unit, laid.pieces);
        if !laid.footprint.is_empty() {
            for ribbon in &ribbons {
                strips::check(&ribbon.strips, &mut budget)?;
            }
        }
        nothing_picture::Tone::Bent(ribbons)
    };
    Ok(Some(ToneMark::new(Shared::new(laid.footprint), tone)))
}

#[cfg(test)]
mod cases;

#[cfg(test)]
mod tests {
    use super::{
        artwork::{Art, Tone},
        *,
    };
    use crate::render::ncf::{path_data, testing::paint};
    use nothing_picture::{
        Blend, Color, Drawing, Fill, Format, Ink, Items, Picture, Pixels, Shape,
    };
    use std::{fs, path::Path, sync::Arc};

    pub(super) fn artwork(width: f32, height: f32, body: &str) -> Art {
        Art::parse(&format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}">{body}</svg>"#
        ))
        .unwrap()
    }

    pub(super) fn contours(data: &str) -> Vec<Contour> {
        path_data::contours(data).unwrap()
    }

    pub(super) fn fitted(art: &Art, kind: Kind, route: &str, width: f64) -> Outline {
        profiled(art, kind, route, width, None)
    }

    pub(super) fn profiled(
        art: &Art,
        kind: Kind,
        route: &str,
        width: f64,
        stops: Option<&[[f64; 2]]>,
    ) -> Outline {
        brushed(art, kind, route, width, stops, [0., 0.])
    }

    pub(super) fn brushed(
        art: &Art,
        kind: Kind,
        route: &str,
        width: f64,
        stops: Option<&[[f64; 2]]>,
        ends: [f32; 2],
    ) -> Outline {
        let brush = Brush {
            art: &Artwork::Ink(art.clone()),
            kind,
            profile: stops.map(|stops| Profile {
                stops: stops.to_vec(),
            }),
            ends,
        };
        coverage(&brush, &contours(route), width, 1., None).unwrap()
    }

    /// A full-height head 10 long, a rail 4 high and a tail 12 high.
    pub(super) const ENDS: &str = r#"<path d="M0 0H10V8H90V4H100V16H90V12H10V20H0Z"/>"#;

    pub(super) fn covers(outline: &Outline, x: f64, y: f64) -> bool {
        outline.holds([x, y])
    }

    pub(super) const BOX: &str = r#"<path d="M0 0H100V20H0Z"/>"#;

    /// How much black ink a shape shows that stands at `place`, for each of 200
    /// by 200 pixels.
    fn painted(shape: Shape, place: Place) -> Vec<f32> {
        let black = Color {
            red: 0.,
            green: 0.,
            blue: 0.,
            alpha: 1.,
        };
        let ink = Ink {
            fill: Fill::Color(black),
            blend: Blend::Normal,
        };
        let mut items = Items::default();
        let drawing = Drawing {
            shape,
            inks: vec![ink],
        };
        items.push(place, nothing_picture::Kind::Drawing(drawing));
        let raster = paint(&Picture::of([200; 2], items)).unwrap();
        let (pixels, _) = raster.rgba.as_chunks::<4>();
        pixels.iter().map(|pixel| pixel[3].into()).collect()
    }

    pub(super) fn sampled(outline: Outline, place: Place) -> Vec<f32> {
        painted(Shape::Outline(Shared::new(outline)), place)
    }

    pub(super) fn sampled_at(mark: &ToneMark, place: Place) -> Vec<f32> {
        painted(Shape::Mark(mark.mark.clone()), place)
    }

    pub(super) fn sampled_mark(mark: &ToneMark) -> Vec<f32> {
        sampled_at(mark, Place::HERE)
    }

    fn sampled_tone(file: &str, route: &str, ends: [f32; 2], profile: Option<Profile>) -> Vec<f32> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../ncf/conformance/brush-strokes/tonal/assets")
            .join(file);
        let art = Artwork::open(&path).unwrap();
        let brush = Brush {
            art: &art,
            kind: Kind::Stretch,
            profile,
            ends,
        };
        let mark = tone(&brush, &contours(route), 40., 1., None, None);
        sampled_mark(&mark.unwrap().unwrap())
    }

    /// Tone of 100 by 20 pixels.
    pub(super) fn test_tone(alpha: impl Fn(usize, usize) -> u8) -> Artwork {
        let bytes = (0..2000).map(|i| alpha(i % 100, i / 100)).collect();
        let artwork = Pixels::new([100, 20], Format::Coverage, Arc::new(bytes));
        Artwork::Tone(Tone {
            artwork: artwork.unwrap(),
        })
    }

    #[test]
    fn progressive_tone_limits_only_the_last_partial_contour() -> Result<()> {
        // Both bristles are half opaque. The upper one ends ten units
        // early, so the front cannot apply a second layer of half opacity.
        let art = test_tone(|x, y| if y < 10 && x >= 90 { 0 } else { 128 });
        let brush = Brush {
            art: &art,
            kind: Kind::Progressive,
            profile: None,
            ends: [0., 20.],
        };
        let path = contours("M20 50H120M20 140H120");
        let render = |range| -> Result<Vec<f32>> {
            let mark = tone(&brush, &path, 20., 1., range, None)?.unwrap();
            Ok(sampled_mark(&mark))
        };
        let partial = render(Some([0.10, 0.75]))?;
        let at = |x: usize, y: usize| partial[y * 200 + x];
        assert_eq!(at(32, 45), 0.);
        assert!((at(66, 45) - 128.).abs() <= 1.);
        assert!((at(56, 135) - 128.).abs() <= 1.);
        assert_eq!(at(66, 135), 0.);
        assert!((at(66, 145) - 128.).abs() <= 1.);
        assert_eq!(at(73, 145), 0.);
        assert_eq!(render(None)?, render(Some([0., 1.]))?);
        Ok(())
    }

    #[test]
    fn a_progressive_cut_on_a_collapsed_corner_keeps_only_the_visible_side() -> Result<()> {
        // The opaque middle collapses to a single corner column. Only
        // a window spanning the corner can see that column turn.
        let art = test_tone(|x, _| {
            if (38..62).contains(&x) || x >= 92 {
                255
            } else {
                0
            }
        });
        let brush = Brush {
            art: &art,
            kind: Kind::Progressive,
            profile: None,
            ends: [25., 25.],
        };
        let path = contours("M60 100H100V140");
        let corner = |window| -> Result<f32> {
            let mark = tone(&brush, &path, 40., 1., Some(window), None)?.unwrap();
            Ok(sampled_mark(&mark)[92 * 200 + 108])
        };
        assert_eq!(corner([0., 0.5])?, 0.);
        assert_eq!(corner([0.5, 1.])?, 0.);
        assert_eq!(corner([0., 1.])?, 255.);
        Ok(())
    }

    #[test]
    fn a_progressive_png_cannot_leak_a_later_pass_into_a_gap() -> Result<()> {
        let art = test_tone(|_, y| if (7..13).contains(&y) { 0 } else { 255 });
        let brush = Brush {
            art: &art,
            kind: Kind::Progressive,
            profile: None,
            ends: [0.; 2],
        };
        let path = contours("M20 100H180V20H100V180");
        let render = |end| -> Result<Vec<f32>> {
            let mark = tone(&brush, &path, 40., 1., Some([0., end]), None)?.unwrap();
            Ok(sampled_mark(&mark))
        };
        let first = render(0.30)?;
        let both = render(1.)?;
        assert_eq!(first[100 * 200 + 112], 0.);
        assert_eq!(first[88 * 200 + 112], 255.);
        assert_eq!(both[100 * 200 + 112], 255.);
        Ok(())
    }

    #[test]
    fn a_margin_cannot_override_the_tone_at_a_crossing() -> Result<()> {
        // Original CC0 test strip. Only the last row of the first half
        // inks. The other half is transparent, including at a crossing.
        let directory = tempfile::tempdir()?;
        let file = directory.path().join("margin.png");
        let mut encoder = png::Encoder::new(fs::File::create(&file)?, 2, 40);
        encoder.set_color(png::ColorType::Rgba);
        let mut rgba = [0; 2 * 40 * 4];
        rgba[39 * 8 + 3] = 160;
        encoder.write_header()?.write_image_data(&rgba)?;
        let art = Artwork::open(&file)?;
        let brush = Brush {
            art: &art,
            kind: Kind::Stretch,
            profile: None,
            ends: [0., 0.],
        };
        let route = contours("M20 100H180M60 20V180");
        let mark = tone(&brush, &route, 40., 1., None, None)?.unwrap();
        let alpha = sampled_mark(&mark);
        // Both lie before the middle of the first half. Past it, the ink starts
        // to fade into the second.
        for x in [30, 55] {
            assert!((alpha[119 * 200 + x] - 160.).abs() <= 1.);
            assert_eq!(alpha[120 * 200 + x], 0.);
            assert_eq!(alpha[121 * 200 + x], 0.);
        }
        Ok(())
    }

    #[test]
    fn closed_lap_leaves_no_gap_across_the_open_ends() {
        let ink = artwork(100., 20., BOX);
        for i in 0..8 {
            let y = 100. + f64::from(i) / 8.;
            let route = format!("M135 {y}A35 35 0 0 1 65 {y}A35 35 0 0 1 135 {y}Z");
            let shape = fitted(&ink, Kind::Stretch, &route, 40.);
            let opaque = sampled(shape, Place::HERE);
            let tone = sampled_tone("full.png", &route, [0., 0.], None);
            for y in 97..104 {
                for x in 120..150 {
                    for pixels in [&opaque, &tone] {
                        assert!(pixels[y * 200 + x] >= 254., "offset {i}/8 ({x},{y})");
                    }
                }
            }
        }
    }

    #[test]
    fn tonal_slices_keep_the_tail_when_the_middle_collapses() {
        // The four quarters of steps.png have alpha 255, 192, 128 and 64.
        // The first and last quarters each need 50 units at this width.
        for end in [100, 120, 140] {
            let alpha = sampled_tone("steps.png", &format!("M20 40H{end}"), [25., 25.], None);
            let at = |x: usize| alpha[40 * 200 + x];
            assert_eq!(at(40), 255.);
            assert_eq!(at(end - 30), 64., "tail at x2={end}");
            if end == 140 {
                assert_eq!(at(75), 192.);
                assert_eq!(at(85), 128.);
            }
        }
    }

    #[test]
    fn tonal_profile_steps_keep_both_widths() {
        // A step at x = 120 changes the width immediately. A ramp between
        // mesh columns would cut away the outer rows of the wide half.
        for (left, right) in [(1., 0.25), (0.25, 1.)] {
            let profile = Profile {
                stops: vec![[0., left], [0.5, left], [0.5, right], [1., right]],
            };
            let alpha = sampled_tone("full.png", "M20 40H220", [0., 0.], Some(profile));
            for (x, width) in [(80, left), (115, left), (125, right), (160, right)] {
                assert_eq!(
                    alpha[55 * 200 + x],
                    if width == 1. { 255. } else { 0. },
                    "x={x}"
                );
            }
        }
    }
}
