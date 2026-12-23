//! Brushed strokes: artwork laid along each piece of contour a stroke keeps.
//!
//! Stretch refits each piece by default. Progressive reveal and scatter
//! select ink or copies along the original contour before overlap.
mod artwork;
mod contour;
mod distance;
mod fit;
mod ink;
mod layout;
#[path = "../../../../../ncf/shared/scatter.rs"]
pub(in crate::render) mod placement;
mod polygons;
mod profile;
#[path = "../../../../../ncf/shared/progressive.rs"]
mod progressive;
mod stretch;
mod strips;

pub(super) use artwork::Artwork;
pub(super) use fit::Pieces;
pub(crate) use layout::BrushLayouts;
pub(super) use polygons::POINTS;
pub(super) use profile::unbrushed;

use super::{Element, child, moment::Moment, outline::Region, place};
use anyhow::{Context, Result, bail, ensure};
use artwork::Art;
use fit::{FitSpace, stretch_contours};
use nothing_format::ncf::UnqualifiedAttributes;
use nothing_picture::{Mark, Piece, Place, Ribbon};
use placement::{Overlap, Pattern, Placement, Variation};
use polygons::{Budget, polygon_points};
use profile::{Profile, profile};
use skia_safe::{IRect, Matrix, Path, PathBuilder, Point, Rect, RoundOut};
use stretch::stretch;

/// Most copies one scattered piece may place.
const COPIES: usize = 65_536;
/// Most pixels a scattered mark of tonal artwork may cover.
const SCATTER_PIXELS: usize = 16_777_216;
/// Most times the copies of a scattered mark may cover a pixel, over all
/// pixels.
const SCATTER_VISITS: u64 = 67_108_864;

enum Kind {
    /// One copy of the artwork spans each piece.
    Stretch,
    /// Fit one strip to the original contour and reveal part of it.
    Progressive,
    /// Place whole copies at fixed distances from each authored subpath's start.
    Scatter {
        spacing: f64,
        phase: f64,
        orient: bool,
        overlap: Overlap,
        variation: Variation,
    },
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
        matches!(self.kind, Kind::Scatter { .. })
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
        "scatter" => {
            ensure!(
                node.has_unqualified_attribute("spacing"),
                "{}",
                ctx.error(node, "a scatter brush needs spacing")
            );
            // Keep both distances at sample precision until placement
            // reduces the phase. Narrowing a long-running offset to f32
            // here can shift a copy by half a period or more.
            let spacing = ctx.sample.scalar(node, "spacing", None)?;
            ensure!(
                spacing > 0.,
                "{}",
                ctx.error(node, "brush spacing must be positive")
            );
            let orient = match ctx.string(node, "orient", "none")?.as_str() {
                "auto" => true,
                "none" => false,
                other => bail!(
                    "{}",
                    ctx.error(node, format!("unknown brush orient {other}"))
                ),
            };
            let phase = ctx.sample.scalar(node, "phase", Some(0.))?;
            let raw = ctx.sample.optional_string(node, "overlap")?;
            let overlap = Overlap::parse(raw.as_deref()).with_context(|| {
                ctx.error(
                    node,
                    format!(
                        "unknown brush overlap {:?}",
                        raw.as_deref().unwrap_or_default()
                    ),
                )
            })?;
            let seed = ctx.sample.optional_string(node, "seed")?;
            let size = ctx.sample.scalar(node, "size-variation", Some(0.))?;
            let angle = ctx.sample.scalar(node, "angle-variation", Some(0.))?;
            let variation = Variation::new(seed.as_deref(), size, angle)
                .map_err(|message| ctx.error(node, message))?;
            Kind::Scatter {
                spacing,
                phase,
                orient,
                overlap,
                variation,
            }
        }
        other => bail!(
            "{}",
            ctx.error(node, format!("unknown brush type {other:?}"))
        ),
    };
    let profile = profile(ctx, stroke)?;
    // A sampled copy scale is independent of the stretch profile.
    ensure!(
        !matches!(kind, Kind::Scatter { .. }) || profile.is_none(),
        "{}",
        ctx.error(stroke, "a width profile needs a stretch brush")
    );
    // Scattered copies are not stretched, so slices have no effect there.
    let ends = match kind {
        Kind::Stretch | Kind::Progressive => slice(ctx, node, art.size())?,
        Kind::Scatter { .. } => [0.; 2],
    };
    Ok(Some(Brush {
        art,
        kind,
        profile,
        ends,
    }))
}

