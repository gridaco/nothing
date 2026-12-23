//! Brushed strokes: artwork laid along each piece of contour a stroke keeps.
//!
//! Stretch refits each piece by default. Progressive reveal and scatter
//! select ink or copies along the original contour before overlap.
#[cfg(feature = "skia-gpu")]
mod affine;
mod distance;
#[cfg(feature = "skia-gpu")]
mod edges;
#[cfg(feature = "skia-gpu")]
pub(crate) mod gpu;
mod layout;
pub(crate) use layout::BrushLayouts;
#[path = "../../../../../ncf/shared/scatter.rs"]
mod placement;
#[path = "../../../../../ncf/shared/progressive.rs"]
mod progressive;

use super::{Element, child, moment::PictureContext};
use anyhow::{Context, Result, bail, ensure};
use nothing_format::ncf::UnqualifiedAttributes;
use placement::{Overlap, Pattern, Placement, Variation};
#[cfg(feature = "skia-gpu")]
use skia_safe::surfaces;
use skia_safe::{
    AlphaType, BlendMode, Canvas, Color, ColorSpace, ColorType, ContourMeasure, ContourMeasureIter,
    Data, FilterMode, IRect, Image, ImageInfo, Matrix, MipmapMode, Paint, Path, PathBuilder,
    PathFillType, PathOp, PathVerb, Point, Rect, RoundOut, SamplingOptions, TileMode,
    canvas::SaveLayerRec, images, luma_color_filter, vertices,
};
use std::{
    borrow::Cow,
    cmp::Ordering,
    f32::consts::PI,
    fmt::Write as _,
    fs,
    hash::{Hash, Hasher},
    path::Path as FilePath,
    rc::Rc,
    sync::Arc,
};

/// Longest edge a fitted outline may keep straight, in fit units (the
/// smaller of a local unit and one device pixel).
const STEP: f32 = 0.5;
/// Smallest turn, in radians, that counts as a corner of the contour.
const CORNER: f32 = 0.01;
/// Farthest, in fit units, that a fitted arc may stray from its chord.
const CHORD: f32 = 0.01;
/// Share of the half width a bend's radius may fall to before the fit
/// checks for folded artwork.
const TIGHT: f32 = 0.9;
/// Most copies one scattered piece may place.
const COPIES: usize = 65_536;
/// Most points one brushed stroke may build: fitted outline points,
/// sections, the points of every scattered copy and tonal mesh vertices.
pub(super) const POINTS: f64 = 16_777_216.;
/// Most edge/run intersections one brushed stroke may visit.
const CLIPS: f64 = 4_294_967_296.;
/// Share of a slab over which a fold that ends at once leaves the artwork.
const RAMP: f32 = 1e-3;
/// How finely a piece is measured. A curve is read as chords that stray
/// from it by at most half a unit over this.
const MEASURE: f32 = 256.;
/// How finely the artwork is read: the longer side of its box over this is
/// the longest edge a flattened curve keeps.
const READ: f32 = 1024.;
/// How finely a curve is read when the reader resolves the artwork itself:
/// the longer side of the artwork box over this is its longest chord.
const FINE: f32 = 8192.;

const SVG: &str = "http://www.w3.org/2000/svg";
/// The PNG signature. Artwork that begins with it is read as tone.
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";
/// Fewest and most rows of a tonal mesh across a piece.
const ROWS: [usize; 2] = [2, 48];
/// Fit units of stroke width per row of a tonal mesh, before the limits.
const ROW_SPAN: f32 = 6.;

/// Brush artwork: opaque ink from an SVG file, or tone from a PNG image.
#[derive(PartialEq, Eq, Hash)]
pub(super) enum Artwork {
    Ink(Art),
    Tone(Tone),
}

impl Artwork {
    /// The artwork box, its length and its height.
    fn size(&self) -> [f32; 2] {
        match self {
            Artwork::Ink(art) => art.size,
            Artwork::Tone(tone) => tone.size,
        }
    }

    /// Read the artwork a brush names. A PNG signature selects tone, and
    /// anything else is read as an SVG document.
    pub(super) fn open(path: &FilePath) -> Result<Self> {
        crate::media::probe::check_regular_file(path)?;
        let bytes =
            fs::read(path).with_context(|| format!("read brush artwork {}", path.display()))?;
        if bytes.starts_with(PNG) {
            return Tone::decode(path).map(Self::Tone);
        }
        let source =
            String::from_utf8(bytes).context("brush artwork is an SVG document or a PNG image")?;
        Art::parse(&source).map(Self::Ink)
    }
}

/// Brush artwork read as tone. The alpha of each pixel is how much of the
/// stroke's paint it lays, and its color is not read. The image's pixel
/// grid is the artwork box, one unit to a pixel.
pub(super) struct Tone {
    size: [f32; 2],
    /// One byte of alpha for each pixel, row by row.
    alpha: Arc<Vec<u8>>,
    /// The alpha as an opaque gray picture, which a mark samples.
    image: Image,
}

impl Tone {
    fn decode(path: &FilePath) -> Result<Self> {
        let raster = super::super::image::paint_image(path)
            .with_context(|| format!("decode brush artwork {}", path.display()))?;
        let [width, height] = raster.size;
        // Premultiplying leaves alpha as the file states it.
        let alpha: Vec<u8> = raster.rgba.chunks_exact(4).map(|pixel| pixel[3]).collect();
        let image = Self::gray(&alpha, [width as usize, height as usize])?;
        Ok(Self {
            size: [width as f32, height as f32],
            alpha: Arc::new(alpha),
            image,
        })
    }

    fn gray(alpha: &[u8], [width, height]: [usize; 2]) -> Result<Image> {
        let info = ImageInfo::new(
            (width as i32, height as i32),
            ColorType::Gray8,
            AlphaType::Opaque,
            ColorSpace::new_srgb(),
        );
        images::raster_from_data(&info, Data::new_copy(alpha), width).context("create brush tone")
    }

    /// The whole box as ink. Its fitted image is where the tone may lay
    /// paint, and its anti-aliased edge is the edge of the mark.
    fn footprint(&self) -> Art {
        let [width, height] = self.size;
        Art {
            size: self.size,
            data: format!("M0 0H{width}V{height}H0Z"),
            reversed: vec![false],
        }
    }
}

impl PartialEq for Tone {
    fn eq(&self, other: &Self) -> bool {
        self.size == other.size && self.alpha == other.alpha
    }
}

impl Eq for Tone {}

impl Hash for Tone {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.size.map(f32::to_bits).hash(state);
        self.alpha.hash(state);
    }
}

/// Brush artwork read as geometry. Its length runs along +x from zero and
/// its height is centered on `size[1] / 2`. The stroke's paint stack
/// supplies color.
///
/// Scene files cross threads, so the artwork keeps resolved path data and
/// builds its outline when a frame needs it.
#[derive(Clone)]
pub(super) struct Art {
    size: [f32; 2],
    /// Contours of the ink that do not cross, clipped to the artwork box.
    data: String,
    /// Contours to traverse backwards, so that every inked region winds the
    /// same way and overlapping copies add up.
    reversed: Vec<bool>,
}

/// SVG presentation that a path takes from itself or its groups.
#[derive(Clone, Copy)]
struct Presentation {
    filled: bool,
    stroked: bool,
    rule: PathFillType,
}

impl Art {
    fn parse(source: &str) -> Result<Self> {
        let doc = roxmltree::Document::parse(source)
            .context("brush artwork must be well-formed XML without a document type")?;
        ensure!(
            !doc.descendants().any(|node| node.is_pi()),
            "brush artwork cannot carry a processing instruction"
        );
        let root = doc.root_element();
        ensure!(
            root.has_tag_name((SVG, "svg")),
            "brush artwork is an SVG document"
        );
        let dimension = |key| -> Result<f32> {
            root.unqualified_attribute(key)
                .with_context(|| format!("brush artwork needs an explicit {key}"))?
                .trim()
                .parse()
                .ok()
                .filter(|value: &f32| value.is_finite() && *value > 0.)
                .with_context(|| format!("brush artwork {key} must be a positive number"))
        };
        let size = [dimension("width")?, dimension("height")?];
        if let Some(view) = root.unqualified_attribute("viewBox") {
            let numbers = view
                .split(|c: char| c == ',' || c.is_ascii_whitespace())
                .filter(|part| !part.is_empty())
                .map(str::parse::<f32>)
                .collect::<Result<Vec<_>, _>>()
                .context("invalid brush artwork viewBox")?;
            ensure!(
                numbers == [0., 0., size[0], size[1]],
                "brush artwork viewBox must be 0 0 width height"
            );
        }
        let mut fills = Vec::new();
        let presentation = Presentation {
            filled: true,
            stroked: false,
            rule: PathFillType::Winding,
        };
        read_ink(root, presentation, &mut fills)?;
        let Some(ink) = joined(&fills, size) else {
            // Skia gave up. The reader resolves the same ink as polygons,
            // which already wind the way the fit needs.
            let rings = resolve(&fills, size);
            return Ok(Self {
                size,
                data: written(&rings),
                reversed: vec![false; rings.len()],
            });
        };
        // The resolved contours do not cross. One that lies inside an odd
        // number of the others bounds a hole.
        let contours = polygons(&ink, size[0].max(size[1]) / READ, true);
        let reversed = contours
            .iter()
            .enumerate()
            .map(|(index, contour)| {
                if contour.len() < 3 {
                    return false;
                }
                let probe = Point::new(
                    (contour[0].x + contour[1].x) / 2.,
                    (contour[0].y + contour[1].y) / 2.,
                );
                let depth = contours
                    .iter()
                    .enumerate()
                    .filter(|(other, polygon)| *other != index && contains(polygon, probe))
                    .count();
                (area(contour) > 0.) != (depth % 2 == 0)
            })
            .collect();
        Ok(Self {
            size,
            data: if ink.is_empty() {
                String::new()
            } else {
                ink.to_svg()
            },
            reversed,
        })
    }

    fn outline(&self) -> Result<Path> {
        if self.data.is_empty() {
            return Ok(Path::new());
        }
        super::super::path::parse_geometry(&self.data)
    }

    /// Closed polygons of the ink. Inked regions run clockwise on a y-down
    /// canvas and holes run the other way.
    fn polygons(&self, outline: &Path, stride: f32, split_lines: bool) -> Vec<Vec<Point>> {
        let mut polygons = polygons(outline, stride, split_lines);
        for (polygon, reversed) in polygons.iter_mut().zip(&self.reversed) {
            if *reversed {
                polygon.reverse();
            }
        }
        polygons.retain(|polygon| polygon.len() >= 3);
        polygons
    }
}

/// Collect the filled paths under an artwork element, each with its fill
/// rule.
///
/// A brush reads where the artwork is filled. Anything that would move,
/// hide or shade that ink is reported.
fn read_ink(
    root: roxmltree::Node<'_, '_>,
    defaults: Presentation,
    fills: &mut Vec<Path>,
) -> Result<()> {
    // Keep one child iterator and inherited style per open element. SVG
    // groups may nest to any depth, independent of the thread's stack.
    let mut stack = vec![(root, root.children(), read_presentation(root, defaults)?)];
    while let Some((node, children, style)) = stack.last_mut() {
        let Some(child) = children.find(roxmltree::Node::is_element) else {
            if node.has_tag_name("path") {
                read_path(*node, *style, fills)?;
            }
            stack.pop();
            continue;
        };
        let name = child.tag_name().name();
        let known = child.tag_name().namespace() == Some(SVG);
        match name {
            "title" | "desc" | "metadata" if known => (),
            "g" | "path" if known && !node.has_tag_name("path") => {
                let inherited = read_presentation(child, *style)?;
                stack.push((child, child.children(), inherited));
            }
            _ => bail!("unsupported brush artwork element <{name}>"),
        }
    }
    Ok(())
}

fn read_presentation(
    node: roxmltree::Node<'_, '_>,
    mut presentation: Presentation,
) -> Result<Presentation> {
    let tag = node.tag_name().name();
    for name in [
        "transform",
        "style",
        "clip-path",
        "mask",
        "filter",
        "display",
        "visibility",
    ] {
        ensure!(
            !node.has_unqualified_attribute(name),
            "brush artwork cannot use {name} on <{tag}>"
        );
    }
    for name in ["opacity", "fill-opacity"] {
        ensure!(
            node.unqualified_attribute(name)
                .is_none_or(|value| value.trim().parse::<f32>().is_ok_and(|value| value >= 1.)),
            "brush artwork needs opaque ink, found {name} on <{tag}>"
        );
    }
    if let Some(fill) = node.unqualified_attribute("fill").map(str::trim) {
        ensure!(
            !fill.starts_with("url("),
            "brush artwork cannot fill with a paint server"
        );
        presentation.filled = fill != "none";
    }
    if let Some(stroke) = node.unqualified_attribute("stroke").map(str::trim) {
        presentation.stroked = stroke != "none";
    }
    match node.unqualified_attribute("fill-rule").map(str::trim) {
        None => (),
        Some("nonzero") => presentation.rule = PathFillType::Winding,
        Some("evenodd") => presentation.rule = PathFillType::EvenOdd,
        Some(other) => bail!("unknown brush artwork fill-rule {other}"),
    }
    Ok(presentation)
}

fn read_path(
    node: roxmltree::Node<'_, '_>,
    presentation: Presentation,
    fills: &mut Vec<Path>,
) -> Result<()> {
    ensure!(
        !presentation.stroked,
        "brush artwork is read from fills, found a stroked path"
    );
    if !presentation.filled {
        return Ok(());
    }
    let outline = super::super::path::parse_geometry(
        node.unqualified_attribute("d")
            .context("brush artwork path needs d")?,
    )
    .context("brush artwork path")?
    .with_fill_type(presentation.rule);
    fills.push(outline);
    Ok(())
}

/// The union of the fills inside the artwork box, as Skia resolves it.
///
/// Skia keeps curves as curves, so it is asked first. It gives up on some
/// outlines: one that meets the box, or lies inside another, and runs for
/// more than a thousand segments without a crossing is one of them.
fn joined(fills: &[Path], size: [f32; 2]) -> Option<Path> {
    let mut ink: Option<Path> = None;
    for fill in fills {
        ink = Some(match ink {
            Some(ink) => ink.op(fill, PathOp::Union)?,
            None => fill.simplify()?,
        });
    }
    match ink {
        Some(ink) => ink.op(
            &Path::rect(Rect::from_wh(size[0], size[1]), None),
            PathOp::Intersect,
        ),
        None => Some(Path::new()),
    }
}

/// One line of an outline, from its lesser x to its greater.
struct Edge {
    from: [f64; 2],
    to: [f64; 2],
    /// The fill this line bounds. The artwork box follows the fills.
    fill: usize,
    /// What crossing the line toward greater y adds to the fill's winding.
    wind: i32,
}

impl Edge {
    /// A line that runs along a cut bounds no slab, so it is left out.
    fn new(a: [f64; 2], b: [f64; 2], fill: usize) -> Option<Self> {
        let (from, to, wind) = match a[0].partial_cmp(&b[0])? {
            Ordering::Less => (a, b, 1),
            Ordering::Greater => (b, a, -1),
            Ordering::Equal => return None,
        };
        Some(Self {
            from,
            to,
            fill,
            wind,
        })
    }

    /// The line's y at an x. Its ends are returned as written, so that two
    /// lines that share an end agree there.
    fn at(&self, x: f64) -> f64 {
        if x <= self.from[0] {
            self.from[1]
        } else if x >= self.to[0] {
            self.to[1]
        } else {
            self.from[1]
                + (self.to[1] - self.from[1]) * (x - self.from[0]) / (self.to[0] - self.from[0])
        }
    }
}