/// Refit takes trimmed pieces. Progressive and scatter take the original
/// path with an optional trim interval. For tonal artwork the result is
/// the footprint, the region where the tone may lay paint.
pub(super) fn coverage<'p>(
    brush: &Brush<'_>,
    pieces: impl Into<Pieces<'p>>,
    width: f32,
    pixel: f32,
    window: Option<[f64; 2]>,
) -> Result<Path> {
    let space = FitSpace::new(pieces.into(), width, pixel)?;
    coverage_in(brush, &space, window, &mut Budget::default(), None)
}

/// What tonal artwork needs besides the footprint.
#[derive(Default)]
struct Laid {
    /// The columns along each contour, and the reveal that limits the end of
    /// its artwork.
    pieces: Vec<(Piece, Option<progressive::Window>)>,
    copies: Vec<Place>,
}

fn coverage_in(
    brush: &Brush<'_>,
    space: &FitSpace,
    window: Option<[f64; 2]>,
    budget: &mut Budget,
    mut tone: Option<&mut Laid>,
) -> Result<Path> {
    let width = space.width;
    let footprint;
    let art = match brush.art {
        Artwork::Ink(art) => art,
        Artwork::Tone(tone) => {
            footprint = tone.footprint();
            &footprint
        }
    };
    let mut out = PathBuilder::new();
    let outline = art.outline()?;
    if width <= 0. || outline.is_empty() {
        return Ok(out.detach());
    }
    match brush.kind {
        Kind::Stretch | Kind::Progressive => {
            let tonal = matches!(brush.art, Artwork::Tone(_));
            stretch_contours(brush, space, window, |contour, fit| {
                let ends_early = fit.visible[1] < fit.length && brush.ends[1] > 0.;
                let limit = fit.reveal.filter(|_| ends_early);
                let piece = stretch(&mut out, art, &outline, &contour, &fit, budget, tonal)?;
                if let (Some(laid), Some(piece)) = (tone.as_deref_mut(), piece) {
                    laid.pieces.push((piece, limit));
                }
                Ok(())
            })?;
        }
        Kind::Scatter {
            spacing,
            phase,
            orient,
            variation,
            ..
        } => {
            let Pieces::Scatter(path) = space.pieces else {
                bail!("scatter requires a sampled path");
            };
            let contours = distance::Route::measure(path, budget)?;
            let total: f64 = contours.iter().map(|route| route.length).sum();
            ensure!(total.is_finite(), "nonfinite measured path length");
            let [start, end] = window.unwrap_or([0., 1.]);
            let mut offset = 0.;
            // Number the original nonempty subpaths before trim. A hidden
            // first subpath still contributes to every later copy's ID.
            for (subpath, contour) in contours.iter().enumerate() {
                let length = contour.length;
                let from = offset;
                offset += length;
                let interval = if [start, end] == [0., 1.] {
                    [0., length]
                } else if contours.len() == 1 {
                    // A single closed contour may cross the seam.
                    [start * length, end * length]
                } else {
                    let Some(bounds) =
                        placement::interval([start, end], [from, offset], total, spacing)
                    else {
                        continue;
                    };
                    bounds
                };
                let placements = placement::placements(
                    length,
                    interval,
                    contour.closed,
                    Pattern {
                        spacing,
                        phase,
                        variation,
                    },
                    subpath,
                    COPIES,
                )
                .map_err(anyhow::Error::msg)?;
                if !placements.is_empty() {
                    scatter(
                        (&mut out, tone.as_deref_mut().map(|laid| &mut laid.copies)),
                        art,
                        &outline,
                        contour,
                        space,
                        (&placements, orient, variation.max_scale()),
                        budget,
                    )?;
                }
            }
        }
    }
    let footprint = space.local(out.detach());
    ensure!(
        footprint.is_finite(),
        "brushed stroke exceeds native coordinates"
    );
    Ok(footprint)
}

/// A brushed mark of tonal artwork, and the region that no part of it leaves.
pub(super) struct ToneMark {
    pub(super) footprint: Region,
    pub(super) mark: Mark,
}

impl ToneMark {
    fn new(footprint: Region, pixel: f32, tone: nothing_picture::Tone) -> Self {
        let mark = Mark {
            footprint: footprint.outline(),
            pixel,
            tone,
        };
        Self { footprint, mark }
    }

    /// Refuse scattered copies that a painter would sample too often.
    /// `visible` is the part of the picture that can show, in pixels.
    pub(super) fn check_copies(&self, to_pixels: &Matrix, visible: IRect) -> Result<()> {
        let nothing_picture::Tone::Scattered {
            artwork, copies, ..
        } = &self.mark.tone
        else {
            return Ok(());
        };
        let covered = |rect| to_pixels.map_rect(rect).0.round_out();
        let footprint = self.footprint.path.compute_tight_bounds();
        let Some(area) = IRect::intersect(&covered(footprint), &visible) else {
            return Ok(());
        };
        ensure!(
            (area.width() as usize).saturating_mul(area.height() as usize) <= SCATTER_PIXELS,
            "a scatter mask needs too many pixels"
        );
        let [width, height] = artwork.size().map(|side| side as f32);
        let mut visits = 0;
        for copy in copies {
            let placed = *to_pixels * place::as_matrix(copy);
            let covered: IRect = placed.map_rect(Rect::from_wh(width, height)).0.round_out();
            if let Some(covered) = IRect::intersect(&covered, &area)
                && placed.invert().is_some()
            {
                visits += covered.width() as u64 * covered.height() as u64;
                ensure!(
                    visits <= SCATTER_VISITS,
                    "scattered artwork needs too many samples"
                );
            }
        }
        Ok(())
    }
}

/// The mark of a brushed stroke whose artwork is tone, or nothing for ink.
/// `pixel` is the length of one device pixel in local units.
pub(super) fn tone<'p>(
    brush: &Brush<'_>,
    pieces: impl Into<Pieces<'p>>,
    width: f32,
    pixel: f32,
    window: Option<[f64; 2]>,
    layouts: Option<&BrushLayouts>,
) -> Result<Option<ToneMark>> {
    let Artwork::Tone(tone) = brush.art else {
        return Ok(None);
    };
    let space = FitSpace::new(pieces.into(), width, pixel)?;
    // Refit trims are already part of the path. Progressive windows and
    // scattered placements have inputs of their own.
    if let (Kind::Stretch, None, Some(layouts)) = (&brush.kind, window, layouts) {
        let (footprint, strips) = layouts.fit(brush, &space, pixel)?;
        let artwork = tone.artwork.clone();
        let tone = nothing_picture::Tone::Bent(vec![Ribbon { artwork, strips }]);
        return Ok(Some(ToneMark::new(footprint, pixel, tone)));
    }
    let mut budget = Budget::default();
    let mut laid = Laid::default();
    let footprint = coverage_in(brush, &space, window, &mut budget, Some(&mut laid))?;
    let tone = if let Kind::Scatter { overlap, .. } = brush.kind {
        nothing_picture::Tone::Scattered {
            artwork: tone.artwork.clone(),
            copies: laid.copies,
            overlap: match overlap {
                Overlap::Accumulate => nothing_picture::Overlap::Accumulate,
                Overlap::Max => nothing_picture::Overlap::Strongest,
            },
        }
    } else {
        let ribbons = strips::ribbons(tone, space.unit, laid.pieces);
        if !footprint.is_empty() {
            for ribbon in &ribbons {
                strips::check(&ribbon.strips, pixel, &mut budget)?;
            }
        }
        nothing_picture::Tone::Bent(ribbons)
    };
    Ok(Some(ToneMark::new(footprint.into(), pixel, tone)))
}

/// Scale the whole copy to the stroke width. Its tangent comes from the
/// authored contour even when the trim ends in the middle of a turn.
fn scatter(
    (out, mut copies): (&mut PathBuilder, Option<&mut Vec<Place>>),
    art: &Art,
    outline: &Path,
    contour: &distance::Route,
    space: &FitSpace,
    (placements, orient, max_scale): (&[Placement], bool, f64),
    budget: &mut Budget,
) -> Result<()> {
    let [art_width, art_height] = art.size;
    let scale = space.width / art_height;
    // Flatten once, at the largest allowed scale. Removing a larger copy
    // by trim must not change the surviving copies' curve approximations.
    let stride = space.scatter_step / (scale * max_scale as f32);
    let points = polygon_points(outline, stride, false);
    budget.spend(placements.len() as f64 * points, 0.)?;
    let polygons = art.polygons(outline, stride, false);
    for placed in placements {
        let (at, angle) = contour.frame(placed.distance);
        let mut matrix = Matrix::translate(at);
        if orient {
            matrix.pre_rotate(angle, None);
        }
        if placed.rotation != 0. {
            matrix.pre_rotate(placed.rotation as f32, None);
        }
        let copy_scale = scale * placed.scale as f32;
        matrix.pre_scale((copy_scale, copy_scale), None);
        matrix.pre_translate((-art_width / 2., -art_height / 2.));
        if let Some(copies) = &mut copies {
            copies.push(place::as_data(&matrix));
        }
        for polygon in &polygons {
            let mut placed = vec![Point::default(); polygon.len()];
            matrix.map_points(&mut placed, polygon);
            out.add_polygon(&placed, true);
        }
    }
    Ok(())
}

#[cfg(test)]
mod cases;

/// Strokes for the tests of whoever paints them.
#[cfg(test)]
pub(in crate::render) mod samples {
    use super::{artwork::Tone, *};
    use nothing_picture::{Format, Pixels};
    use std::sync::Arc;