/// The ink of the fills inside the artwork box, as closed polygons that do
/// not cross. Inked regions run clockwise on a y-down canvas and holes run
/// the other way.
///
/// The plane is cut at every x where a line starts, ends or crosses another.
/// Between two cuts the lines keep their order, so counting windings from
/// one side finds the inked intervals of that slab. The outline of the ink
/// is the lines that bound those intervals, joined along each cut wherever
/// the slabs on its two sides differ.
fn resolve(fills: &[Path], size: [f32; 2]) -> Vec<Vec<Point>> {
    let [width, height] = size.map(f64::from);
    let stride = size[0].max(size[1]) / FINE;
    let frame = fills.len();
    let mut edges = Vec::new();
    let mut cuts = vec![0., width];
    for (fill, outline) in fills.iter().enumerate() {
        for polygon in polygons(outline, stride, false) {
            for (index, a) in polygon.iter().enumerate() {
                let b = polygon[(index + 1) % polygon.len()];
                let a = [f64::from(a.x), f64::from(a.y)];
                cuts.push(a[0]);
                edges.extend(Edge::new(a, [f64::from(b.x), f64::from(b.y)], fill));
            }
        }
    }
    edges.extend(Edge::new([0., 0.], [width, 0.], frame));
    edges.extend(Edge::new([width, height], [0., height], frame));

    // Take the lines in the order they start, and cut where two cross.
    let mut starting: Vec<usize> = (0..edges.len()).collect();
    starting.sort_by(|a, b| edges[*a].from[0].total_cmp(&edges[*b].from[0]));
    let mut open: Vec<usize> = Vec::new();
    for &index in &starting {
        let edge = &edges[index];
        open.retain(|other| edges[*other].to[0] > edge.from[0]);
        for other in open.iter().map(|other| &edges[*other]) {
            let (low, high) = (edge.from[0], edge.to[0].min(other.to[0]));
            let before = edge.at(low) - other.at(low);
            let after = edge.at(high) - other.at(high);
            if before * after < 0. {
                cuts.push(low + (high - low) * before / (before - after));
            }
        }
        open.push(index);
    }
    cuts.retain(|cut| (0. ..=width).contains(cut));
    cuts.sort_by(f64::total_cmp);
    cuts.dedup();

    // The inked intervals of each slab, as the line below and the line
    // above. `firsts` counts the intervals before each slab.
    let holds = |fill: usize, winding: i32| {
        fill != frame
            && match fills[fill].fill_type() {
                PathFillType::EvenOdd => winding % 2 != 0,
                _ => winding != 0,
            }
    };
    let mut spans: Vec<(usize, [usize; 2])> = Vec::new();
    let mut firsts = vec![0];
    let mut winding = vec![0; fills.len() + 1];
    let mut next = 0;
    open.clear();
    for (slab, ends) in cuts.windows(2).enumerate() {
        let (left, right) = (ends[0], ends[1]);
        while next < starting.len() && edges[starting[next]].from[0] <= left {
            open.push(starting[next]);
            next += 1;
        }
        open.retain(|index| edges[*index].to[0] >= right);
        let middle = (left + right) / 2.;
        let mut order: Vec<(f64, usize)> = open
            .iter()
            .map(|index| (edges[*index].at(middle), *index))
            .collect();
        order.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        winding.fill(0);
        let mut held = 0;
        let mut below = None;
        for (_, index) in order {
            let edge = &edges[index];
            let was = winding[frame] != 0 && held > 0;
            let before = holds(edge.fill, winding[edge.fill]);
            winding[edge.fill] += edge.wind;
            let after = holds(edge.fill, winding[edge.fill]);
            held = held + usize::from(after) - usize::from(before);
            let is = winding[frame] != 0 && held > 0;
            if is && !was {
                below = Some(index);
            } else if was
                && !is
                && let Some(low) = below.take()
            {
                // Two lines that lie on one another bound no ink.
                let low_line = &edges[low];
                if low_line.at(left) < edge.at(left) || low_line.at(right) < edge.at(right) {
                    spans.push((slab, [low, index]));
                }
            }
        }
        firsts.push(spans.len());
    }

    // An interval has four corners. Its lower line leaves corner 0 on the
    // left cut and arrives at corner 1 on the right cut. Its upper line
    // leaves corner 2 on the right cut and arrives at corner 3 on the left.
    // That keeps the ink on one side of both.
    let place = |corner: usize| {
        let (slab, lines) = spans[corner / 4];
        let cut = cuts[slab + usize::from(matches!(corner % 4, 1 | 2))];
        [cut, edges[lines[(corner % 4) / 2]].at(cut)]
    };
    let mut onward = vec![usize::MAX; spans.len() * 4];
    for interval in 0..spans.len() {
        onward[interval * 4] = interval * 4 + 1;
        onward[interval * 4 + 2] = interval * 4 + 3;
    }
    // Along a cut the outline runs wherever one side is inked and the other
    // is not. Walking up the cut, every corner starts or ends such a run,
    // and a run joins the line that arrives at one of its ends to the line
    // that leaves from the other. Where a line passes straight through the
    // cut the run has no length.
    for cut in 0..cuts.len() {
        let corners = |slab: Option<usize>, first: usize, second: usize| -> Vec<usize> {
            slab.filter(|slab| *slab + 1 < firsts.len())
                .map_or(0..0, |slab| firsts[slab]..firsts[slab + 1])
                .flat_map(|interval| [interval * 4 + first, interval * 4 + second])
                .collect()
        };
        let sides = [corners(cut.checked_sub(1), 1, 2), corners(Some(cut), 0, 3)];
        let mut taken = [0, 0];
        let mut inked = [false, false];
        let mut pending = None;
        while taken[0] < sides[0].len() || taken[1] < sides[1].len() {
            let side = usize::from(
                taken[0] == sides[0].len()
                    || (taken[1] < sides[1].len()
                        && place(sides[1][taken[1]])[1] < place(sides[0][taken[0]])[1]),
            );
            let corner = sides[side][taken[side]];
            taken[side] += 1;
            inked[side] = !inked[side];
            if inked[0] != inked[1] {
                pending = Some(corner);
            } else if let Some(start) = pending.take() {
                // Lines arrive at odd corners and leave from even ones.
                let (arriving, leaving) = if start % 2 == 1 {
                    (start, corner)
                } else {
                    (corner, start)
                };
                debug_assert!(arriving % 2 == 1 && leaving % 2 == 0);
                onward[arriving] = leaving;
            }
        }
    }

    // Follow the lines and the runs round each ring. A corner that a line
    // passes straight through is not a vertex.
    let line = |corner: usize| spans[corner / 4].1[(corner % 4) / 2];
    let mut seen = vec![false; onward.len()];
    let mut rings = Vec::new();
    for start in (0..onward.len()).step_by(2) {
        let mut ring: Vec<Point> = Vec::new();
        let mut leaving = start;
        while !seen[leaving] {
            seen[leaving] = true;
            let arriving = onward[leaving];
            leaving = onward[arriving];
            let (here, there) = (place(arriving), place(leaving));
            let point = |[x, y]: [f64; 2]| Point::new(x as f32, y as f32);
            if here != there {
                ring.extend([point(here), point(there)]);
            } else if line(arriving) != line(leaving) {
                ring.push(point(here));
            }
        }
        if ring.len() >= 3 {
            rings.push(ring);
        }
    }
    rings
}

/// Closed polygons as path data.
fn written(rings: &[Vec<Point>]) -> String {
    let mut data = String::new();
    for ring in rings {
        for (index, point) in ring.iter().enumerate() {
            let verb = if index == 0 { 'M' } else { 'L' };
            let _ = write!(data, "{verb}{} {}", point.x, point.y);
        }
        data.push('Z');
    }
    data
}

impl PartialEq for Art {
    fn eq(&self, other: &Self) -> bool {
        self.size == other.size && self.data == other.data && self.reversed == other.reversed
    }
}

impl Eq for Art {}

impl Hash for Art {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.size.map(f32::to_bits).hash(state);
        self.data.hash(state);
    }
}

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

/// Names of the width profile on a stroke.
const WIDTHS: &str = "stroke-profile-widths";
const POSITIONS: &str = "stroke-profile-positions";

/// Width along a piece: multiples of the stroke width at fractions of the
/// piece's length, linear between them and held beyond the first and last.
#[derive(Clone)]
pub(super) struct Profile {
    /// Each stop's fraction and multiple, with fractions in order.
    stops: Vec<[f32; 2]>,
}