    /// Coverage of 100 by 20 pixels.
    pub(in crate::render) fn coverage(alpha: impl Fn(usize, usize) -> u8) -> Pixels {
        let bytes = (0..2000).map(|i| alpha(i % 100, i / 100)).collect();
        Pixels::new([100, 20], Format::Coverage, Arc::new(bytes)).unwrap()
    }

    /// Artwork that is stretched along a route.
    pub(in crate::render) struct Stroke<'a> {
        pub(in crate::render) artwork: &'a Pixels,
        pub(in crate::render) route: &'a str,
        pub(in crate::render) width: f32,
        /// The length of one pixel.
        pub(in crate::render) pixel: f32,
        /// How much of the artwork keeps its proportions at either end.
        pub(in crate::render) ends: [f32; 2],
        /// How far a reveal has come along the route.
        pub(in crate::render) reveal: Option<[f64; 2]>,
    }

    impl<'a> Stroke<'a> {
        pub(in crate::render) fn new(artwork: &'a Pixels, route: &'a str, width: f32) -> Self {
            Self {
                artwork,
                route,
                width,
                pixel: 1.,
                ends: [0.; 2],
                reveal: None,
            }
        }

        pub(in crate::render) fn mark(&self, layouts: Option<&BrushLayouts>) -> Mark {
            let art = Artwork::Tone(Tone {
                artwork: self.artwork.clone(),
            });
            let brush = Brush {
                art: &art,
                kind: match self.reveal {
                    Some(_) => Kind::Progressive,
                    None => Kind::Stretch,
                },
                profile: None,
                ends: self.ends,
            };
            let route = Path::from_svg(self.route).unwrap();
            tone(&brush, &route, self.width, self.pixel, self.reveal, layouts)
                .unwrap()
                .unwrap()
                .mark
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{artwork::Tone, *};
    use crate::render::skia;
    use nothing_format::ncf::curve::{curve, ellipse};
    use skia_safe::Paint;
    use std::{fs, path::Path as FilePath};

    pub(super) fn artwork(width: f32, height: f32, body: &str) -> Art {
        Art::parse(&format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}">{body}</svg>"#
        ))
        .unwrap()
    }

    pub(super) fn fitted(art: &Art, kind: Kind, pieces: &str, width: f32) -> Path {
        profiled(art, kind, pieces, width, None)
    }

    pub(super) fn profiled(
        art: &Art,
        kind: Kind,
        pieces: &str,
        width: f32,
        stops: Option<&[[f32; 2]]>,
    ) -> Path {
        brushed(art, kind, pieces, width, stops, [0., 0.])
    }

    pub(super) fn brushed(
        art: &Art,
        kind: Kind,
        pieces: &str,
        width: f32,
        stops: Option<&[[f32; 2]]>,
        ends: [f32; 2],
    ) -> Path {
        let art = Artwork::Ink(art.clone());
        let profile = stops.map(|stops| Profile {
            stops: stops.to_vec(),
        });
        let brush = Brush {
            art: &art,
            kind,
            profile,
            ends,
        };
        if brush.scatters() {
            coverage(&brush, &curve(pieces).unwrap(), width, 1., None).unwrap()
        } else {
            coverage(&brush, &Path::from_svg(pieces).unwrap(), width, 1., None).unwrap()
        }
    }

    /// A full-height head 10 long, a rail 4 high and a tail 12 high.
    pub(super) const ENDS: &str = r#"<path d="M0 0H10V8H90V4H100V16H90V12H10V20H0Z"/>"#;

    pub(super) fn covers(path: &Path, x: f32, y: f32) -> bool {
        path.contains((x, y))
    }

    pub(super) const BOX: &str = r#"<path d="M0 0H100V20H0Z"/>"#;

    /// Coverage at one sample per unit, averaged from `scale` squared samples.
    pub(super) fn sampled(scale: i32, draw: &dyn Fn(&skia_safe::Canvas)) -> Vec<f32> {
        let size = 200 * scale;
        let mut surface = skia_safe::surfaces::raster_n32_premul((size, size)).unwrap();
        surface.canvas().scale((scale as f32, scale as f32));
        draw(surface.canvas());
        let info = skia_safe::ImageInfo::new_n32_premul((size, size), None);
        let mut pixels = vec![0u8; (size * size * 4) as usize];
        assert!(surface.read_pixels(&info, &mut pixels, (size * 4) as usize, (0, 0)));
        let mut out = vec![0f32; 200 * 200];
        for y in 0..size {
            for x in 0..size {
                out[((y / scale) * 200 + x / scale) as usize] +=
                    f32::from(pixels[((y * size + x) * 4 + 3) as usize]);
            }
        }
        out.iter().map(|sum| sum / (scale * scale) as f32).collect()
    }

    /// Lay black ink through a mark.
    fn lay(canvas: &skia_safe::Canvas, mark: &ToneMark) {
        let black = nothing_picture::Color {
            red: 0.,
            green: 0.,
            blue: 0.,
            alpha: 1.,
        };
        let ink = nothing_picture::Ink {
            fill: nothing_picture::Fill::Color(black),
            blend: nothing_picture::Blend::Normal,
        };
        let mut items = nothing_picture::Items::default();
        let drawing = nothing_picture::Drawing {
            shape: nothing_picture::Shape::Mark(mark.mark.clone()),
            inks: vec![ink],
        };
        items.push(Place::HERE, nothing_picture::Kind::Drawing(drawing));
        let picture = nothing_picture::Picture::of([200; 2], items);
        skia::paint(canvas, &Default::default(), None, &picture).unwrap();
    }

    fn sampled_mark(mark: &ToneMark) -> Vec<f32> {
        sampled(1, &|canvas| lay(canvas, mark))
    }

    fn sampled_tone(file: &str, route: &str, ends: [f32; 2], profile: Option<Profile>) -> Vec<f32> {
        let path = FilePath::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../ncf/conformance/brush-strokes/tonal/assets")
            .join(file);
        let art = Artwork::open(&path).unwrap();
        let brush = Brush {
            art: &art,
            kind: Kind::Stretch,
            profile,
            ends,
        };
        let path = Path::from_svg(route).unwrap();
        sampled_mark(&tone(&brush, &path, 40., 1., None, None).unwrap().unwrap())
    }

    pub(super) fn test_tone(alpha: impl Fn(usize, usize) -> u8) -> Artwork {
        Artwork::Tone(Tone {
            artwork: samples::coverage(alpha),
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
        let path = Path::from_svg("M20 50H120M20 140H120").unwrap();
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
        let path = Path::from_svg("M60 100H100V140").unwrap();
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
        let path = Path::from_svg("M20 100H180V20H100V180").unwrap();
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
    fn scattered_tones_keep_their_facing_and_spacing_at_device_scale() -> Result<()> {
        // Only the corner is selected. It faces the outgoing vertical
        // tangent, so the four bands of steps.png run top to bottom.
        let file = FilePath::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../ncf/conformance/brush-strokes/tonal/assets/steps.png");
        let art = Artwork::open(&file)?;
        let at = |scale: f32| -> Result<Vec<f32>> {
            let pixel = 1. / scale;
            let path = kurbo::Affine::scale(f64::from(pixel)) * curve("M40 100H100V160").unwrap();
            let brush = Brush {
                art: &art,
                kind: Kind::Scatter {
                    variation: Variation::default(),
                    overlap: Overlap::Accumulate,
                    spacing: 60. / f64::from(scale),
                    phase: 0.,
                    orient: true,
                },
                profile: None,
                ends: [0.; 2],
            };
            let mark = tone(&brush, &path, 20. * pixel, pixel, Some([0.25, 0.5]), None)?.unwrap();
            Ok(sampled(1, &|canvas| {
                canvas.translate((5., 2.));
                canvas.scale((scale, scale));
                lay(canvas, &mark);
            }))
        };
        let native = at(1.)?;
        for (y, value) in [
            (40, 0.),
            (60, 255.),
            (90, 192.),
            (110, 128.),
            (135, 64.),
            (160, 0.),
        ] {
            assert_eq!(native[y * 200 + 105], value);
        }
        assert_eq!(native[102 * 200 + 45], 0.);
        assert_eq!(native, at(128.)?);
        Ok(())
    }

    #[test]
    fn coincident_opaque_copies_do_not_darken_a_partial_pixel() -> Result<()> {
        let file = FilePath::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../ncf/conformance/brush-strokes/tonal/assets/full.png");
        let art = Artwork::open(&file)?;
        let route = curve("M40.5 40H60M40.5 40H60").unwrap();
        for overlap in [Overlap::Max, Overlap::Accumulate] {
            let brush = Brush {
                art: &art,
                kind: Kind::Scatter {
                    variation: Variation::default(),
                    overlap,
                    spacing: 40.,
                    phase: 0.,
                    orient: false,
                },
                profile: None,
                ends: [0.; 2],
            };
            let mark = tone(&brush, &route, 20., 1., None, None)?.unwrap();
            let alpha = sampled_mark(&mark);
            // Half of this pixel belongs to both copies. The other half
            // belongs to neither. Combining averages would give 75%.
            assert_eq!(alpha[40 * 200 + 30], 128.);
            assert_eq!(alpha[40 * 200 + 31], 255.);
        }
        Ok(())
    }

    #[test]
    fn dense_scatter_checks_visible_work_before_sampling() -> Result<()> {
        // All 2,001 copies cover the entire 200 x 200 canvas. The mark
        // fits the mask budget but repeated visits would exceed it.
        let file = FilePath::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../ncf/conformance/brush-strokes/tonal/assets/full.png");
        let art = Artwork::open(&file)?;
        let brush = Brush {
            art: &art,
            kind: Kind::Scatter {
                variation: Variation::default(),
                overlap: Overlap::Accumulate,
                spacing: 0.01,
                phase: 0.,
                orient: false,
            },
            profile: None,
            ends: [0.; 2],
        };
        let route = curve("M90 100H110").unwrap();
        let mark = tone(&brush, &route, 240., 1., None, None)?.unwrap();
        let check = |side| mark.check_copies(&Matrix::new_identity(), IRect::from_wh(side, side));
        let error = check(200).unwrap_err();
        assert!(error.to_string().contains("too many samples"));
        // Only pixels that can show should cost visits.
        check(2)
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
        let route = Path::from_svg("M20 100H180M60 20V180").unwrap();
        let mark = tone(&brush, &route, 40., 1., None, None)?.unwrap();
        let alpha = sampled_mark(&mark);
        for x in [30, 60] {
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
            let y = 100. + i as f32 / 8.;
            let route = format!("M135 {y}A35 35 0 0 1 65 {y}A35 35 0 0 1 135 {y}Z");
            let shape = fitted(&ink, Kind::Stretch, &route, 40.);
            let opaque = sampled(1, &|canvas| {
                let mut paint = Paint::default();
                paint.set_anti_alias(true);
                canvas.draw_path(&shape, &paint);
            });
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

    #[test]
    fn scattered_copies_start_at_the_authored_contour_origin() {
        let tip = artwork(20., 10., r#"<path d="M0 0H20V10H0Z"/>"#);
        let kind = || Kind::Scatter {
            variation: Variation::default(),
            overlap: Overlap::Accumulate,
            spacing: 30.,
            phase: 0.,
            orient: false,
        };
        let mark = fitted(&tip, kind(), "M0 0H100", 10.);
        for center in [0., 30., 60., 90.] {
            assert!(covers(&mark, center + 9., 4.) && covers(&mark, center - 9., -4.));
            assert!(!covers(&mark, center + 11., 0.) && !covers(&mark, center, 6.));
        }
        assert!(!covers(&mark, 120., 0.));
        // Moving the original path moves the centers with it.
        let mark = fitted(&tip, kind(), "M50 0H130", 10.);
        assert!(covers(&mark, 50., 0.) && covers(&mark, 80., 0.) && covers(&mark, 110., 0.));
        assert!(!covers(&mark, 65., 0.) && !covers(&mark, 135., 0.));
        // A copy lands on the end of a piece when the spacing divides it.
        let mark = fitted(&tip, kind(), "M0 0H120", 20.);
        assert!(covers(&mark, 120., 9.) && covers(&mark, 139., 0.));
    }

    #[test]
    fn trim_filters_centers_without_cutting_or_reorienting_tips() {
        let tip = Artwork::Ink(artwork(20., 10., r#"<path d="M10 0H20V10H10Z"/>"#));
        let mark = |route: &str, start, end, phase| {
            let brush = Brush {
                art: &tip,
                kind: Kind::Scatter {
                    variation: Variation::default(),
                    overlap: Overlap::Accumulate,
                    spacing: 60.,
                    phase,
                    orient: true,
                },
                profile: None,
                ends: [0.; 2],
            };
            coverage(&brush, &curve(route).unwrap(), 10., 1., Some([start, end])).unwrap()
        };
        // The cut ends at the turn. The surviving copy still faces down.
        let turn = mark("M0 0H60V60", 0.2, 0.5, 0.);
        assert!(covers(&turn, 60., 8.));
        assert!(!covers(&turn, 68., 0.) && !covers(&turn, 29., 0.));
        assert!(mark("M0 0H120", 0.2, 0.4, 0.).is_empty());
        // Whole copies remain visible past the cut. Phase moves the centers.
        let shifted = mark("M0 0H120", 0.1, 0.2, 20.);
        assert!(covers(&shifted, 28., 0.));
        let backward = mark("M0 0H120", 0.25, 0.4, -20.);
        assert!(covers(&backward, 48., 0.));
        // The second contour's first center is 60 units from the original
        // start of the second contour when its zero center is outside trim.
        let compound = mark("M0 0H40M100 0H220", 0.375, 0.875, 0.);
        assert!(covers(&compound, 168., 0.) && !covers(&compound, 125., 0.));
        let lift = mark("M0 0H40M100 0H220", 0., 0.25, 0.);
        assert!(covers(&lift, 5., 0.) && !covers(&lift, 105., 0.));
        // 0.07 * 100 rounds above 7. The trim ends exactly at the lift.
        let lift = mark("M0 0H7M100 0H193", 0., 0.07, 0.);
        assert!(covers(&lift, 5., 0.) && !covers(&lift, 105., 0.));
        let seam = mark("M0 0H60V60H0Z", 0.875, 1.25, 0.);
        assert!(covers(&seam, 5., 0.) && covers(&seam, 60., 5.));
        assert!(!covers(&seam, 55., 60.) && !covers(&seam, 0., 25.));
    }

    #[test]
    fn seeded_tips_turn_after_facing_and_scale_about_the_center() {
        // Seed 1701, subpath 0, copy 0 gives +63.50 degrees and a scale
        // of 0.88 for these amounts. The forward half of a 40 x 20 box
        // points down and left when placed on a downward tangent.
        let tip = artwork(40., 20., r#"<path d="M20 0H40V20H20Z"/>"#);
        let mark = |angle, size| {
            fitted(
                &tip,
                Kind::Scatter {
                    variation: Variation::new(Some("1701"), size, angle).unwrap(),
                    overlap: Overlap::Accumulate,
                    spacing: 200.,
                    phase: 20.,
                    orient: true,
                },
                "M100 80V200",
                20.,
            )
        };
        let varied = mark(66., 0.35);
        assert!(covers(&varied, 86., 107.) && !covers(&varied, 114., 93.));
        assert!(!covers(&varied, 83., 108.5));
        assert!(covers(&mark(66., 0.), 83., 108.5));
        assert!(covers(&mark(0., 0.35), 100., 116.));
        assert!(!covers(&mark(0., 0.35), 100., 119.));
        assert!(covers(&mark(0., 0.), 100., 119.));
    }

    #[test]
    fn a_seeded_png_travels_unchanged_across_phase_and_spacing_wraps() -> Result<()> {
        let file = FilePath::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../ncf/conformance/brush-strokes/tonal/assets/steps.png");
        let art = Artwork::open(&file)?;
        // Follow copy 2 on a horizontal route. Shift the whole path back
        // so that the copy always lands at (100,100), with no neighbors.
        let at = |phase, spacing, seed| -> Result<Vec<f32>> {
            let d = phase + 2. * spacing;
            let route = curve(&format!("M{} 100h512", 100. - d)).unwrap();
            let brush = Brush {
                art: &art,
                kind: Kind::Scatter {
                    variation: Variation::new(Some(seed), 0.35, 66.).unwrap(),
                    overlap: Overlap::Accumulate,
                    spacing,
                    phase,
                    orient: false,
                },
                profile: None,
                ends: [0.; 2],
            };
            let window = [(d - 20.) / 512., (d + 20.) / 512.];
            let mark = tone(&brush, &route, 20., 1., Some(window), None)?.unwrap();
            Ok(sampled_mark(&mark))
        };
        let reference = at(0., 96., "1701")?;
        assert!(reference.iter().any(|&a| a > 0.));
        for (phase, spacing) in [
            (-1., 96.),
            (1., 96.),
            (95., 96.),
            (96., 96.),
            (97., 96.),
            (100., 99.),
            (100., 100.),
            (100., 101.),
        ] {
            assert!(
                at(phase, spacing, "1701")? == reference,
                "{phase} / {spacing}"
            );
        }
        assert!(at(0., 96., "1702")? != reference);
        Ok(())
    }

    #[test]
    fn scatter_preserves_the_remainder_of_a_long_phase() {
        let tip = artwork(20., 10., r#"<path d="M10 0H20V10H10Z"/>"#);
        let mark = fitted(
            &tip,
            Kind::Scatter {
                variation: Variation::default(),
                overlap: Overlap::Accumulate,
                spacing: 50.,
                phase: 10_000_000_025.,
                orient: false,
            },
            "M0 0H100",
            10.,
        );
        // 200 million complete periods and 25. A phase rounded to f32
        // before taking the remainder would put the first copy at 0.
        assert!(covers(&mark, 30., 0.) && covers(&mark, 80., 0.));
        assert!(!covers(&mark, 5., 0.) && !covers(&mark, 55., 0.));
    }

    #[test]
    fn oriented_copies_face_the_way_the_contour_leaves() {
        // A tip that inks only its leading half.
        let tip = artwork(20., 10., r#"<path d="M10 0H20V10H10Z"/>"#);
        let facing = |orient| {
            fitted(
                &tip,
                Kind::Scatter {
                    variation: Variation::default(),
                    overlap: Overlap::Accumulate,
                    spacing: 60.,
                    phase: 0.,
                    orient,
                },
                "M0 0H60V60",
                10.,
            )
        };
        let upright = facing(false);
        assert!(covers(&upright, 65., 0.) && !covers(&upright, 60., 8.));
        let turned = facing(true);
        assert!(covers(&turned, 5., 0.) && covers(&turned, 60., 8.) && !covers(&turned, 68., 0.));
        // The last copy sits on the end and faces the way it arrived.
        assert!(covers(&turned, 60., 68.));
    }

    #[test]
    fn scatter_selects_the_same_slot_at_a_half_circle_at_every_scale() -> Result<()> {
        // Four copies on a circle. The third center lies exactly at
        // trim.end. A chord sum shortens the circle and hides this copy.
        let path = ellipse(100., 100., 80., 80.).unwrap();
        let ink = Artwork::Ink(artwork(20., 10., r#"<path d="M10 0H20V10H10Z"/>"#));
        let gray = test_tone(|_, _| 128);
        let quarter = 40. * std::f64::consts::PI;
        let mut brush = Brush {
            art: &ink,
            kind: Kind::Scatter {
                variation: Variation::default(),
                overlap: Overlap::Accumulate,
                spacing: quarter,
                phase: 0.,
                orient: true,
            },
            profile: None,
            ends: [0.; 2],
        };
        for pixel in [1., 1. / 1.39, 1. / 128.] {
            brush.art = &ink;
            let shape = coverage(&brush, &path, 10., pixel, Some([0., 0.5]))?;
            assert!(covers(&shape, 20., 94.) && !covers(&shape, 20., 106.));
            assert!(!covers(&shape, 106., 20.));
            brush.art = &gray;
            let alpha = |range| -> Result<_> {
                let mark = tone(&brush, &path, 8., pixel, Some(range), None)?.unwrap();
                Ok(sampled_mark(&mark))
            };
            let half = alpha([0., 0.5])?;
            assert_eq!(half[100 * 200 + 20], 128.);
            assert_eq!(half[20 * 200 + 100], 0.);
            let wrap = alpha([0.85, 1.15])?;
            assert_eq!(wrap[100 * 200 + 180], 128.);
            assert_eq!(wrap[100 * 200 + 20], 0.);
            brush.kind = Kind::Scatter {
                variation: Variation::default(),
                overlap: Overlap::Accumulate,
                spacing: quarter,
                phase: quarter * 0.5,
                orient: true,
            };
            let shifted = tone(&brush, &path, 8., pixel, Some([0., 0.125]), None)?.unwrap();
            let alpha = sampled_mark(&shifted);
            assert_eq!(alpha[156 * 200 + 156], 128.);
            assert_eq!(alpha[100 * 200 + 180], 0.);
            if let Kind::Scatter { phase, .. } = &mut brush.kind {
                *phase = 0.;
            }
        }
        Ok(())
    }

    #[test]
    fn scatter_measures_curves_and_corner_headings_in_local_units() -> Result<()> {
        // A parabola with analytic arc length, a symmetric cubic with
        // speed 300(1 - 2t + 2t²), and a straight cubic with a zero tangent.
        let path =
            curve("M0 0Q50 100 100 0 M0 0C0 100 100 100 100 0H140 M0 0C0 0 0 0 0 100").unwrap();
        let routes = distance::Route::measure(&path, &mut Budget::default())?;
        let parabola = 50. * 5_f64.sqrt() + 25. * 2_f64.asinh();
        assert!((routes[0].length - parabola).abs() < 1e-7);
        assert_eq!(routes[0].frame(parabola * 0.5).0, Point::new(50., 50.));
        assert!((routes[1].length - 240.).abs() < 1e-7);
        assert_eq!(routes[1].frame(100.).0, Point::new(50., 75.));
        assert_eq!(routes[1].frame(200.).1, 0.);
        assert_eq!(routes[2].frame(0.).1, 90.);
        assert_eq!(routes[2].frame(10.).0, Point::new(0., 10.));
        let path = curve("M40 40H136.8V160").unwrap();
        let routes = distance::Route::measure(&path, &mut Budget::default())?;
        assert_eq!(routes[0].frame(96.8).1, 90.);
        assert_eq!(routes[0].frame(96.799).1, 0.);
        Ok(())
    }

    #[test]
    fn a_closed_lap_places_no_second_copy_on_its_seam() {
        let tip = artwork(20., 10., r#"<path d="M10 0H20V10H10Z"/>"#);
        let mark = fitted(
            &tip,
            Kind::Scatter {
                variation: Variation::default(),
                overlap: Overlap::Accumulate,
                spacing: 40.,
                phase: 0.,
                orient: true,
            },
            "M0 0H40V40H0Z",
            10.,
        );
        // The copy at the seam faces along the first edge only.
        assert!(covers(&mark, 5., 0.) && !covers(&mark, 2., -8.));
        assert!(covers(&mark, 40., 5.) && covers(&mark, 35., 40.) && covers(&mark, 0., 35.));
    }
}