impl Profile {
    /// The multiple at a fraction of the piece. At equal fractions the
    /// width arrives at the first stop's multiple and leaves at the last.
    fn at(&self, fraction: f32) -> f32 {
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

    fn widest(&self) -> f32 {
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
fn profile(ctx: &PictureContext<'_>, stroke: Element<'_, '_>) -> Result<Option<Profile>> {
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
        .map(|(at, width)| [at, width])
        .collect();
    Ok(Some(Profile { stops }))
}

/// The protected ends a brush names with `slice`, in artwork units.
fn slice(ctx: &PictureContext<'_>, node: Element<'_, '_>, size: [f32; 2]) -> Result<[f32; 2]> {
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

/// Diagnose a width profile on a stroke without a brush. A band of changing
/// width would need rules for its caps and joins.
pub(super) fn unbrushed(ctx: &PictureContext<'_>, stroke: Element<'_, '_>) -> Result<()> {
    ensure!(
        !authored(stroke, WIDTHS) && !authored(stroke, POSITIONS),
        "{}",
        ctx.error(stroke, "a width profile needs a brushed stroke")
    );
    Ok(())
}

/// How one piece carries the artwork: the distance along the piece that
/// each artwork x lands on, and the width of the mark at each distance.
struct Fit<'a> {
    length: f32,
    size: [f32; 2],
    width: f32,
    profile: Option<&'a Profile>,
    /// The stretched middle in artwork coordinates and in distances along the piece.
    middle: ([f32; 2], [f32; 2]),
    /// The local units along the piece that one unit of an end spans: the
    /// scale across, or less where the piece is too short for both ends.
    end_scale: f32,
    /// Only partially revealed contours need an artwork clip and a
    /// distance interval for the tonal mesh.
    reveal: Option<progressive::Window>,
    visible: [f32; 2],
}

/// The artwork coordinate and full width of one mesh column.
#[derive(Clone, Copy, PartialEq)]
struct ToneSample {
    x: f32,
    width: f32,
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
    fn distance(&self, x: f32) -> f32 {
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
    fn x(&self, distance: f32) -> f32 {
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
    fn tone_samples(&self, distance: f32) -> [ToneSample; 2] {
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
    fn width(&self, distance: f32) -> f32 {
        self.profile.map_or(self.width, |profile| {
            self.width * profile.at(distance / self.length)
        })
    }

    fn widest(&self) -> f32 {
        self.profile
            .map_or(self.width, |profile| self.width * profile.widest())
    }

    /// The signed offset from the contour of artwork y at a distance.
    fn offset(&self, distance: f32, y: f32) -> f32 {
        (y - self.size[1] / 2.) * self.width(distance) / self.size[1]
    }

    /// The most local units that one unit of artwork spans, either way.
    fn scale(&self) -> f32 {
        let ([from, to], [near, far]) = self.middle;
        ((far - near) / (to - from))
            .max(self.end_scale)
            .max(self.widest() / self.size[1])
    }

    /// Distances strictly inside the piece where the fit changes its slope:
    /// the knots of the width profile and the edges of the stretched middle.
    fn knots(&self) -> Vec<f32> {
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

/// The reference a node makes to brush artwork.
pub(super) fn href<'a>(node: Element<'a, '_>) -> Option<&'a str> {
    node.has_tag_name("brush")
        .then(|| node.unqualified_attribute("href"))
        .flatten()
}

/// The sampled brush of a stroke, if it has one.
pub(super) fn of<'a>(
    ctx: &PictureContext<'a>,
    stroke: Element<'_, '_>,
) -> Result<Option<Brush<'a>>> {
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

/// Only the final positions of scattered copies may narrow to Skia points.
/// The other two brushes fit artwork directly to the native path.
#[derive(Clone)]
pub(super) enum Pieces<'a> {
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
struct FitSpace<'a> {
    pieces: Pieces<'a>,
    width: f32,
    unit: f32,
    scatter_step: f32,
}

impl<'a> FitSpace<'a> {
    fn new(mut pieces: Pieces<'a>, width: f32, pixel: f32) -> Result<Self> {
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

    fn local(&self, outline: Path) -> Path {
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
fn stretch_contours<'a>(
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

/// Keep only the mesh inputs from fitting the footprint. The whole
/// footprint must pass its work limits and be nonempty before meshing.
#[derive(Default)]
struct ToneGeometry<'a> {
    layout: Option<Rc<layout::FitId>>,
    check_only: Option<u32>,
    verified: Option<Rc<layout::Layout>>,
    pieces: Vec<TonePiece<'a>>,
    copies: Vec<Matrix>,
}

struct TonePiece<'a> {
    contour: ContourMeasure,
    fit: Fit<'a>,
    stations: Rc<Stations>,
}

struct Stations {
    corners: Vec<Corner>,
    /// Mesh stations in contour distance. A hidden run has none.
    runs: Vec<Vec<f32>>,
}

fn coverage_in<'a>(
    brush: &'a Brush<'_>,
    space: &FitSpace,
    window: Option<[f64; 2]>,
    budget: &mut Budget,
    mut tone: Option<&mut ToneGeometry<'a>>,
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
            stretch_contours(brush, space, window, |contour, fit| {
                stretch(
                    (&mut out, tone.as_deref_mut()),
                    art,
                    &outline,
                    contour,
                    fit,
                    budget,
                    matches!(brush.art, Artwork::Tone(_)),
                )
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
                        (&mut out, tone.as_deref_mut().map(|g| &mut g.copies)),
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

/// A brushed mark of tonal artwork, ready to draw its coverage.
pub(super) struct ToneMark<'a> {
    #[cfg(feature = "skia-gpu")]
    layout: Option<(Rc<layout::FitId>, u32)>,
    tone: &'a Tone,
    footprint: Path,
    bounds: Rect,
    map: ToneMap<'a>,
}

struct TonePass {
    image: Image,
    body: Mesh,
    fringe: Option<Mesh>,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum MeshUse {
    Required,
    Discarded,
    OnMaskMiss,
}

// This recipe lives only through the current paint stack. The exact fit
// and pixel margin already passed the work and coordinate checks. Nothing
// retains vertices, even when the prepared mask survives another draw.
struct VerifiedStretch<'a> {
    layout: Rc<layout::Layout>,
    brush: Brush<'a>,
    space: FitSpace<'static>,
    margin: f32,
    passes: std::cell::OnceCell<Vec<TonePass>>,
}

impl VerifiedStretch<'_> {
    fn passes(&self, tone: &Tone) -> Result<&[TonePass]> {
        if let Some(passes) = self.passes.get() {
            return Ok(passes);
        }
        // Hold the validated stations only for this mark. A miss or
        // CPU fallback does not need to search the layout cache again.
        let mut budget = Budget::default();
        let mut geometry = ToneGeometry::default();
        if !self
            .layout
            .restore(&self.brush, &self.space, &mut budget, &mut geometry)?
        {
            geometry.pieces.clear();
            coverage_in(
                &self.brush,
                &self.space,
                None,
                &mut budget,
                Some(&mut geometry),
            )?;
        }
        let passes = stretch_passes(
            tone,
            &self.brush,
            self.space.unit,
            self.margin,
            geometry.pieces,
            budget,
        )?;
        Ok(self.passes.get_or_init(|| passes))
    }
}

enum ToneMap<'a> {
    Verified(Box<VerifiedStretch<'a>>),
    /// A compound reveal has at most two textures: the original tone on
    /// preceding contours and a limited tone at the single advancing tip.
    Stretch(Vec<TonePass>),
    Scatter {
        copies: Vec<Matrix>,
        overlap: Overlap,
    },
}

#[cfg(test)]
thread_local! {
    pub(super) static STRETCH_MASKS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

impl ToneMark<'_> {
    pub(super) fn footprint(&self) -> &Path {
        &self.footprint
    }

    pub(super) fn bounds(&self) -> Rect {
        self.bounds
    }

    pub(super) fn needs_device_checks(&self) -> bool {
        matches!(self.map, ToneMap::Scatter { .. })
    }

    #[cfg(feature = "skia-gpu")]
    fn can_compute(&self) -> bool {
        match &self.map {
            ToneMap::Verified(_) => true,
            ToneMap::Stretch(passes) => (1..=2).contains(&passes.len()),
            ToneMap::Scatter { .. } => false,
        }
    }

    fn passes(&self) -> Result<&[TonePass]> {
        match &self.map {
            ToneMap::Verified(recipe) => recipe.passes(self.tone),
            ToneMap::Stretch(passes) => Ok(passes),
            ToneMap::Scatter { .. } => bail!("expected a tonal stretch"),
        }
    }

    /// Apply the coverage straight to the isolated paint layer.
    /// DstIn leaves pixels outside an image untouched. The image must
    /// cover every pixel in the isolated layer.
    #[cfg(feature = "skia-gpu")]
    pub(super) fn apply_full_mask(
        &self,
        canvas: &Canvas,
        brushes: &mut Option<&gpu::BrushBatch<'_>>,
        bottom: &Paint,
        inside: &Paint,
    ) -> bool {
        if !self.can_compute() {
            return false;
        }
        let Some(batch) = *brushes else {
            return false;
        };
        if !canvas.is_clip_rect() {
            return false;
        }
        let matrix = canvas.local_to_device_as_3x3();
        if !matrix.is_finite() || matrix.has_perspective() {
            return false;
        }
        let area = if canvas.recorder().is_some() {
            // Compare the uncut Graphite extent before intersecting the clip.
            let area: IRect = matrix.map_rect(self.bounds).0.round_out();
            if canvas.device_clip_bounds() != Some(area) {
                return false;
            }
            area
        } else {
            // On raster planes the mask is computed for the actual layer.
            let Some(area) = batch.plane_area(canvas) else {
                return false;
            };
            if !gpu::compute_plane_mask(area) {
                let Ok(passes) = self.passes() else {
                    return false;
                };
                return self.paint_small_plane(canvas, passes, bottom, area, &matrix);
            }
            area
        };
        // A failed attempt can already have reserved batch storage. Keep
        // the ordinary mask layer and raster fallback, without retrying it.
        *brushes = None;
        let Some(image) = batch.cover(self, area, &matrix) else {
            return false;
        };
        #[cfg(test)]
        STRETCH_MASKS.set(STRETCH_MASKS.get() + 1);
        if !batch.paint_plane_mask(canvas, &image, bottom) {
            canvas.draw_paint(bottom);
            Self::draw_mask_image(canvas, &image, area, Some(inside));
        }
        true
    }

    /// Draw one alpha mask for the entire paint stack. Stretch takes the
    /// largest tone across folds. Scatter combines each whole copy once.
    #[cfg(test)]
    pub(super) fn draw(&self, canvas: &Canvas) -> Result<()> {
        self.draw_with(canvas, None)
    }

    pub(super) fn draw_with(
        &self,
        canvas: &Canvas,
        _brushes: Option<&super::BrushBatch<'_>>,
    ) -> Result<()> {
        if let ToneMap::Scatter { copies, overlap } = &self.map {
            return self.draw_copies(canvas, copies, *overlap);
        }
        if matches!(&self.map,ToneMap::Stretch(s) if s.is_empty()) {
            return Ok(());
        }
        #[cfg(test)]
        STRETCH_MASKS.set(STRETCH_MASKS.get() + 1);
        #[cfg(feature = "skia-gpu")]
        if canvas.recorder().is_some() {
            return self.draw_mask(canvas, _brushes);
        }
        let mut luma = Paint::default();
        luma.set_color_filter(luma_color_filter::new());
        self.cover(canvas, self.passes()?, &luma);
        Ok(())
    }

    /// Resolve the mask in device space on both painters. Each copy owns
    /// one inverse map. A tessellation seam must never add ink twice, and
    /// averaging the edge samples before overlap would darken coincident
    /// opaque silhouettes. Retain four floating samples through the last
    /// copy and quantize only once, on upload.
    fn draw_copies(&self, canvas: &Canvas, copies: &[Matrix], overlap: Overlap) -> Result<()> {
        let device = canvas.local_to_device_as_3x3();
        let Some(clip) = canvas.device_clip_bounds() else {
            return Ok(());
        };
        let Some(area) = IRect::intersect(&device.map_rect(self.bounds).0.round_out(), &clip)
        else {
            return Ok(());
        };
        let stride = area.width() as usize;
        let count = stride.saturating_mul(area.height() as usize);
        ensure!(count <= 16_777_216, "a scatter mask needs too many pixels");
        let size = self.tone.size.map(|n| n as usize);
        let bounds = Rect::from_wh(self.tone.size[0], self.tone.size[1]);

        // Limit repeated visits separately from mask size. Check the total
        // before sampling, so extremely dense or magnified rows fail early.
        let mut visits = 0_u64;
        let mut visible = Vec::new();
        for copy in copies {
            let placed = device * *copy;
            let Some(rect) = IRect::intersect(&placed.map_rect(bounds).0.round_out(), &area) else {
                continue;
            };
            let Some(inverse) = placed.invert() else {
                continue;
            };
            visits += rect.width() as u64 * rect.height() as u64;
            ensure!(
                visits <= 67_108_864,
                "scattered artwork needs too many samples"
            );
            visible.push((rect, inverse));
        }
        if visible.is_empty() {
            return Ok(());
        }
        let mut mask = vec![[0_f32; 4]; count];
        for (rect, inverse) in visible {
            for y in rect.top..rect.bottom {
                let row = (y - area.top) as usize * stride;
                for x in rect.left..rect.right {
                    let samples = &mut mask[row + (x - area.left) as usize];
                    let (x, y) = (x as f32, y as f32);
                    let mut points = [
                        Point::new(x + 0.25, y + 0.25),
                        Point::new(x + 0.75, y + 0.25),
                        Point::new(x + 0.25, y + 0.75),
                        Point::new(x + 0.75, y + 0.75),
                    ];
                    inverse.map_points_inplace(&mut points);
                    for (dst, at) in samples.iter_mut().zip(points) {
                        let src =
                            placement::sample(&self.tone.alpha, size, [at.x as f64, at.y as f64]);
                        *dst = overlap.combine(*dst, src);
                    }
                }
            }
        }
        let alpha: Vec<u8> = mask
            .into_iter()
            .map(|v| (v.into_iter().sum::<f32>() * (255. / 4.)).round() as u8)
            .collect();
        let info = ImageInfo::new(area.size(), ColorType::Alpha8, AlphaType::Premul, None);
        let image = images::raster_from_data(&info, Data::new_copy(&alpha), stride)
            .context("create scattered brush coverage")?;
        Self::draw_mask_image(canvas, &image, area, None);
        Ok(())
    }

    fn draw_mask_image(canvas: &Canvas, image: &Image, area: IRect, paint: Option<&Paint>) {
        canvas.save();
        canvas.reset_matrix();
        canvas.draw_image(image, (area.left as f32, area.top as f32), paint);
        canvas.restore();
    }

    /// A single Graphite Lighten draw can lose earlier triangles at
    /// crossings. Resolve the entire mark at device resolution before
    /// painting it, using the original raster path for unsupported masks.
    #[cfg(feature = "skia-gpu")]
    fn draw_mask(&self, canvas: &Canvas, brushes: Option<&gpu::BrushBatch<'_>>) -> Result<()> {
        let matrix = canvas.local_to_device_as_3x3();
        let Some(clip) = canvas.device_clip_bounds() else {
            return Ok(());
        };
        let Some(area) = IRect::intersect(&matrix.map_rect(self.bounds).0.round_out(), &clip)
        else {
            return Ok(());
        };
        let image = match brushes.and_then(|b| b.cover(self, area, &matrix)) {
            Some(image) => image,
            None => self.cpu_mask(self.passes()?, area, &matrix)?,
        };
        Self::draw_mask_image(canvas, &image, area, None);
        Ok(())
    }

    #[cfg(feature = "skia-gpu")]
    fn cpu_mask(&self, passes: &[TonePass], area: IRect, matrix: &Matrix) -> Result<Image> {
        let mut surface = surfaces::raster_n32_premul(area.size())
            .context("allocate the coverage of tonal artwork")?;
        let pixels = surface.canvas();
        pixels.translate((-area.left as f32, -area.top as f32));
        pixels.concat(matrix);
        self.cover(pixels, passes, &Paint::default());
        Self::tone_alpha(&mut surface)
    }

    /// Only opaque Gray8 samples and transparent black enter the isolated
    /// N32 surface. Lighten and DstOver preserve equal RGB, so luminance
    /// is that same byte. DstIn scales it just as it would scale alpha.
    /// Upload one coverage byte per pixel without a luma filter pass.
    #[cfg(feature = "skia-gpu")]
    fn tone_alpha(surface: &mut skia_safe::Surface) -> Result<Image> {
        let map = surface.peek_pixels().context("read tonal coverage")?;
        let width = map.width() as usize;
        let mut alpha = Vec::with_capacity(width * map.height() as usize);
        for row in map
            .bytes()
            .context("read tonal pixels")?
            .chunks(map.row_bytes())
        {
            // Both RGBA and BGRA store a gray channel first.
            alpha.extend(row[..width * 4].chunks_exact(4).map(|p| p[0]));
        }
        let info = ImageInfo::new(map.dimensions(), ColorType::Alpha8, AlphaType::Premul, None);
        images::raster_from_data(&info, Data::new_with_owner(alpha), width)
            .context("create tonal coverage")
    }

    fn cover(&self, canvas: &Canvas, passes: &[TonePass], restore: &Paint) {
        let state = canvas.save_layer(&SaveLayerRec::default().bounds(&self.bounds).paint(restore));
        let draw = |image: &Image, mesh: &Mesh| {
            let mut tone = Paint::default();
            tone.set_shader(image.to_shader(
                (TileMode::Clamp, TileMode::Clamp),
                SamplingOptions::new(FilterMode::Linear, MipmapMode::Linear),
                None,
            ));
            // On opaque gray, lighten keeps the larger value.
            tone.set_blend_mode(BlendMode::Lighten);
            canvas.draw_vertices(&mesh.vertices(), BlendMode::Modulate, &tone);
        };
        for pass in passes {
            draw(&pass.image, &pass.body);
        }
        // A real sample, even zero tone, is opaque gray. Only a pixel
        // center missed by every part may use the extra edge samples for
        // antialiasing. Otherwise an extended row can win a crossing.
        if passes.iter().any(|pass| pass.fringe.is_some()) {
            let mut behind = Paint::default();
            behind.set_blend_mode(BlendMode::DstOver);
            let layer =
                canvas.save_layer(&SaveLayerRec::default().bounds(&self.bounds).paint(&behind));
            for pass in passes {
                if let Some(fringe) = &pass.fringe {
                    draw(&pass.image, fringe);
                }
            }
            canvas.restore_to_count(layer);
        }
        canvas.restore_to_count(state);
        let mut inside = Paint::default();
        inside.set_blend_mode(BlendMode::DstIn);
        let state = canvas.save_layer(&SaveLayerRec::default().bounds(&self.bounds).paint(&inside));
        let mut white = Paint::default();
        white.set_color(Color::WHITE).set_anti_alias(true);
        canvas.draw_path(&self.footprint, &white);
        canvas.restore_to_count(state);
    }
}

/// The mark of a brushed stroke whose artwork is tone, or nothing for ink.
/// `pixel` is the length of one device pixel in local units.
/// A discarded draw may validate the mesh without returning triangles.
pub(super) fn tone<'a, 'p>(
    brush: &Brush<'a>,
    pieces: impl Into<Pieces<'p>>,
    width: f32,
    pixel: f32,
    window: Option<[f64; 2]>,
    reuse: Option<(&BrushLayouts, MeshUse)>,
) -> Result<Option<ToneMark<'a>>> {
    let Artwork::Tone(tone) = brush.art else {
        return Ok(None);
    };
    let mut budget = Budget::default();
    let space = FitSpace::new(pieces.into(), width, pixel)?;
    let mut geometry = ToneGeometry::default();
    let footprint = if let Some((layouts, demand)) = reuse {
        geometry.check_only = (demand != MeshUse::Required).then_some(pixel.to_bits());
        layouts.fit(brush, &space, window, &mut budget, &mut geometry)?
    } else {
        coverage_in(brush, &space, window, &mut budget, Some(&mut geometry))?
    };
    if let Kind::Scatter { overlap, .. } = brush.kind {
        return Ok(Some(ToneMark {
            #[cfg(feature = "skia-gpu")]
            layout: None,
            tone,
            bounds: footprint.compute_tight_bounds(),
            footprint,
            map: ToneMap::Scatter {
                copies: geometry.copies,
                overlap,
            },
        }));
    }
    // The mesh reaches past the footprint, so that its own edge, which is
    // not anti-aliased, never shows.
    let margin = 1.5 * pixel;
    let bounds = footprint
        .compute_tight_bounds()
        .with_outset((margin, margin));
    if let Some(layout) = geometry.verified
        && let Some((_, MeshUse::OnMaskMiss)) = reuse
        && let Pieces::Fit(path) = space.pieces
    {
        return Ok(Some(ToneMark {
            #[cfg(feature = "skia-gpu")]
            layout: Some((layout.id.clone(), pixel.to_bits())),
            tone,
            footprint,
            bounds,
            map: ToneMap::Verified(Box::new(VerifiedStretch {
                layout,
                brush: Brush {
                    art: brush.art,
                    kind: Kind::Stretch,
                    profile: brush.profile.clone(),
                    ends: brush.ends,
                },
                space: FitSpace {
                    pieces: Pieces::Fit(Cow::Owned(path.into_owned())),
                    width: space.width,
                    unit: space.unit,
                    scatter_step: space.scatter_step,
                },
                margin,
                passes: std::cell::OnceCell::new(),
            })),
        }));
    }
    let passes = if width > 0. && !footprint.is_empty() {
        stretch_passes(tone, brush, space.unit, margin, geometry.pieces, budget)?
    } else {
        Vec::new()
    };
    if let Some(id) = &geometry.layout
        && !passes.is_empty()
    {
        id.checked_pixel.set(Some(pixel.to_bits()));
    }
    Ok(Some(ToneMark {
        #[cfg(feature = "skia-gpu")]
        layout: geometry.layout.map(|id| (id, pixel.to_bits())),
        tone,
        footprint,
        bounds,
        map: ToneMap::Stretch(passes),
    }))
}

fn stretch_passes(
    tone: &Tone,
    brush: &Brush<'_>,
    unit: f32,
    margin: f32,
    pieces: Vec<TonePiece<'_>>,
    mut budget: Budget,
) -> Result<Vec<TonePass>> {
    let mut body = Mesh::default();
    let mut fringe = Mesh::default();
    let mut passes = Vec::new();
    let mut finish = |body: Mesh, fringe: Mesh, image: Image| -> Result<()> {
        if let Some(body) = body.finish(unit)? {
            passes.push(TonePass {
                image,
                body,
                fringe: fringe.finish(unit)?,
            });
        }
        Ok(())
    };
    let mut image = tone.image.clone();
    for piece in pieces {
        let fit = &piece.fit;
        if let Some(reveal) = fit.reveal
            && fit.visible[1] < fit.length
            && brush.ends[1] > 0.
        {
            // Only the last visible contour can end early. Keep the
            // preceding contours' texture intact, even at crossings.
            finish(
                std::mem::take(&mut body),
                std::mem::take(&mut fringe),
                tone.image.clone(),
            )?;
            let size = tone.size.map(|x| x as usize);
            let limited = reveal.limit_alpha(&tone.alpha, size);
            image = Tone::gray(&limited, size)?;
        }
        tone_piece(&mut body, &mut fringe, piece, margin / unit, &mut budget)?;
    }
    finish(body, fringe, image)?;
    Ok(passes)
}

#[derive(Default)]
struct Mesh {
    positions: Vec<Point>,
    texs: Vec<Point>,
}

impl Mesh {
    fn finish(mut self, unit: f32) -> Result<Option<Self>> {
        if self.positions.is_empty() {
            return Ok(None);
        }
        if unit != 1. {
            for point in &mut self.positions {
                *point = *point * unit;
            }
        }
        ensure!(
            self.positions.iter().all(|point| point.is_finite()),
            "brushed stroke exceeds native coordinates"
        );
        Ok(Some(self))
    }

    fn vertices(&self) -> vertices::Vertices {
        let mut builder = vertices::Builder::new(
            vertices::VertexMode::Triangles,
            self.positions.len(),
            0,
            vertices::BuilderFlags::HAS_TEX_COORDS,
        );
        builder.positions().copy_from_slice(&self.positions);
        builder
            .tex_coords()
            .expect("texture coordinates were requested")
            .copy_from_slice(&self.texs);
        builder.detach()
    }
}

/// Triangles that lay tonal artwork along one piece, by the same map as
/// `stretch`: positions in fit units and texture coordinates in artwork
/// units. The mesh runs `margin` past the box across the piece and past the
/// ends of an open piece, where the texture holds its edge values.
fn tone_piece(
    body: &mut Mesh,
    fringe: &mut Mesh,
    piece: TonePiece<'_>,
    margin: f32,
    budget: &mut Budget,
) -> Result<()> {
    let TonePiece {
        contour,
        fit,
        stations,
    } = piece;
    let Stations { corners, runs } = &*stations;
    let art_height = fit.size[1];
    let length = contour.length();
    // Each row band is mapped by two flat triangles, which miss the bend
    // inside a slab by about a quarter of the band times the slab's turn.
    let count = ((fit.widest() / ROW_SPAN).ceil() as usize).clamp(ROWS[0], ROWS[1]);
    let place = |at: Point, tangent: Point, offset: f32| {
        Point::new(at.x - tangent.y * offset, at.y + tangent.x * offset)
    };
    // A column of the artwork at a distance along the piece, laid at a
    // point with a direction of travel. Its two outer rows lie `margin`
    // beyond the box and hold the texture's edge values.
    let column = |at: Point, tangent: Point, sample: ToneSample| -> Vec<(Point, Point)> {
        let ToneSample { x, width } = sample;
        let half = width / 2.;
        let mut column = Vec::with_capacity(count + 3);
        column.push((place(at, tangent, -half - margin), Point::new(x, 0.)));
        column.extend((0..=count).map(|row| {
            let y = art_height * row as f32 / count as f32;
            (
                place(at, tangent, (y - art_height / 2.) * width / art_height),
                Point::new(x, y),
            )
        }));
        column.push((place(at, tangent, half + margin), Point::new(x, art_height)));
        column
    };
    let mut band = |near: &[(Point, Point)], far: &[(Point, Point)], beyond_end: bool| {
        for row in 0..near.len() - 1 {
            let corners = [
                near[row],
                near[row + 1],
                far[row],
                far[row],
                near[row + 1],
                far[row + 1],
            ];
            let mesh = if beyond_end || row == 0 || row == count + 1 {
                &mut *fringe
            } else {
                &mut *body
            };
            mesh.positions
                .extend(corners.iter().map(|(position, _)| *position));
            mesh.texs.extend(corners.iter().map(|(_, tex)| *tex));
        }
    };

    let open = !contour.is_closed();
    let [start, end] = fit.visible;
    for (run, stations) in runs.iter().enumerate() {
        if stations.is_empty() {
            continue;
        }
        let last = stations.len() - 1;
        let (lo, hi) = (stations[0], stations[last]);
        let entering = run
            .checked_sub(1)
            .map(|index| &corners[index])
            .filter(|c| c.at == lo);
        let leaving = corners.get(run).filter(|c| c.at == hi);
        let extend_start = lo == start && (open || start > 0.);
        let extend_end = hi == end && (open || end < length);
        let bands = last + usize::from(extend_start) + usize::from(extend_end);
        budget.spend(6. * (count + 2) as f64 * bands as f64, 0.)?;
        let mut previous: Option<Vec<_>> = None;
        for (index, &distance) in stations.iter().enumerate() {
            let frame = match (entering, leaving) {
                (Some(corner), _) if index == 0 => Some((corner.vertex, corner.after)),
                (_, Some(corner)) if index == last => Some((corner.vertex, corner.before)),
                _ => contour.pos_tan(distance),
            };
            let Some((at, tangent)) = frame else { continue };
            let [incoming, outgoing] = fit.tone_samples(distance);
            let mut current = column(at, tangent, incoming);
            if let Some(prev) = previous {
                band(&prev, &current, false);
            }
            if index == last && extend_end {
                band(
                    &current,
                    &column(at + tangent * margin, tangent, incoming),
                    true,
                );
            }
            // At a jump the next band starts from a fresh column at the
            // same station. No triangles connect the two sides of the jump.
            if incoming != outgoing {
                current = column(at, tangent, outgoing);
            }
            if index == 0 && extend_start {
                band(
                    &column(at - tangent * margin, tangent, outgoing),
                    &current,
                    true,
                );
            }
            previous = Some(current);
        }
    }
    // At a corner the artwork column turns about the vertex.
    for corner in corners {
        if !corner.sweep {
            continue;
        }
        let [arrival, sample] = fit.tone_samples(corner.at);
        let reach = sample.width / 2. + margin;
        let steps = ((corner.turn.abs() / (8. * CHORD / reach).sqrt()).ceil() as usize).max(1);
        // A column holds two points a row, and a band two triangles.
        let fan = steps as f64;
        budget.spend((fan + 1.) * (2 * count + 6) as f64, 0.)?;
        let normal = Point::new(-corner.before.y, corner.before.x);
        let mut columns: Vec<Vec<(Point, Point)>> = (0..=steps)
            .map(|step| {
                // The first and last columns are the runs' own.
                if step == 0 {
                    return column(corner.vertex, corner.before, sample);
                }
                if step == steps {
                    return column(corner.vertex, corner.after, sample);
                }
                let (sin, cos) = (corner.turn * step as f32 / steps as f32).sin_cos();
                let turned = Point::new(
                    normal.x * cos - normal.y * sin,
                    normal.x * sin + normal.y * cos,
                );
                // The tangent whose normal is `turned`.
                column(corner.vertex, Point::new(turned.y, -turned.x), sample)
            })
            .collect();
        // When the protected ends meet at the vertex, every column in
        // the collapsed middle turns here. At any artwork y, tone is
        // linear between pixel centers. Its maximum is at one endpoint
        // or an intervening center. Reuse the fan for each such column.
        let first = (arrival.x + 0.5).floor() as usize;
        let end = (sample.x - 0.5).ceil() as usize;
        let centers = (first..end).map(|i| i as f32 + 0.5);
        let other = (arrival.x != sample.x).then_some(arrival.x);
        for x in std::iter::once(sample.x).chain(centers).chain(other) {
            budget.spend(6. * (count + 2) as f64 * fan, 0.)?;
            if x != sample.x {
                for (_, tex) in columns.iter_mut().flatten() {
                    tex.x = x;
                }
            }
            for pair in columns.windows(2) {
                band(&pair[0], &pair[1], false);
            }
        }
    }
    Ok(())
}

/// A place where the contour's direction jumps.
struct Corner {
    at: f32,
    vertex: Point,
    before: Point,
    after: Point,
    turn: f32,
    sweep: bool,
}

fn corners(contour: &ContourMeasure, fit: &Fit<'_>) -> Vec<Corner> {
    let length = contour.length();
    let reach = (length * 1e-4).clamp(1e-4, 1e-2);
    let mut corners = Vec::new();
    for verb in contour.verbs() {
        let at = verb.distance();
        if at <= reach || at >= length - reach {
            continue;
        }
        let (Some((vertex, _)), Some((_, before)), Some((_, after))) = (
            contour.pos_tan(at),
            contour.pos_tan(at - reach),
            contour.pos_tan(at + reach),
        ) else {
            continue;
        };
        let cross = before.cross(after);
        let dot = before.dot(after);
        // A contour that doubles back has no side to turn toward. Read it
        // as a clockwise half turn.
        let turn = if dot < 0. && cross.abs() <= 1e-6 {
            PI
        } else {
            cross.atan2(dot)
        };
        if turn.abs() > CORNER {
            corners.push(Corner {
                at,
                vertex,
                before,
                after,
                turn,
                sweep: fit.reveal.is_none_or(|window| {
                    window.sweeps(
                        f64::from(at),
                        [f64::from(vertex.x), f64::from(vertex.y)],
                        f64::from(f32::EPSILON),
                    )
                }),
            });
        }
    }
    corners
}

/// Part of a smooth run of the contour, in distance from the piece's start.
struct Section {
    from: f32,
    to: f32,
    /// A bend tight enough to need short slabs.
    tight: bool,
    /// How far the run turns along the section, either way, in radians.
    bend: f32,
    /// Signed offsets, at `from` and at `to`, where the normals at the two
    /// ends meet. Past that point the fit turns the artwork over.
    fold: Option<[f32; 2]>,
}

/// Where the normals of two nearby frames meet, as a signed offset along
/// each. Normals of a circular arc meet at its center whatever the distance
/// between them, so the split does not lean on an estimate of curvature.
fn meeting((p0, t0): (Point, Point), (p1, t1): (Point, Point)) -> Option<[f32; 2]> {
    let (n0, n1) = (Point::new(-t0.y, t0.x), Point::new(-t1.y, t1.x));
    let (sine, between) = (n0.cross(n1), p1 - p0);
    let offsets = [between.cross(n1) / sine, between.cross(n0) / sine];
    // A short slab of a tight bend turns one way from end to end.
    (offsets[0].is_finite() && offsets[1].is_finite() && offsets[0] * offsets[1] > 0.)
        .then_some(offsets)
}

/// Divide a smooth run into sections whose chords stay within `CHORD` of
/// the true image out to the edge of the mark, so that a mesh with a column
/// at every section end follows the run, and so that folded artwork can be
/// told from the rest.
fn sections(contour: &ContourMeasure, from: f32, to: f32, width: f32) -> Vec<Section> {
    sample_sections(from, to, width, |at| contour.pos_tan(at))
}

fn sample_sections(
    from: f32,
    to: f32,
    width: f32,
    mut sample: impl FnMut(f32) -> Option<(Point, Point)>,
) -> Vec<Section> {
    let span = to - from;
    let count = (span / STEP).ceil().max(1.) as usize;
    let inset = span * 1e-3 / count as f32;
    let mut frame = |at: f32| sample(at.clamp(from + inset, to - inset));
    let mut out: Vec<Section> = Vec::new();
    // Adjacent steps share a boundary, including its inset at a corner.
    // Compute each distance from the run origin to avoid cumulative drift.
    let mut previous = (from, frame(from));
    for index in 1..=count {
        let (a, left) = previous;
        let b = if index == count {
            to
        } else {
            from + span * index as f32 / count as f32
        };
        let right = frame(b);
        previous = (b, right);
        let turn = match (left, right) {
            (Some((_, p)), Some((_, q))) => p.cross(q).atan2(p.dot(q)),
            _ => 0.,
        };
        let curvature = turn / (b - a);
        let outer = 1. / curvature.abs().max(f32::MIN_POSITIVE) + width / 2.;
        let folds = curvature.abs() * width / 2. >= TIGHT;
        if !folds && turn * turn * outer / 8. <= CHORD {
            // Gentle steps join one section until the chord across it, at
            // the outer edge of the mark, would stray more than CHORD from
            // the arc. An arc of length l that turns by t strays l t / 8.
            let joins = |last: &Section| {
                let bend = last.bend + turn.abs();
                (b - last.from + width / 2. * bend) * bend / 8. <= CHORD
            };
            match out.last_mut() {
                Some(last) if !last.tight && joins(last) => {
                    last.to = b;
                    last.bend += turn.abs();
                }
                _ => out.push(Section {
                    from: a,
                    to: b,
                    tight: false,
                    bend: turn.abs(),
                    fold: None,
                }),
            }
            continue;
        }
        let parts = (turn.abs() / (8. * CHORD / outer).sqrt()).ceil().max(1.) as usize;
        let (mut start, mut first) = (a, left);
        for part in 1..=parts {
            let (end, last) = if part == parts {
                (b, right)
            } else {
                let end = a + (b - a) * part as f32 / parts as f32;
                (end, frame(end))
            };
            out.push(Section {
                from: start,
                to: end,
                tight: true,
                bend: turn.abs() / parts as f32,
                fold: first.zip(last).and_then(|(a, b)| meeting(a, b)),
            });
            (start, first) = (end, last);
        }
    }
    out
}

/// The line in the artwork beyond which a run's bends turn the artwork
/// over, on one side of the center line. Its image is the path of the points
/// where neighboring normals meet.
struct Fold {
    /// Artwork x where the line changes direction, each past the one before.
    edges: Vec<f32>,
    /// Artwork y of the line at each edge. Where the run does not fold on
    /// this side the line runs outside the artwork box.
    lines: Vec<f32>,
    /// Which side of the center line it lies on.
    sign: f32,
}

impl Fold {
    fn new(sections: &[Section], fit: &Fit<'_>, sign: f32) -> Option<Self> {
        let own = |section: &Section| {
            section
                .fold
                .filter(|[first, _]| (*first > 0.) == (sign > 0.))
        };
        if !sections.iter().any(|section| own(section).is_some()) {
            return None;
        }
        let height = fit.size[1];
        let middle = height / 2.;
        let away = middle + sign * height;
        // The artwork y that lies `offset` from the contour at a distance.
        // Where the mark has no width nothing folds.
        let line = |offset: f32, distance: f32| {
            let width = fit.width(distance);
            if width > 0. {
                (middle + offset * height / width).clamp(-height, 2. * height)
            } else {
                away
            }
        };
        let (mut edges, mut lines) = (Vec::new(), Vec::new());
        for index in 0..=sections.len() {
            let before = index.checked_sub(1).map(|index| &sections[index]);
            let after = sections.get(index);
            let distance = after.map_or_else(|| sections[index - 1].to, |section| section.from);
            let at = fit.x(distance);
            let folds = (before.and_then(own), after.and_then(own));
            // Where a bend begins or ends at once, so does its fold. The
            // line leaves the artwork across a sliver of the unfolded slab.
            if let ((None, Some(_)), Some(slab)) = (folds, before) {
                edges.push(at - (fit.x(slab.to) - fit.x(slab.from)) * RAMP);
                lines.push(away);
            }
            edges.push(at);
            lines.push(match folds {
                (Some([_, before]), Some([after, _])) => line((before + after) / 2., distance),
                (Some([_, only]), None) | (None, Some([only, _])) => line(only, distance),
                (None, None) => away,
            });
            if let ((Some(_), None), Some(slab)) = (folds, after) {
                edges.push(at + (fit.x(slab.to) - fit.x(slab.from)) * RAMP);
                lines.push(away);
            }
        }
        // Far along the artwork a ramp is shorter than the spacing of the
        // values that hold it, and would have no width. Keep each edge past
        // the one before it, so the line has one value at every x.
        for index in 1..edges.len() {
            if edges[index] <= edges[index - 1] {
                edges[index] = edges[index - 1].next_up();
            }
        }
        Some(Self { edges, lines, sign })
    }

    fn at(&self, x: f32) -> f32 {
        let last = self.edges.len() - 1;
        let slab = self.edges.partition_point(|edge| *edge <= x).clamp(1, last) - 1;
        let width = self.edges[slab + 1] - self.edges[slab];
        let within = if width > 0. {
            ((x - self.edges[slab]) / width).clamp(0., 1.)
        } else {
            0.
        };
        self.lines[slab] + (self.lines[slab + 1] - self.lines[slab]) * within
    }

    /// The part of a closed polygon on the near side of the line, where the
    /// contour runs, or on the far side.
    fn part(&self, polygon: &[Point], near: bool, budget: &mut Budget) -> Result<Vec<Point>> {
        let polygon = split(polygon, &self.edges[1..self.edges.len() - 1], budget)?;
        let facing = if near { self.sign } else { -self.sign };
        // The line is straight between its edges and so is every edge of
        // the polygon, so the side changes evenly along each one.
        let sides: Vec<f32> = polygon
            .iter()
            .map(|point| (self.at(point.x) - point.y) * facing)
            .collect();
        if sides.iter().all(|side| *side >= 0.) {
            return Ok(polygon);
        }
        let mut kept: Vec<(Point, bool)> = Vec::new();
        for (index, a) in polygon.iter().enumerate() {
            let next = (index + 1) % polygon.len();
            let (b, from, to) = (polygon[next], sides[index], sides[next]);
            if (from >= 0.) != (to >= 0.) {
                budget.spend(1., 0.)?;
                let share = from / (from - to);
                kept.push((
                    Point::new(a.x + (b.x - a.x) * share, a.y + (b.y - a.y) * share),
                    true,
                ));
            }
            if to >= 0. {
                kept.push((b, false));
            }
        }
        // Between the place where the outline leaves this side and the
        // place where it returns, the part follows the line.
        let mut out = Vec::with_capacity(kept.len());
        for (index, (point, leaves)) in kept.iter().enumerate() {
            out.push(*point);
            let (next, returns) = kept[(index + 1) % kept.len()];
            if *leaves && returns {
                let (low, high) = (point.x.min(next.x), point.x.max(next.x));
                let passed = self.edges.partition_point(|edge| *edge <= low)
                    ..self.edges.partition_point(|edge| *edge < high);
                budget.spend(passed.len() as f64, 0.)?;
                let line = passed.map(|edge| Point::new(self.edges[edge], self.lines[edge]));
                if point.x <= next.x {
                    out.extend(line);
                } else {
                    out.extend(line.rev());
                }
            }
        }
        Ok(out)
    }
}

/// Project the edges inside a collapsed slab onto the artwork's y axis.
/// The runs on either side already sweep their end columns, including
/// ink spanning the slab. Any additional ink must meet an outline edge
/// strictly inside it. Ignore the cuts themselves since they can connect
/// disjoint parts of a clipped polygon.
fn projected_ink(slab: &[Vec<Point>], low: f32, high: f32) -> Vec<[f32; 2]> {
    let mut spans = Vec::new();
    for polygon in slab {
        for (index, a) in polygon.iter().enumerate() {
            let b = polygon[(index + 1) % polygon.len()];
            if a.y != b.y && a.x.max(b.x) > low && a.x.min(b.x) < high {
                spans.push([a.y.min(b.y), a.y.max(b.y)]);
            }
        }
    }
    spans.sort_unstable_by(|a, b| a[0].total_cmp(&b[0]));
    let mut merged: Vec<[f32; 2]> = Vec::new();
    for [from, to] in spans {
        if let Some(last) = merged.last_mut()
            && from <= last[1]
        {
            last[1] = last[1].max(to);
        } else {
            merged.push([from, to]);
        }
    }
    merged
}

/// Fit one copy of the artwork to the contour.
///
/// Artwork x maps to distance: x / artwork width is the fraction of the
/// contour's length. Artwork y maps to a signed offset along the normal,
/// scaled so the artwork height spans the width there. The normal is the tangent
/// turned a quarter turn from +x toward +y, so a straight contour along +x
/// reproduces the artwork. Coverage is the image of the ink: where a tight
/// bend folds the artwork over itself the folded part still counts. A
/// corner is the limit of a round bend, so the artwork column at the corner
/// turns about the vertex.
///
/// The parts of the mark overlap and never merely share an edge. A fill
/// loses coverage along an edge that two parts share, and more where many
/// parts meet at one point.
fn stretch<'a>(
    (out, tone): (&mut PathBuilder, Option<&mut ToneGeometry<'a>>),
    art: &Art,
    outline: &Path,
    contour: ContourMeasure,
    fit: Fit<'a>,
    budget: &mut Budget,
    footprint: bool,
) -> Result<()> {
    let length = contour.length();
    let stride = STEP / fit.scale();
    let corners = corners(&contour, &fit);
    // Each run keeps a section for each STEP of its length.
    let points = polygon_points(outline, stride, true);
    let runs = corners.len() as f64 + 1.;
    budget.spend(points + f64::from(length / STEP) + runs, 0.)?;
    let mut polygons = art.polygons(outline, stride, true);
    if let Some(window) = fit.reveal {
        // Resolve the cut in artwork space. A later pass at a crossing
        // cannot fill the empty channels in an earlier one. Tone limits
        // are applied to the texture, so its footprint uses a straight cut.
        let window = if footprint {
            window.without_tip()
        } else {
            window
        };
        let rings: Vec<Vec<[f64; 2]>> = polygons
            .into_iter()
            .map(|ring| {
                ring.into_iter()
                    .map(|p| [f64::from(p.x), f64::from(p.y)])
                    .collect()
            })
            .collect();
        let clipped = window.clip(&rings).map_err(anyhow::Error::msg)?;
        polygons = Vec::with_capacity(clipped.len());
        // Clipping can introduce a long edge between two bristles.
        // Sample it at the same spacing as the original bent outline.
        let stride = f64::from(stride);
        for ring in clipped {
            let mut polygon = Vec::new();
            for (&a, &b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
                let dx = (b[0] - a[0]).abs();
                let steps = if dx > 1.01 * stride {
                    (dx / stride).ceil()
                } else {
                    1.
                };
                budget.spend(steps, 0.)?;
                for i in 0..steps as usize {
                    let t = i as f64 / steps;
                    let [x, y] = std::array::from_fn(|j| (a[j] + t * (b[j] - a[j])) as f32);
                    polygon.push(Point::new(x, y));
                }
            }
            polygons.push(polygon);
        }
    }
    let place = |at: Point, tangent: Point, offset: f32| {
        Point::new(at.x - tangent.y * offset, at.y + tangent.x * offset)
    };
    let knots = fit.knots();
    let artwork_knots: Vec<f32> = knots.iter().map(|&knot| fit.x(knot)).collect();
    let mut mesh_runs = Vec::new();
    if tone.is_some() {
        mesh_runs.reserve(corners.len() + 1);
    }
    // The path of a column point as the column turns about a corner, from
    // one share of the turn to another.
    let steps = |corner: &Corner, offset: f32| {
        ((corner.turn.abs() / (8. * CHORD / offset.abs()).sqrt()).ceil() as usize).max(1)
    };
    let sweep = |corner: &Corner, offset: f32, from: f32, to: f32| -> Vec<Point> {
        if offset == 0. {
            return vec![corner.vertex];
        }
        let steps = steps(corner, offset);
        let normal = Point::new(-corner.before.y, corner.before.x);
        (0..=steps)
            .map(|step| {
                let share = from + (to - from) * step as f32 / steps as f32;
                let (sin, cos) = (corner.turn * share).sin_cos();
                Point::new(
                    corner.vertex.x + offset * (normal.x * cos - normal.y * sin),
                    corner.vertex.y + offset * (normal.x * sin + normal.y * cos),
                )
            })
            .collect()
    };

    // Between corners the fit is smooth. Cut the artwork into one slab per
    // smooth run so that no outline edge bridges a corner.
    let mut cuts = vec![0.];
    cuts.extend(corners.iter().map(|corner| corner.at));
    cuts.push(length);
    let mut boundaries: Vec<_> = cuts.iter().map(|at| fit.x(*at)).collect();
    // If the protected ends meet exactly on a turn, give the collapsed
    // middle its own slab. The next run starts at the far side of it.
    let ([_, tail], [near, far]) = fit.middle;
    let collapsed = corners
        .iter()
        .position(|corner| near == far && near == corner.at);
    if let Some(index) = collapsed {
        boundaries.insert(index + 2, tail);
    }
    // Rounding at a protected end must not reverse adjacent cuts.
    for i in 1..boundaries.len() {
        boundaries[i] = boundaries[i].max(boundaries[i - 1]);
    }
    let slabs = cut_runs(polygons, &boundaries, budget)?;
    if let Some(index) = collapsed.filter(|&i| corners[i].sweep) {
        let corner = &corners[index];
        let middle = index + 1;
        let spans = projected_ink(&slabs[middle], boundaries[middle], boundaries[middle + 1]);
        for [a, b] in spans {
            let (a, b) = (fit.offset(corner.at, a), fit.offset(corner.at, b));
            // Each side of the centerline sweeps a separate positive sector.
            for (from, to) in [(a, b.min(0.)), (a.max(0.), b)] {
                if from >= to {
                    continue;
                }
                budget.spend(
                    2. + steps(corner, from) as f64 + steps(corner, to) as f64,
                    0.,
                )?;
                let mut sector = sweep(corner, from, 0., 1.);
                sector.extend(sweep(corner, to, 1., 0.));
                if (from + to) * corner.turn > 0. {
                    sector.reverse();
                }
                out.add_polygon(&sector, true);
            }
        }
    }
    for (run, ends) in cuts.windows(2).enumerate() {
        let entering = run.checked_sub(1).map(|index| &corners[index]);
        let leaving = corners.get(run);
        let slab = run + usize::from(collapsed.is_some_and(|index| run > index));
        let (low, high) = (boundaries[slab], boundaries[slab + 1]);
        let lay = |out: &mut PathBuilder,
                   points: &[Point],
                   reverse: bool,
                   budget: &mut Budget|
         -> Result<()> {
            if points.len() < 3 {
                return Ok(());
            }
            let mut mapped = Vec::with_capacity(points.len());
            // A vertical edge lays many offsets on the same contour frame.
            let mut previous = None;
            for (index, point) in points.iter().enumerate() {
                // The corner whose column this vertex lies on, and the
                // shares of its turn at this run's side and at the other.
                // A cut just shy of the column in artwork coordinates can
                // land exactly on it in path distance. Keep this run's tangent.
                let distance = fit.distance(point.x).clamp(0., length);
                let (corner, home, away) = match (entering, leaving) {
                    (Some(corner), _)
                        if point.x <= low || (!corner.sweep && distance <= corner.at) =>
                    {
                        (corner, 1., 0.)
                    }
                    (_, Some(corner))
                        if point.x >= high || (!corner.sweep && distance >= corner.at) =>
                    {
                        (corner, 0., 1.)
                    }
                    _ => {
                        let frame = match previous {
                            Some((d, frame)) if d == distance.to_bits() => frame,
                            _ => {
                                let frame = contour.pos_tan(distance);
                                previous = Some((distance.to_bits(), frame));
                                frame
                            }
                        };
                        if let Some((at, tangent)) = frame {
                            mapped.push(place(at, tangent, fit.offset(distance, point.y)));
                        }
                        continue;
                    }
                };
                let facing = if home == 0. {
                    corner.before
                } else {
                    corner.after
                };
                if !corner.sweep {
                    // A width step on a cut has only the selected side.
                    let [before, after] = fit.tone_samples(corner.at);
                    let width = if home == 0. { before } else { after }.width;
                    let offset = (point.y / fit.size[1] - 0.5) * width;
                    mapped.push(place(corner.vertex, facing, offset));
                    continue;
                }
                mapped.push(place(corner.vertex, facing, fit.offset(corner.at, point.y)));
                let next = points[(index + 1) % points.len()];
                if (home == 0. && next.x < high) || (home == 1. && next.x > low) {
                    continue;
                }
                // An edge along the column. The column turns about the
                // vertex, and each side of the center line sweeps a sector.
                let (first, last) = (
                    fit.offset(corner.at, point.y),
                    fit.offset(corner.at, next.y),
                );
                let halves = if first * last < 0. {
                    vec![(first, 0.), (0., last)]
                } else {
                    vec![(first, last)]
                };
                for (half, (from, to)) in halves.into_iter().enumerate() {
                    if half > 0 {
                        mapped.push(corner.vertex);
                    }
                    if from == to {
                        continue;
                    }
                    budget.spend(
                        2. + steps(corner, from) as f64 + steps(corner, to) as f64,
                        0.,
                    )?;
                    let mut sector = sweep(corner, from, home, away);
                    sector.extend(sweep(corner, to, away, home));
                    // The sweep runs forward on the outside of the turn and
                    // backward on the inside. A sector that runs the way
                    // its part does joins the part, so that the next run's
                    // part overlaps it. The others stand alone.
                    let outside = (from + to) * corner.turn < 0.;
                    if outside != reverse {
                        mapped.extend_from_slice(&sector[1..sector.len() - 1]);
                    } else {
                        if !outside {
                            sector.reverse();
                        }
                        let sector = straighten(&sector);
                        if sector.len() >= 3 {
                            out.add_polygon(&sector, true);
                        }
                    }
                }
            }
            if reverse {
                mapped.reverse();
            }
            let mapped = straighten(&mapped);
            if mapped.len() >= 3 {
                out.add_polygon(&mapped, true);
            }
            Ok(())
        };

        let sections = sections(&contour, ends[0], ends[1], fit.widest());
        if tone.is_some() {
            // Keep distances before mapping to artwork x. A collapsed slice
            // cannot be inverted. Never make triangles for a hidden interval.
            let lo = ends[0].max(fit.visible[0]);
            let hi = ends[1].min(fit.visible[1]);
            let mut stations = Vec::new();
            if hi > lo {
                stations.reserve(sections.len() + 1);
                stations.extend([lo, hi]);
                stations.extend(
                    sections
                        .iter()
                        .map(|s| s.to)
                        .filter(|&at| at > lo && at < hi),
                );
                stations.extend(knots.iter().copied().filter(|&at| at > lo && at < hi));
                stations.sort_by(f32::total_cmp);
                stations.dedup();
            }
            mesh_runs.push(stations);
        }
        // A vertex at every seam keeps the fitted edges short where the run
        // bends, and one at every knot of the width keeps its corners.
        let mut seams: Vec<f32> = sections[1..]
            .iter()
            .map(|section| fit.x(section.from))
            .chain(
                artwork_knots
                    .iter()
                    .copied()
                    .filter(|knot| *knot > low && *knot < high),
            )
            .collect();
        seams.sort_by(f32::total_cmp);
        seams.dedup();
        let folds: Vec<Fold> = [1., -1.]
            .into_iter()
            .filter_map(|sign| Fold::new(&sections, &fit, sign))
            .collect();
        for polygon in &slabs[slab] {
            let whole = split(polygon, &seams, budget)?;
            if whole.len() < 3 {
                continue;
            }
            // Beyond a fold the fit turns the artwork over. Reverse that
            // part so it adds to what it lands on.
            if folds.is_empty() {
                lay(out, &whole, false, budget)?;
                continue;
            }
            let mut body = whole.clone();
            for fold in &folds {
                let turned = fold.part(&whole, false, budget)?;
                lay(out, &turned, true, budget)?;
                body = fold.part(&body, true, budget)?;
            }
            lay(out, &body, false, budget)?;
        }
    }
    if let Some(tone) = tone {
        tone.pieces.push(TonePiece {
            contour,
            fit,
            stations: Rc::new(Stations {
                corners,
                runs: mesh_runs,
            }),
        });
    }
    Ok(())
}

/// Scale the whole copy to the stroke width. Its tangent comes from the
/// authored contour even when the trim ends in the middle of a turn.
fn scatter(
    (out, mut copies): (&mut PathBuilder, Option<&mut Vec<Matrix>>),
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
            copies.push(matrix);
        }
        for polygon in &polygons {
            let mut placed = vec![Point::default(); polygon.len()];
            matrix.map_points(&mut placed, polygon);
            out.add_polygon(&placed, true);
        }
    }
    Ok(())
}

/// The points and clips one brushed stroke has spent, against `POINTS` and
/// `CLIPS`.
#[derive(Clone, Copy, Default)]
struct Budget {
    points: f64,
    clips: f64,
}

impl Budget {
    fn spend(&mut self, points: f64, clips: f64) -> Result<()> {
        self.points += points;
        self.clips += clips;
        // A count that is not a number passes neither test.
        ensure!(
            self.points <= POINTS && self.clips <= CLIPS,
            "a brushed stroke needs too many points"
        );
        Ok(())
    }
}

/// How many points `polygons` makes from an outline, counted without
/// making them.
fn polygon_points(outline: &Path, stride: f32, split_lines: bool) -> f64 {
    let mut count = 0.;
    for contour in ContourMeasureIter::new(outline, true, Some(4.)) {
        let mut from = 0.;
        for verb in contour.verbs() {
            let to = verb.distance();
            count += if verb.verb() == PathVerb::Line && !split_lines {
                1.
            } else {
                f64::from(((to - from) / stride).ceil().max(1.))
            };
            from = to;
        }
    }
    count
}

/// Closed polygons of an outline, one per contour. A fill closes a contour
/// that is left open. Curves have no edge longer than `stride`, and neither
/// do lines when `split_lines` is set. Every vertex between two path
/// segments is kept, so sharp tips survive.
fn polygons(outline: &Path, stride: f32, split_lines: bool) -> Vec<Vec<Point>> {
    let mut polygons = Vec::new();
    for contour in ContourMeasureIter::new(outline, true, Some(4.)) {
        let mut points = Vec::new();
        let mut from = 0.;
        for verb in contour.verbs() {
            let to = verb.distance();
            let pieces = if verb.verb() == PathVerb::Line && !split_lines {
                1
            } else {
                ((to - from) / stride).ceil().max(1.) as usize
            };
            // A measured line consists of one segment. Its interior needs
            // neither another segment search nor a normalized tangent.
            // At a join (even by rounding) the preceding verb owns the point.
            let line = match verb.points() {
                &[a, b] if verb.verb() == PathVerb::Line => Some((a, b - a)),
                _ => None,
            };
            for piece in 0..pieces {
                let distance = from + (to - from) * piece as f32 / pieces as f32;
                if let Some((a, delta)) = line
                    && distance > from
                    && distance <= to
                {
                    points.push(a + delta * ((distance - from) / (to - from)));
                } else if let Some((point, _)) = contour.pos_tan(distance) {
                    points.push(point);
                }
            }
            from = to;
        }
        polygons.push(points);
    }
    polygons
}

/// Twice-signed area is positive for a polygon that runs clockwise on a
/// y-down canvas.
fn area(polygon: &[Point]) -> f32 {
    let mut sum = 0.;
    for (index, a) in polygon.iter().enumerate() {
        let b = polygon[(index + 1) % polygon.len()];
        sum += a.x * b.y - b.x * a.y;
    }
    sum
}

/// Whether a closed polygon encloses a point, by the even-odd rule.
fn contains(polygon: &[Point], point: Point) -> bool {
    let mut inside = false;
    for (index, a) in polygon.iter().enumerate() {
        let b = polygon[(index + 1) % polygon.len()];
        if (a.y > point.y) != (b.y > point.y)
            && point.x < a.x + (b.x - a.x) * (point.y - a.y) / (b.y - a.y)
        {
            inside = !inside;
        }
    }
    inside
}

/// Visit each directed edge once, sending it only to the runs it meets.
/// Entries and exits lie exactly on the cut, so connecting them in the
/// winding order of the source polygon closes each clipped polygon. A
/// point on a cut belongs to both neighbors, including a vertical edge.
fn cut_runs(
    polygons: Vec<Vec<Point>>,
    cuts: &[f32],
    budget: &mut Budget,
) -> Result<Vec<Vec<Vec<Point>>>> {
    let count = cuts.len() - 1;
    if count == 1
        && polygons
            .iter()
            .flatten()
            .all(|p| p.x >= cuts[0] && p.x <= cuts[1])
    {
        return Ok(vec![polygons]);
    }
    let mut slabs = vec![Vec::new(); count];
    let mut owner = vec![None; count];
    for (id, polygon) in polygons.into_iter().enumerate() {
        let mut touched = Vec::new();
        let (mut left, mut right) = (f32::INFINITY, f32::NEG_INFINITY);
        for (index, &a) in polygon.iter().enumerate() {
            let b = polygon[(index + 1) % polygon.len()];
            left = left.min(a.x);
            right = right.max(a.x);
            let first = cuts[1..].partition_point(|x| *x < a.x.min(b.x));
            let end = cuts[..count].partition_point(|x| *x <= a.x.max(b.x));
            if first >= end {
                continue;
            }
            budget.spend(0., (end - first) as f64)?;
            let crossing = |a: Point, b: Point, x| {
                Point::new(x, a.y + (b.y - a.y) * ((x - a.x) / (b.x - a.x)))
            };
            for run in first..end {
                let (low, high) = (cuts[run], cuts[run + 1]);
                let slab = &mut slabs[run];
                if owner[run] != Some(id) {
                    slab.push(Vec::new());
                    owner[run] = Some(id);
                    touched.push(run);
                }
                let part = slab.last_mut().unwrap();
                // Cut the low end first, including when the edge spans
                // both cuts. Keep the same rounding as successive clips.
                let start = if a.x < low { crossing(a, b, low) } else { a };
                let finish = if b.x < low { crossing(a, b, low) } else { b };
                if a.x < low {
                    budget.spend(1., 0.)?;
                    part.push(start);
                }
                if a.x > high || b.x > high {
                    budget.spend(1., 0.)?;
                    part.push(crossing(start, finish, high));
                }
                if b.x <= high {
                    // A vertex right on a cut already belongs to the
                    // preceding run. Charge each extra copy, including
                    // when several cuts round to the same coordinate.
                    if b.x < low || (run > 0 && b.x == low) {
                        budget.spend(1., 0.)?;
                    }
                    part.push(finish);
                }
            }
        }
        // Straightening opens a polygon at its first vertex. Preserve
        // that choice: each clipping pass which changes the polygon starts
        // with the first edge's output rather than its starting vertex.
        for run in touched {
            let part = slabs[run].last_mut().unwrap();
            let (low, high) = (cuts[run], cuts[run + 1]);
            match (left < low, right > high) {
                (false, false) => part.rotate_right(1),
                (true, true) => {
                    let first = if polygon[0].x < low {
                        // The first point surviving the low cut is an entry.
                        1
                    } else {
                        let (a, b) = (polygon[0].x <= high, polygon[1].x <= high);
                        usize::from(a != b) + usize::from(b)
                    };
                    part.rotate_left(first);
                }
                _ => {}
            }
        }
    }
    Ok(slabs)
}

/// Last maximum by rounded SkPoint length. Walk backwards so equal lengths
/// never win, including unequal squares that round to the same square root.
fn farthest(span: std::ops::Range<usize>, offset: impl Fn(usize) -> Point) -> Option<(f32, usize)> {
    let mut largest = -1.;
    let mut best = None;
    for index in span.rev() {
        let v = offset(index);
        let square = v.dot(v);
        if square <= largest {
            continue;
        }
        let length = if square.is_finite() {
            largest = square;
            square.sqrt()
        } else {
            // Skia widens overflowing products before taking the root.
            v.length()
        };
        if best.is_none_or(|(max, _)| length.total_cmp(&max).is_gt()) {
            best = Some((length, index));
        }
    }
    best
}

/// Drop the vertices of a closed polygon that stray less than half of `CHORD`
/// from the line between the vertices kept around them. A fit places many
/// vertices on a straight stretch, and an outline of many short edges fills
/// less evenly than one of few long ones.
fn straighten(polygon: &[Point]) -> Vec<Point> {
    let count = polygon.len();
    if count < 4 {
        return polygon.to_vec();
    }
    // Open the ring at its first vertex and at the one farthest from it.
    let (_, far) = farthest(1..count, |i| polygon[i] - polygon[0]).unwrap();
    let mut kept = vec![false; count];
    (kept[0], kept[far]) = (true, true);
    let mut spans = vec![(0, far), (far, count)];
    while let Some((from, to)) = spans.pop() {
        let (first, last) = (polygon[from], polygon[to % count]);
        let along = last - first;
        let reach = along.dot(along);
        let worst = farthest(from + 1..to, |index| {
            let delta = polygon[index] - first;
            let share = if reach > 0. {
                (delta.dot(along) / reach).clamp(0., 1.)
            } else {
                0.
            };
            delta - along * share
        });
        if let Some((distance, index)) = worst
            && distance > CHORD / 2.
        {
            kept[index] = true;
            spans.extend([(from, index), (index, to)]);
        }
    }
    polygon
        .iter()
        .zip(kept)
        .filter_map(|(point, kept)| kept.then_some(*point))
        .collect()
}

/// Give a closed polygon a vertex wherever an edge crosses one of the lines
/// of constant x, listed in rising order.
fn split(polygon: &[Point], lines: &[f32], budget: &mut Budget) -> Result<Vec<Point>> {
    if polygon.is_empty() || lines.is_empty() {
        return Ok(polygon.to_vec());
    }
    let mut out = Vec::with_capacity(polygon.len());
    // Adjacent edges share an endpoint. Keep its lower bound and walk
    // only the lines encountered along the next edge, in either direction.
    let mut at = lines.partition_point(|line| *line < polygon[0].x);
    for (a, b) in polygon.iter().zip(polygon.iter().cycle().skip(1)) {
        out.push(*a);
        let start = at;
        while at < lines.len() && lines[at] < b.x {
            at += 1;
        }
        while at > 0 && lines[at - 1] >= b.x {
            at -= 1;
        }
        let (mut low, high) = (start.min(at), start.max(at));
        // Both endpoints are already in the polygon.
        while low < high && lines[low] == a.x.min(b.x) {
            low += 1;
        }
        if low == high {
            continue;
        }
        let crossed = &lines[low..high];
        budget.spend(crossed.len() as f64, 0.)?;
        let cut = |line: &f32| Point::new(*line, a.y + (b.y - a.y) * (*line - a.x) / (b.x - a.x));
        if a.x < b.x {
            out.extend(crossed.iter().map(cut));
        } else {
            out.extend(crossed.iter().rev().map(cut));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod cases;

#[cfg(test)]
mod tests {
    use super::*;
    use nothing_format::ncf::curve::{curve, ellipse};

    fn artwork(width: f32, height: f32, body: &str) -> Art {
        Art::parse(&format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}">{body}</svg>"#
        ))
        .unwrap()
    }

    fn fitted(art: &Art, kind: Kind, pieces: &str, width: f32) -> Path {
        profiled(art, kind, pieces, width, None)
    }

    fn profiled(
        art: &Art,
        kind: Kind,
        pieces: &str,
        width: f32,
        stops: Option<&[[f32; 2]]>,
    ) -> Path {
        brushed(art, kind, pieces, width, stops, [0., 0.])
    }

    fn brushed(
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
    const ENDS: &str = r#"<path d="M0 0H10V8H90V4H100V16H90V12H10V20H0Z"/>"#;

    #[test]
    fn progressive_reveal_keeps_gaps_and_delays_shorter_bristles() -> Result<()> {
        // Original CC0 strip with a paper gap and a shorter upper bristle.
        let art = Artwork::Ink(artwork(
            100.,
            20.,
            r#"<path fill-rule="evenodd" d="M0 0H90V10H100V20H0Z M35 2H45V18H35Z"/>"#,
        ));
        let route = Path::from_svg("M0 40H100").unwrap();
        let mut brush = Brush {
            art: &art,
            kind: Kind::Progressive,
            profile: None,
            ends: [0., 20.],
        };
        let at =
            |brush: &Brush<'_>, start, end| coverage(brush, &route, 20., 1., Some([start, end]));
        let first = at(&brush, 0., 0.05)?;
        assert!(!covers(&first, 3., 35.) && covers(&first, 3., 45.));
        let half = at(&brush, 0., 0.5)?;
        assert!(!covers(&half, 40., 45.));
        assert!(!covers(&half, 48., 35.) && covers(&half, 48., 45.));
        let later = at(&brush, 0.2, 0.7)?;
        assert!(!covers(&later, 10., 35.) && covers(&later, 48., 35.));
        assert!(!covers(&later, 40., 45.));
        assert_eq!(
            at(&brush, 0., 1.)?,
            coverage(&brush, &route, 20., 1., None)?
        );
        brush.ends = [0., 0.];
        let flat = at(&brush, 0., 0.5)?;
        assert!(covers(&flat, 48., 35.) && !covers(&flat, 52., 35.));
        Ok(())
    }

    #[test]
    fn progressive_keeps_the_full_profile_but_only_sweeps_interior_corners() -> Result<()> {
        let art = Artwork::Ink(artwork(100., 20., BOX));
        let brush = Brush {
            art: &art,
            kind: Kind::Progressive,
            profile: Some(Profile {
                stops: vec![[0., 0.5], [0.5, 2.], [1., 0.5]],
            }),
            ends: [0.; 2],
        };
        let route = Path::from_svg("M20 100H100V180").unwrap();
        let half = coverage(&brush, &route, 20., 1., Some([0., 0.5]))?;
        // The arriving strip has the full swell, but has not turned.
        assert!(covers(&half, 96., 85.) && !covers(&half, 110., 90.));
        assert!(!covers(&half, 60., 84.) && !covers(&half, 100., 125.));
        let rest = coverage(&brush, &route, 20., 1., Some([0.5, 1.]))?;
        assert!(covers(&rest, 115., 104.) && !covers(&rest, 110., 90.));
        let across = coverage(&brush, &route, 20., 1., Some([0.49, 0.51]))?;
        assert!(covers(&across, 110., 90.));
        Ok(())
    }

    #[test]
    fn progressive_decimal_cuts_end_on_the_selected_side_of_the_turn() -> Result<()> {
        let art = Artwork::Ink(artwork(100., 20., BOX));
        let brush = Brush {
            art: &art,
            kind: Kind::Progressive,
            profile: None,
            ends: [0.; 2],
        };
        for (d, at) in [
            ("M-65.8 0H0V74.2", 0.47),
            ("M-67.2 0H0V72.8", 0.48),
            ("M-67.9 0H0V72.1", 0.485),
        ] {
            let route = Path::from_svg(d).unwrap();
            let draw = |range| coverage(&brush, &route, 48., 1., Some(range));
            let before = draw([0., at])?;
            let after = draw([at, 1.])?;
            assert!(
                covers(&before, -1., -18.) && !covers(&before, 10., -10.),
                "{d}"
            );
            assert!(covers(&after, 18., 1.) && !covers(&after, 10., -10.), "{d}");
            assert!(covers(&draw([0., at + 0.001])?, 10., -10.), "{d}");
            assert!(covers(&draw([at - 0.001, 1.])?, 10., -10.), "{d}");
        }
        Ok(())
    }

    #[test]
    fn protected_ends_keep_their_proportions() {
        let art = artwork(100., 20., ENDS);
        // At width 40 one unit of artwork spans 2 across, so each end is 20
        // long, and the middle stretches 80 units of artwork over 260.
        let mark = brushed(&art, Kind::Stretch, "M20 40H320", 40., None, [10., 10.]);
        assert!(covers(&mark, 30., 58.) && covers(&mark, 30., 22.));
        assert!(covers(&mark, 45., 43.) && !covers(&mark, 45., 47.));
        assert!(covers(&mark, 310., 50.) && !covers(&mark, 310., 54.));
        // Without slices the head is 30 long.
        let plain = fitted(&art, Kind::Stretch, "M20 40H320", 40.);
        assert!(covers(&plain, 45., 58.));
        // An unprotected tail stretches with the middle.
        let head = brushed(&art, Kind::Stretch, "M20 40H320", 40., None, [10., 0.]);
        assert!(covers(&head, 295., 50.) && !covers(&mark, 295., 50.));
    }

    #[test]
    fn short_pieces_shrink_both_ends_alike() {
        let art = artwork(100., 20., ENDS);
        // The ends would take 40 of a piece 30 long, so each takes 15 and
        // nothing is left between them. Across, the scale is unchanged.
        let mark = brushed(&art, Kind::Stretch, "M20 40H50", 40., None, [10., 10.]);
        assert!(covers(&mark, 30., 58.) && covers(&mark, 34., 58.));
        assert!(covers(&mark, 40., 50.) && !covers(&mark, 40., 54.));
        assert!(!covers(&mark, 36., 58.));
    }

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

    #[test]
    fn a_profile_is_linear_between_stops_and_holds_beyond_them() {
        let profile = Profile {
            stops: vec![[0.2, 0.5], [0.6, 1.5], [0.6, 0.5], [1., 1.]],
        };
        let near = |fraction: f32, multiple: f32| (profile.at(fraction) - multiple).abs() < 1e-5;
        assert!(near(0., 0.5) && near(0.2, 0.5) && near(0.4, 1.));
        // Two stops at one fraction: the width arrives at the first and
        // leaves at the last.
        assert!(near(0.599, 1.4975) && near(0.6, 0.5) && near(0.8, 0.75) && near(1., 1.));
        assert!((profile.widest() - 1.5).abs() < 1e-6);
    }

    #[test]
    fn a_profile_sets_the_width_along_the_piece() {
        let art = artwork(100., 20., BOX);
        // From nothing at the start to twice the width at the end.
        let mark = profiled(
            &art,
            Kind::Stretch,
            "M0 0H200",
            20.,
            Some(&[[0., 0.], [1., 2.]]),
        );
        // At x = 100 the width is 20, 10 to a side.
        assert!(covers(&mark, 100., 9.) && covers(&mark, 100., -9.));
        assert!(!covers(&mark, 100., 11.) && !covers(&mark, 100., -11.));
        // At x = 150 it is 30, and at x = 10 it is 2.
        assert!(covers(&mark, 150., 14.) && !covers(&mark, 150., 16.));
        assert!(covers(&mark, 10., 0.5) && !covers(&mark, 10., 1.5));
        // A knot in the middle of a run is kept as a corner of the mark.
        let peak = profiled(
            &art,
            Kind::Stretch,
            "M0 0H200",
            20.,
            Some(&[[0., 0.], [0.5, 2.], [1., 0.]]),
        );
        assert!(covers(&peak, 100., 19.5) && covers(&peak, 90., 17.5) && !covers(&peak, 90., 18.5));
    }

    #[test]
    fn a_profile_turns_with_the_column_at_a_corner() {
        let art = artwork(100., 20., BOX);
        // Width 12 at the ends, rising to 24 at the corner, 60 along.
        let mark = profiled(
            &art,
            Kind::Stretch,
            "M0 0H60V40",
            12.,
            Some(&[[0., 1.], [0.6, 2.], [1., 1.]]),
        );
        // The outside of the turn is a quarter disc of radius 12.
        assert!(covers(&mark, 68., -8.) && !covers(&mark, 69.5, -9.5));
        // At x = 10 the width has grown by a sixth, to 14.
        assert!(covers(&mark, 10., 6.5) && !covers(&mark, 10., 7.5));
    }

    fn covers(path: &Path, x: f32, y: f32) -> bool {
        path.contains((x, y))
    }

    const BOX: &str = r#"<path d="M0 0H100V20H0Z"/>"#;

    #[test]
    fn section_boundaries_are_sampled_once() {
        let mut visits = Vec::new();
        let straight = sample_sections(3., 5., 8., |s| {
            visits.push(s);
            Some((Point::new(s, 0.), Point::new(1., 0.)))
        });
        assert_eq!(visits, [3.0005, 3.5, 4., 4.5, 4.9995]);
        assert_eq!(straight.len(), 1);
        assert_eq!([straight[0].from, straight[0].to], [3., 5.]);

        visits.clear();
        let turn = sample_sections(0., STEP, 8., |s| {
            visits.push(s);
            let (sin, cos) = s.sin_cos();
            Some((Point::new(cos, sin), Point::new(-sin, cos)))
        });
        assert!(turn.len() > 1);
        assert_eq!(visits.len(), turn.len() + 1);
        for part in turn {
            let offsets = part.fold.expect("normals meet at the center");
            assert!(offsets.iter().all(|d| (*d - 1.).abs() < 1e-5));
        }
    }

    #[test]
    fn a_full_box_paints_the_plain_band_with_butt_ends() {
        let art = artwork(100., 20., BOX);
        let mark = fitted(&art, Kind::Stretch, "M10 30H210", 12.);
        assert!(covers(&mark, 110., 35.5) && covers(&mark, 110., 24.5));
        assert!(!covers(&mark, 110., 36.5) && !covers(&mark, 110., 23.5));
        assert!(covers(&mark, 10.5, 30.) && covers(&mark, 209.5, 30.));
        assert!(!covers(&mark, 9.5, 30.) && !covers(&mark, 210.5, 30.));
    }

    #[test]
    fn the_whole_artwork_is_fitted_to_the_piece() {
        // A taper from the full height at its start to a point at its end.
        let art = artwork(100., 20., r#"<path d="M0 0L100 10L0 20Z"/>"#);
        let half = fitted(&art, Kind::Stretch, "M0 0H100", 20.);
        let whole = fitted(&art, Kind::Stretch, "M0 0H200", 20.);
        // Half way along either piece the taper is half as tall.
        assert!(covers(&half, 50., 4.5) && !covers(&half, 50., 5.5));
        assert!(covers(&whole, 100., 4.5) && !covers(&whole, 100., 5.5));
        // The same point changes as the piece grows.
        assert!(!covers(&half, 50., 7.) && covers(&whole, 50., 7.));
        assert!(covers(&half, 99., 0.) && !covers(&half, 101., 0.));
    }

    #[test]
    fn a_corner_turns_the_artwork_column_about_the_vertex() {
        let art = artwork(100., 20., BOX);
        let mark = fitted(&art, Kind::Stretch, "M0 0H60V40", 12.);
        // The outside of the turn is round, as a round join is.
        assert!(covers(&mark, 64., -4.) && !covers(&mark, 65.5, -5.5));
        assert!(covers(&mark, 57., 3.) && covers(&mark, 30., 5.5) && covers(&mark, 65.5, 20.));
        assert!(!covers(&mark, 30., 6.5) && !covers(&mark, 60., 40.5));

        // A rail along the inside edge keeps its distance from the vertex
        // through the turn.
        let rail = artwork(100., 20., r#"<path d="M0 18H100V20H0Z"/>"#);
        let mark = fitted(&rail, Kind::Stretch, "M0 0H60V40", 12.);
        assert!(covers(&mark, 30., 5.4) && covers(&mark, 54.6, 20.));
        assert!(covers(&mark, 56.18, 3.82));
        assert!(!covers(&mark, 58., 2.) && !covers(&mark, 64., -4.));
    }

    #[test]
    fn folded_artwork_adds_to_what_it_lands_on() {
        // A circle of radius 10 stroked 60 wide: the inner half of the
        // artwork crosses the center and lands on the far side.
        let art = artwork(100., 20., BOX);
        let mark = fitted(
            &art,
            Kind::Stretch,
            "M60 50A10 10 0 0 1 40 50A10 10 0 0 1 60 50Z",
            60.,
        );
        // The lap's two ends lie along y = 50 to the right of the center,
        // and a point on an edge has no side. Probe beside them.
        for (x, y) in [(50., 50.), (55., 55.), (50., 65.), (88., 51.), (50., 11.)] {
            assert!(covers(&mark, x, y), "({x}, {y})");
        }
        assert!(!covers(&mark, 91., 51.) && !covers(&mark, 50., 9.));
    }

    #[test]
    fn line_samples_match_measured_positions_including_joins() {
        let path =
            Path::from_svg("M0 0H127V19H0Z M4.3 2.1L37.2 9.4Q30 0 42 22L0.2 0.7Z M0 0H4096V0.003")
                .unwrap();
        let bits = |p: Point| [p.x.to_bits(), p.y.to_bits()];
        for stride in [0.37, 1.25, 13.] {
            let rings = polygons(&path, stride, true);
            for (ring, contour) in rings
                .iter()
                .zip(ContourMeasureIter::new(&path, true, Some(4.)))
            {
                let mut expected = Vec::new();
                let mut from = 0.;
                for verb in contour.verbs() {
                    let to = verb.distance();
                    let pieces = ((to - from) / stride).ceil().max(1.) as usize;
                    for i in 0..pieces {
                        let distance = from + (to - from) * i as f32 / pieces as f32;
                        expected.push(bits(contour.pos_tan(distance).unwrap().0));
                    }
                    from = to;
                }
                assert!(ring.iter().copied().map(bits).eq(expected));
            }
        }
    }

    #[test]
    fn farthest_keeps_the_last_rounded_tie_and_handles_overflow() {
        let first = Point::new(1., f32::EPSILON.sqrt());
        let second = Point::new(1., 0.);
        assert!(first.dot(first) > second.dot(second));
        assert_eq!(first.length(), second.length());
        let offsets = [first, second, Point::new(2e20, 0.), Point::new(1e20, 0.)];
        for end in 0..=offsets.len() {
            let expected = (0..end)
                .map(|i| (offsets[i].length(), i))
                .max_by(|a, b| a.0.total_cmp(&b.0));
            assert_eq!(farthest(0..end, |i| offsets[i]), expected);
        }
    }

    #[test]
    fn seam_crossings_follow_reversals_and_exclude_both_endpoints() -> Result<()> {
        let polygon = [(2., 0.), (-1., 3.), (3., 7.), (3., 8.), (1., 10.)].map(Point::from);
        let mut budget = Budget::default();
        let result = split(&polygon, &[0., 1., 2., 3.], &mut budget)?;
        assert_eq!(
            result,
            [
                (2., 0.),
                (1., 1.),
                (0., 2.),
                (-1., 3.),
                (0., 4.),
                (1., 5.),
                (2., 6.),
                (3., 7.),
                (3., 8.),
                (2., 9.),
                (1., 10.)
            ]
            .map(Point::from)
        );
        assert_eq!(budget.points, 6.);
        Ok(())
    }

    #[test]
    fn an_upright_edge_on_a_line_crosses_no_line() -> Result<()> {
        let square = [
            Point::new(0., 0.),
            Point::new(4., 0.),
            Point::new(4., 2.),
            Point::new(0., 2.),
        ];
        // The right side lies on the second line.
        let mut budget = Budget::default();
        assert_eq!(
            split(&square, &[2., 4.], &mut budget)?,
            [(0., 0.), (2., 0.), (4., 0.), (4., 2.), (2., 2.), (0., 2.)].map(Point::from)
        );
        assert_eq!(budget.points, 2.);
        budget.points = POINTS - 1.;
        assert!(split(&square, &[2., 4.], &mut budget).is_err());
        Ok(())
    }

    #[test]
    fn each_edge_visits_only_contacted_runs() -> Result<()> {
        // A band split into 400 runs, sampled twice per run on each rail.
        // With inclusive cuts each short edge visits at most two runs.
        let upper = (0..=800).map(|x| Point::new(x as f32, 0.));
        let lower = (0..=800).rev().map(|x| Point::new(x as f32, 10.));
        let band: Vec<_> = upper.chain(lower).collect();
        let cuts: Vec<_> = (0..=400).map(|i| 2. * i as f32).collect();
        let mut budget = Budget::default();
        let edges = band.len();
        let slabs = cut_runs(vec![band], &cuts, &mut budget)?;
        assert!(budget.clips <= 2. * edges as f64);
        for slab in slabs {
            assert_eq!(slab.len(), 1);
            assert_eq!(area(&slab[0]), 2. * 2. * 10.);
        }
        let edge = vec![Point::new(2., 0.), Point::new(2., 1.), Point::new(2., 2.)];
        let mut budget = Budget::default();
        cut_runs(vec![edge], &[0., 2., 2., 4.], &mut budget)?;
        assert_eq!(budget.points, 6.);
        Ok(())
    }

    #[test]
    fn run_cuts_preserve_outline_start_and_winding() -> Result<()> {
        // Independent reference: clip each side of each run separately.
        // Exercise edges crossing several cuts, retracing one and touching
        // a corner, from every starting vertex in both windings.
        fn half(polygon: &[Point], x: f32, left: bool) -> Vec<Point> {
            let inside = |p: &Point| if left { p.x >= x } else { p.x <= x };
            if polygon.iter().all(inside) {
                return polygon.to_vec();
            }
            let mut out = Vec::new();
            for (i, a) in polygon.iter().enumerate() {
                let b = polygon[(i + 1) % polygon.len()];
                if inside(a) != inside(&b) {
                    let t = (x - a.x) / (b.x - a.x);
                    out.push(Point::new(x, a.y + (b.y - a.y) * t));
                }
                if inside(&b) {
                    out.push(b);
                }
            }
            out
        }
        let cuts = [0., 2., 4., 4., 8., 10.];
        let mut polygon = [
            (0., 0.),
            (7., 2.),
            (2., 3.),
            (2., 5.),
            (8., 7.),
            (10., 6.),
            (4., 9.),
        ]
        .map(Point::from);
        for _ in 0..2 {
            for _ in 0..polygon.len() {
                let slabs = cut_runs(vec![polygon.to_vec()], &cuts, &mut Budget::default())?;
                for (slab, pair) in slabs.iter().zip(cuts.windows(2)) {
                    let expected = half(&half(&polygon, pair[0], true), pair[1], false);
                    assert_eq!(slab[0], expected);
                }
                polygon.rotate_left(1);
            }
            polygon.reverse();
        }
        Ok(())
    }

    #[test]
    fn a_tight_hook_after_a_long_lead_is_read() {
        // A lead of 550 into a hook far tighter than half the width, with a
        // small kink in it. For one slab at the kink the normals meet on the
        // other side of the route. That fold begins and ends at once, and
        // this far along the artwork its ramps are shorter than the spacing
        // of the values that hold them.
        let art = artwork(100., 20., BOX);
        let mark = fitted(
            &art,
            Kind::Stretch,
            "M0 100H550C550.12 100 550.24 99.96 550.32 99.88C550.4 99.81 550.45 99.7 550.46 99.6",
            84.,
        );
        // The lead is the plain band.
        assert!(covers(&mark, 300., 59.) && !covers(&mark, 300., 57.));
        // The outside of the hook sweeps a quarter turn about its end, and
        // nothing lies beyond the last column.
        assert!(covers(&mark, 570., 120.) && !covers(&mark, 585., 135.));
        assert!(!covers(&mark, 575., 85.));
        // No ink strays from the band and the sweep. Sample the square of
        // 200 units that has the hook at its middle.
        let fill = |canvas: &skia_safe::Canvas| {
            let mut paint = skia_safe::Paint::default();
            paint.set_anti_alias(true);
            canvas.translate((-450., 0.));
            canvas.draw_path(&mark, &paint);
        };
        let ink = sampled(4, &fill);
        for y in 0..200usize {
            for x in 0..200usize {
                let outside = !(57..143).contains(&y) || x >= 144 || (x >= 102 && y <= 97);
                assert!(
                    !outside || ink[y * 200 + x] < 8.,
                    "({}, {y}): {}",
                    x + 450,
                    ink[y * 200 + x]
                );
            }
        }
        assert!(ink[100 * 200 + 90] >= 255. && ink[120 * 200 + 120] >= 255.);
    }

    /// Coverage at one sample per unit, averaged from `scale` squared samples.
    fn sampled(scale: i32, draw: &dyn Fn(&skia_safe::Canvas)) -> Vec<f32> {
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
        let mark = tone(&brush, &path, 40., 1., None, None).unwrap().unwrap();
        sampled(1, &|canvas| mark.draw(canvas).unwrap())
    }

    pub(super) fn test_tone(alpha: impl Fn(usize, usize) -> u8) -> Artwork {
        let mut bytes = Vec::with_capacity(2000);
        for y in 0..20 {
            for x in 0..100 {
                bytes.push(alpha(x, y));
            }
        }
        Artwork::Tone(Tone {
            size: [100., 20.],
            image: Tone::gray(&bytes, [100, 20]).unwrap(),
            alpha: Arc::new(bytes),
        })
    }

    #[test]
    #[cfg(feature = "skia-gpu")]
    fn isolated_tone_upload_matches_luma_at_edges_and_crossings() -> Result<()> {
        let art = test_tone(|x, y| (x + 100 * y) as u8);
        let brush = Brush {
            art: &art,
            kind: Kind::Progressive,
            profile: None,
            ends: [0., 12.],
        };
        let path = Path::from_svg("M10 60H110M50 10L70 120Q140 120 115 45").unwrap();
        let mark = tone(&brush, &path, 20., 1., Some([0., 0.92]), None)?.unwrap();
        let ToneMap::Stretch(passes) = &mark.map else {
            unreachable!()
        };
        assert_eq!(passes.len(), 2);
        for rotation in [0., 17.] {
            let mut surface = surfaces::raster_n32_premul((151, 143)).unwrap();
            let canvas = surface.canvas();
            canvas.translate((-3.25, 1.75));
            canvas.rotate(rotation, Some(Point::new(75., 70.)));
            mark.cover(canvas, passes, &Paint::default());
            let upload = ToneMark::tone_alpha(&mut surface)?;
            assert_eq!(upload.color_type(), ColorType::Alpha8);
            surface.canvas().clear(Color::TRANSPARENT);
            mark.draw(surface.canvas())?;
            let reference = surface.peek_pixels().unwrap();
            let alpha = upload.peek_pixels().unwrap();
            for (rgba, mask) in reference
                .bytes()
                .unwrap()
                .chunks(reference.row_bytes())
                .zip(alpha.bytes().unwrap().chunks(alpha.row_bytes()))
            {
                assert!(
                    rgba.chunks_exact(4)
                        .zip(mask)
                        .all(|(p, &a)| p == [0, 0, 0, a])
                );
            }
        }
        Ok(())
    }

    #[cfg(all(target_os = "macos", target_arch = "aarch64", feature = "skia-gpu"))]
    #[test]
    fn compute_matches_stretch_mask_at_every_pixel() -> Result<()> {
        use crate::render::gpu::Gpu;
        use crate::render_runtime::{RenderBackend, RenderPainter};
        let mut gpu = Gpu::new_for_backend(RenderBackend::Metal, RenderPainter::Gpu)?;
        let art = test_tone(|x, y| {
            if y == 0 || y == 19 {
                0
            } else {
                (x * 37 + y * 61) as u8
            }
        });
        let path = Path::from_svg("M10 60H110M50 10L70 120Q140 120 115 45").unwrap();
        for kind in [Kind::Stretch, Kind::Progressive] {
            let brush = Brush {
                art: &art,
                kind,
                profile: None,
                ends: [0., 12.],
            };
            let mark = tone(&brush, &path, 20., 1., Some([0., 0.92]), None)?.unwrap();
            let ToneMap::Stretch(passes) = &mark.map else {
                unreachable!()
            };
            for (rotation, scale) in [(0., (1., 1.)), (17., (1., 1.)), (-28., (0.85, 1.25))] {
                let mut reference = None;
                let (texture, _) =
                    gpu.skia_for_test()
                        .paint_srgb([151, 143], [0; 2], |canvas, batch| {
                            canvas.translate((-3.25, 1.75));
                            canvas.scale(scale);
                            canvas.rotate(rotation, Some(Point::new(75., 70.)));
                            let matrix = canvas.local_to_device_as_3x3();
                            let area = IRect::intersect(
                                &matrix.map_rect(mark.bounds).0.round_out(),
                                &canvas.device_clip_bounds().unwrap(),
                            )
                            .unwrap();
                            reference = Some(mark.cpu_mask(passes, area, &matrix)?);
                            let mask = batch
                                .cover(&mark, area, &matrix)
                                .expect("this case must run the compute shader");
                            canvas.reset_matrix();
                            canvas.draw_image(&mask, (0., 0.), None);
                            Ok(())
                        })?;
                let pixels = gpu.read_texture(&texture)?;
                let reference = reference.unwrap();
                let alpha = reference.peek_pixels().unwrap();
                for (y, row) in alpha.bytes().unwrap().chunks(alpha.row_bytes()).enumerate() {
                    for (x, &a) in row[..alpha.width() as usize].iter().enumerate() {
                        assert_eq!(
                            pixels[(151 * y + x) * 4 + 3],
                            a,
                            "rotation {rotation} at {x},{y}"
                        );
                    }
                }
            }
        }
        Ok(())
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
            Ok(sampled(1, &|canvas| mark.draw(canvas).unwrap()))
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
            Ok(sampled(1, &|canvas| mark.draw(canvas).unwrap())[92 * 200 + 108])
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
            Ok(sampled(1, &|canvas| mark.draw(canvas).unwrap()))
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
                mark.draw(canvas).unwrap();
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
            let alpha = sampled(1, &|canvas| mark.draw(canvas).unwrap());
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
        let mut surface = skia_safe::surfaces::raster_n32_premul((200, 200)).unwrap();
        let canvas = surface.canvas();
        let error = mark.draw(canvas).unwrap_err();
        assert!(error.to_string().contains("too many samples"));
        // Only pixels in the actual device clip should cost visits.
        canvas.clip_rect(Rect::from_wh(2., 2.), None, false);
        mark.draw(canvas)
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
        let alpha = sampled(1, &|canvas| mark.draw(canvas).unwrap());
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
    fn a_full_box_paints_what_a_round_joined_stroke_paints() {
        let art = artwork(100., 20., BOX);
        for (data, width) in [
            ("M20.3 40.6L170.2 90.4", 30.),
            ("M40 60H160V180", 40.),
            ("M40.3 60.7L150.2 70.4L60.6 170.3", 30.),
            ("M40 100C80 20 120 180 160 100", 30.),
            ("M60 100C90 60 110 60 100 100S70 140 140 120", 60.),
            ("M20.3 60.7L100.2 70.4L170.6 120.3", 30.),
            ("M30 150L100 100L40 40", 30.),
            ("M50 50H150V150H50V50", 24.),
        ] {
            let contour = Path::from_svg(data).unwrap();
            let mark = fitted(&art, Kind::Stretch, data, width);
            let fill = |canvas: &skia_safe::Canvas| {
                let mut paint = skia_safe::Paint::default();
                paint.set_anti_alias(true);
                canvas.draw_path(&mark, &paint);
            };
            let stroke = |canvas: &skia_safe::Canvas| {
                let mut paint = skia_safe::Paint::default();
                paint.set_anti_alias(true);
                paint.set_style(skia_safe::paint::Style::Stroke);
                paint.set_stroke_width(width);
                paint.set_stroke_join(skia_safe::paint::Join::Round);
                canvas.draw_path(&contour, &paint);
            };
            let (brushed, plain) = (sampled(8, &fill), sampled(8, &stroke));
            for (index, (a, b)) in brushed.iter().zip(&plain).enumerate() {
                assert!(
                    (a - b).abs() <= 12.,
                    "{data} at ({}, {}): {a} against {b}",
                    index % 200,
                    index / 200
                );
            }
            // Away from its edge the mark is filled whole: its parts leave
            // no seam between them.
            let plainly = sampled(1, &fill);
            for y in 1..199usize {
                for x in 1..199usize {
                    let within = (y - 1..=y + 1)
                        .all(|y| (x - 1..=x + 1).all(|x| brushed[y * 200 + x] >= 255.));
                    assert!(
                        !within || plainly[y * 200 + x] >= 254.,
                        "{data} at ({x}, {y}): {}",
                        plainly[y * 200 + x]
                    );
                }
            }
        }
    }

    /// Whether a column as wide as the stroke passes through a point as it
    /// travels along a run and turns about its corners. A full box marks
    /// exactly the points it passes.
    fn swept(frames: &[(Point, Point)], width: f32, point: Point) -> bool {
        frames.windows(2).any(|pair| {
            let ahead = |(at, heading): (Point, Point)| (point - at).dot(heading);
            ahead(pair[0]) * ahead(pair[1]) <= 0. && (point - pair[0].0).length() <= width / 2.
        })
    }

    #[test]
    fn a_full_box_marks_what_its_column_sweeps() {
        let art = artwork(100., 20., BOX);
        for (run, width) in [
            // A closed bend of changing radius, folded all the way round.
            (
                "M100 60C130 60 140 80 140 100C140 120 130 140 100 140C70 140 60 120 60 100C60 80 70 60 100 60",
                120.,
            ),
            // Folds on one side and then on the other.
            ("M40 100C40 60 100 60 100 100S160 140 160 100", 90.),
            // A fold that begins and ends at once.
            ("M20 100H100A12 12 0 0 1 100 124H60", 40.),
            ("M30 150L100 100L40 40L160 60", 50.),
            ("M40 100H160H80", 30.),
            // A folded bend that runs into a corner.
            ("M20 60H80A10 10 0 0 1 90 70H150", 36.),
        ] {
            let mark = fitted(&art, Kind::Stretch, run, width);
            let path = Path::from_svg(run).unwrap();
            let contour = ContourMeasureIter::new(&path, false, Some(MEASURE))
                .next()
                .unwrap();
            let count = (contour.length() / 0.02).ceil() as usize;
            let frames: Vec<(Point, Point)> = (0..=count)
                .filter_map(|index| contour.pos_tan(contour.length() * index as f32 / count as f32))
                .collect();
            let mut compared = 0;
            for row in 0..50 {
                for column in 0..50 {
                    let point = Point::new(column as f32 * 4. + 0.37, row as f32 * 4. + 0.61);
                    let expected = swept(&frames, width, point);
                    // Skip a point too near the edge of the mark to call.
                    let settled = [(0.15, 0.), (-0.15, 0.), (0., 0.15), (0., -0.15)]
                        .into_iter()
                        .all(|(dx, dy)| {
                            swept(&frames, width, point + Point::new(dx, dy)) == expected
                        });
                    if settled {
                        compared += 1;
                        assert_eq!(
                            covers(&mark, point.x, point.y),
                            expected,
                            "{run} at ({}, {})",
                            point.x,
                            point.y
                        );
                    }
                }
            }
            assert!(compared > 2000, "{run}: {compared}");
        }
    }

    #[test]
    fn a_hole_in_the_artwork_stays_open() {
        let ring = artwork(
            100.,
            20.,
            r#"<path fill-rule="evenodd" d="M0 0H100V20H0ZM40 5H60V15H40Z"/>"#,
        );
        let mark = fitted(&ring, Kind::Stretch, "M0 0H100", 20.);
        assert!(covers(&mark, 20., 0.) && covers(&mark, 50., 7.));
        assert!(!covers(&mark, 50., 0.) && !covers(&mark, 45., -4.));
    }

    #[test]
    fn ink_outside_the_box_is_not_used() {
        let art = artwork(100., 20., r#"<path d="M-50 -30H150V50H-50Z"/>"#);
        let mark = fitted(&art, Kind::Stretch, "M0 0H100", 20.);
        assert!(covers(&mark, 50., 9.5) && !covers(&mark, 50., 10.5));
        assert!(!covers(&mark, -1., 0.) && !covers(&mark, 101., 0.));
    }

    #[test]
    fn deeply_nested_groups_inherit_fill_and_restore_it_for_siblings() {
        let body = format!(
            r#"<g xmlns:h="urn:host" h:fill="black" fill="none">{}<path d="M0 0H100V20H0Z"/>
               <path fill="black" d="M0 0H25V20H0Z"/>{}</g>
               <path d="M75 0H100V20H75Z"/>"#,
            "<g>".repeat(8192),
            "</g>".repeat(8192),
        );
        let art = artwork(100., 20., &body);
        let mark = fitted(&art, Kind::Stretch, "M0 0H100", 20.);
        assert!(covers(&mark, 10., 0.));
        assert!(!covers(&mark, 50., 0.));
        assert!(covers(&mark, 90., 0.));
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
            Ok(sampled(1, &|canvas| mark.draw(canvas).unwrap()))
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
                Ok(sampled(1, &|canvas| mark.draw(canvas).unwrap()))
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
            let alpha = sampled(1, &|canvas| shifted.draw(canvas).unwrap());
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

    #[test]
    fn artwork_outside_the_profile_is_reported() {
        let svg = |body: &str| {
            Art::parse(&format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10">{body}</svg>"#
            ))
        };
        for body in [
            r#"<path transform="scale(2)" d="M0 0H5V5H0Z"/>"#,
            r#"<g opacity="0.5"><path d="M0 0H5V5H0Z"/></g>"#,
            r##"<path stroke="#000000" d="M0 0H5V5H0Z"/>"##,
            r##"<g stroke="#000000"><path d="M0 0H5V5H0Z"/></g>"##,
            r#"<path fill="url(#ramp)" d="M0 0H5V5H0Z"/>"#,
            r#"<path style="fill:#000" d="M0 0H5V5H0Z"/>"#,
            r#"<path display="none" d="M0 0H5V5H0Z"/>"#,
            r#"<g visibility="hidden"><path d="M0 0H5V5H0Z"/></g>"#,
            r#"<path fill-rule="winding" d="M0 0H5V5H0Z"/>"#,
            r#"<path/>"#,
            r#"<path d="M0 0H5V5H"/>"#,
            r#"<rect width="5" height="5"/>"#,
            r#"<svg width="5" height="5"><path d="M0 0H5V5H0Z"/></svg>"#,
            r#"<path d="M0 0H5V5H0Z"><animate attributeName="d" to="M0 0"/></path>"#,
            r#"<path xmlns="urn:example" d="M0 0H5V5H0Z"/>"#,
            r#"<?page break?><path d="M0 0H5V5H0Z"/>"#,
        ] {
            assert!(svg(body).is_err(), "{body}");
        }
        for document in [
            // A view box that scales the artwork.
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10" viewBox="0 0 20 20"/>"#,
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"/>"#,
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="10px" height="10"/>"#,
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="0" height="10"/>"#,
            r#"<svg width="10" height="10"/>"#,
            r#"<!DOCTYPE svg><svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"/>"#,
        ] {
            assert!(Art::parse(document).is_err(), "{document}");
        }

        // A group passes its fill to its paths, and unfilled paths ink nothing.
        let unfilled = svg(r#"<title>Tip</title><g fill="none"><path d="M0 0H5V5H0Z"/></g>"#);
        assert!(unfilled.unwrap().outline().unwrap().is_empty());
        let filled = svg(r##"<g fill="none"><path fill="#102030" d="M0 0H5V5H0Z"/></g>"##);
        assert!(!filled.unwrap().outline().unwrap().is_empty());
        // A path may describe itself, and empty path data inks nothing.
        let described = svg(r#"<path d="M0 0H5V5H0Z"><title>Tip</title></path>"#);
        assert!(!described.unwrap().outline().unwrap().is_empty());
        assert!(
            svg(r#"<path d=""/>"#)
                .unwrap()
                .outline()
                .unwrap()
                .is_empty()
        );
    }

    /// How many times closed polygons wind about a point.
    fn winding(polygons: &[Vec<Point>], point: Point) -> i32 {
        let mut winding = 0;
        for polygon in polygons {
            for (index, a) in polygon.iter().enumerate() {
                let b = polygon[(index + 1) % polygon.len()];
                if (a.y > point.y) != (b.y > point.y)
                    && point.x < a.x + (b.x - a.x) * (point.y - a.y) / (b.y - a.y)
                {
                    winding += if b.y > a.y { 1 } else { -1 };
                }
            }
        }
        winding
    }

    /// Whether a point lies within `reach` of an edge of closed polygons.
    fn near(polygons: &[Vec<Point>], point: Point, reach: f32) -> bool {
        polygons.iter().any(|polygon| {
            polygon.iter().enumerate().any(|(index, a)| {
                let along = polygon[(index + 1) % polygon.len()] - *a;
                let share = ((point - *a).dot(along) / along.dot(along).max(f32::MIN_POSITIVE))
                    .clamp(0., 1.);
                (point - *a - along * share).length() <= reach
            })
        })
    }

    /// Check what the reader resolves against the fill rules applied to
    /// the outlines as written: the rings wind once about every inked
    /// point and not at all about any other.
    fn resolves(fills: &[(&str, PathFillType)], size: [f32; 2]) {
        let paths: Vec<Path> = fills
            .iter()
            .map(|(data, rule)| Path::from_svg(data).unwrap().with_fill_type(*rule))
            .collect();
        let rings = resolve(&paths, size);
        let written: Vec<Vec<Vec<Point>>> =
            paths.iter().map(|path| polygons(path, 1., false)).collect();
        let frame = vec![vec![
            Point::new(0., 0.),
            Point::new(size[0], 0.),
            Point::new(size[0], size[1]),
            Point::new(0., size[1]),
        ]];
        let mut compared = 0;
        for row in 0..90 {
            for column in 0..90 {
                let point = Point::new(
                    -3.3712 + column as f32 * (size[0] + 7.) / 90.,
                    -3.6159 + row as f32 * (size[1] + 7.) / 90.,
                );
                if near(&frame, point, 2e-3) || written.iter().any(|fill| near(fill, point, 2e-3)) {
                    continue;
                }
                let inked = winding(&frame, point) != 0
                    && paths.iter().zip(&written).any(|(path, fill)| {
                        let winding = winding(fill, point);
                        match path.fill_type() {
                            PathFillType::EvenOdd => winding % 2 != 0,
                            _ => winding != 0,
                        }
                    });
                compared += 1;
                assert_eq!(
                    winding(&rings, point),
                    i32::from(inked),
                    "{fills:?} at ({}, {})",
                    point.x,
                    point.y
                );
            }
        }
        assert!(compared > 6000, "{fills:?}: {compared}");
    }

    #[test]
    fn the_reader_resolves_outlines_that_cross_and_overlap() {
        let (nonzero, even_odd) = (PathFillType::Winding, PathFillType::EvenOdd);
        let size = [20., 20.];
        for rule in [nonzero, even_odd] {
            for data in [
                // A bow tie and a five-pointed star.
                "M2 2L18 18L18 2L2 18Z",
                "M10 1L15.3 17.3L1.4 7.2L18.6 7.2L4.7 17.3Z",
                // One ring inside another, the same way round and the other.
                "M2 2H18V18H2ZM6 6H14V14H6Z",
                "M2 2H18V18H2ZM6 6V14H14V6Z",
                // The same ring twice.
                "M2 2H18V18H2ZM2 2H18V18H2Z",
                // Rings that share a corner, and rings that share a side.
                "M2 2H10V10H2ZM10 10H18V18H10Z",
                "M2 2H10V10H2ZM10 2H18V10H10Z",
                "M2 2H18V10H2ZM2 10H18V18H2Z",
                "M2 2H18V10H2ZM18 10H2V18H18Z",
                // Ink that leaves the artwork box, and a ring left open.
                "M-5 5H25V15H-5ZM5 -5L25 10L5 25Z",
                "M3 3L17 4L16 17L4 16",
                // A line that doubles back on itself.
                "M2 10H18H6V16H2Z",
            ] {
                resolves(&[(data, rule)], size);
            }
        }
        // Each fill keeps its own rule.
        resolves(
            &[
                ("M2 2H14V14H2ZM5 5H11V11H5Z", even_odd),
                ("M8 8H18V18H8Z", nonzero),
                ("M1 12L19 13L1 14L19 15Z", nonzero),
            ],
            size,
        );
    }

    #[test]
    fn the_reader_resolves_outlines_drawn_at_random() {
        // Corners on whole numbers make lines share ends, lie on one
        // another and run along the cuts far more often than chance would.
        let mut state = 0x2545_f491_4f6c_dd1d_u64;
        let mut draw = |limit: u64| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (state >> 33) % limit
        };
        for _ in 0..80 {
            let fills: Vec<(String, PathFillType)> = (0..=draw(3))
                .map(|_| {
                    let mut data = String::new();
                    for corner in 0..5 + draw(12) {
                        let verb = if corner == 0 { 'M' } else { 'L' };
                        let (x, y) = (draw(25) as i64 - 2, draw(25) as i64 - 2);
                        let _ = write!(data, "{verb}{x} {y}");
                    }
                    data.push('Z');
                    let rule = if draw(2) == 0 {
                        PathFillType::Winding
                    } else {
                        PathFillType::EvenOdd
                    };
                    (data, rule)
                })
                .collect();
            let fills: Vec<(&str, PathFillType)> = fills
                .iter()
                .map(|(data, rule)| (data.as_str(), *rule))
                .collect();
            resolves(&fills, [20., 20.]);
        }
    }

    #[test]
    fn the_reader_and_skia_resolve_the_same_ink() {
        // Curves, a hole and ink past the box, in artwork Skia can read.
        let fills = [
            Path::from_svg("M10 2C16 2 18 6 18 10S14 18 10 18S2 14 2 10S4 2 10 2Z").unwrap(),
            Path::from_svg("M-4 8H24V12H-4ZM6 9V11H14V9Z").unwrap(),
            Path::from_svg("M4 4H9V9H4ZM5 5H8V8H5Z")
                .unwrap()
                .with_fill_type(PathFillType::EvenOdd),
        ];
        let size = [20., 20.];
        let skia = joined(&fills, size).unwrap();
        let rings = resolve(&fills, size);
        let mut compared = 0;
        for row in 0..120 {
            for column in 0..120 {
                let point = Point::new(-2.37 + column as f32 * 0.2, -2.61 + row as f32 * 0.2);
                let inked = skia.contains(point);
                // Skip a point too near the edge of the ink to call.
                let settled = [(0.02, 0.), (-0.02, 0.), (0., 0.02), (0., -0.02)]
                    .into_iter()
                    .all(|offset| skia.contains(point + Point::from(offset)) == inked);
                if settled {
                    compared += 1;
                    assert_eq!(
                        winding(&rings, point),
                        i32::from(inked),
                        "({}, {})",
                        point.x,
                        point.y
                    );
                }
            }
        }
        assert!(compared > 12_000, "{compared}");
    }

    #[test]
    fn a_long_outline_that_meets_the_box_is_read() {
        // A band from one end of the artwork box to the other whose edges
        // each run for more than a thousand lines. Skia gives up on
        // clipping it to the box.
        let count = 1200;
        let mut data = String::new();
        let mut corner = |index: usize, level: f32, swing: f32, rate: f32| {
            let verb = if data.is_empty() { 'M' } else { 'L' };
            let x = 1000. * index as f32 / (count - 1) as f32;
            let y = level + swing * (index as f32 * rate).sin();
            let _ = write!(data, "{verb}{x} {y}");
        };
        (0..count).for_each(|index| corner(index, 20., 2., 0.37));
        (0..count)
            .rev()
            .for_each(|index| corner(index, 80., 3., 1.3));
        let art = artwork(1000., 100., &format!(r#"<path d="{data}Z"/>"#));
        let mark = fitted(&art, Kind::Stretch, "M0 0H1000", 100.);
        for (x, y) in [(500., 0.), (3., 0.), (997., 0.), (500., -25.), (500., 25.)] {
            assert!(covers(&mark, x, y), "({x}, {y})");
        }
        assert!(!covers(&mark, 500., -35.) && !covers(&mark, 500., 35.));

        // The same band inside a band that Skia cannot join it to.
        let inner = data.replace('M', "M0 0H1000V100H0ZM");
        let art = artwork(1000., 100., &format!(r#"<path d="{inner}Z"/>"#));
        let mark = fitted(&art, Kind::Stretch, "M0 0H1000", 100.);
        assert!(covers(&mark, 500., -45.) && covers(&mark, 500., 0.) && covers(&mark, 500., 45.));
        assert!(!covers(&mark, 500., -51.) && !covers(&mark, 500., 51.));
    }
}
