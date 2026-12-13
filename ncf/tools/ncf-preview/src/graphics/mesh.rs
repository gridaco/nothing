//! Draft: painted meshes and warp lattices.
//!
//! A `mesh` is a painted image cut into triangles. Its rest `points` are in the image's own
//! pixels and are also the texture coordinates. Its sampled points (morph targets in rest
//! space, then its skin) are placed at its `x`, `y`, then carried out through every group and
//! warp up to the outermost enclosing warp. A `warp` maps each point bilinearly through the
//! lattice cell it falls in at rest; outside the rest rectangle it extends linearly from the rim.
//!
//! Inside a warp no SVG transform is written: the preview bakes the transforms of groups inside
//! warps into the mesh's points. The mesh rasterizes itself here, in device pixels, and is
//! written into the SVG as an image placed back by the inverse of the device map.
use crate::xml::UnqualifiedAttributes;
use crate::{Context, tag};
use base64::Engine;
use kurbo::{Affine, Point};
use roxmltree::{Node, NodeId};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

type Result<T> = std::result::Result<T, String>;

/// Subsamples per pixel side for triangle coverage.
const SUB: usize = 4;
/// Pixel rows per coverage band.
const BAND: usize = 16;
/// Extra device pixels kept around the viewport for meshes and their clips.
pub(super) const MARGIN: i64 = 64;

const TOO_LARGE: &str = "mesh raster exceeds preview precision";

/// Reserve before filling so an unrepresentable buffer gives a diagnostic.
pub(super) fn buffer<T>(length: usize) -> Result<Vec<T>> {
    let mut data = Vec::new();
    data.try_reserve_exact(length).map_err(|e| e.to_string())?;
    Ok(data)
}

/// A decoded texture, premultiplied, 8 bits per channel.
pub(crate) struct Texture {
    width: usize,
    height: usize,
    rgba: Vec<[f32; 4]>,
}

/// Caches shared by the meshes of one sample: decoded textures and sampled lattices.
#[derive(Default)]
pub(crate) struct Meshes {
    textures: HashMap<PathBuf, Rc<Texture>>,
    lattices: HashMap<NodeId, Rc<Lattice>>,
    /// Draw coverage instead of paint: a geometry mask whose source is a mesh.
    pub(crate) coverage: bool,
    /// The active planar camera's map from scene to output pixels (identity without one).
    pub(crate) camera: Affine,
}

fn tokens(raw: &str) -> impl Iterator<Item = &str> {
    raw.split(|c: char| c == ',' || c.is_ascii_whitespace())
        .filter(|t| !t.is_empty())
}

pub(super) fn triangles(raw: &str, points: usize) -> Result<Vec<[usize; 3]>> {
    let mut indices = Vec::new();
    for token in tokens(raw) {
        let index: usize = token
            .parse()
            .map_err(|_| format!("invalid triangle index {token:?}"))?;
        if index >= points {
            return Err(format!(
                "triangle index {index} is out of range; the mesh has {points} points"
            ));
        }
        indices.push(index);
    }
    if indices.is_empty() || indices.len() % 3 != 0 {
        return Err(format!(
            "triangles holds {} indices; it needs three per triangle, at least one triangle",
            indices.len()
        ));
    }
    Ok(indices.chunks(3).map(|t| [t[0], t[1], t[2]]).collect())
}

pub(super) fn rest_points(raw: &str) -> Result<Vec<(f64, f64)>> {
    raw.split_ascii_whitespace()
        .map(|pair| {
            let (x, y) = pair.split_once(',').ok_or("expected x,y point pairs")?;
            let parse = |s: &str| {
                s.parse::<f64>()
                    .ok()
                    .filter(|v| v.is_finite())
                    .ok_or_else(|| format!("expected a finite decimal, got {s:?}"))
            };
            Ok((parse(x)?, parse(y)?))
        })
        .collect()
}

/// Triangle indices and lattice corners always index the authored list.
/// Even a held key must keep that list's length.
pub(crate) fn check_point_track(track: Node) -> Result<()> {
    let owner = track.parent_element().expect("a track has an owner");
    let kind = tag(owner);
    let basis = owner
        .unqualified_attribute("points")
        .ok_or_else(|| format!("points needs an authored base on <{kind}>"))?;
    let expected = basis.split_ascii_whitespace().count();
    for key in track.children().filter(|c| c.has_tag_name("key")) {
        if let Some(raw) = key.unqualified_attribute("value") {
            let actual = rest_points(raw)?.len();
            if actual != expected {
                return Err(format!(
                    "a <{kind}> points key has {actual} pairs, expected {expected}"
                ));
            }
        }
    }
    Ok(())
}

/// Document checks of one `mesh`.
pub(crate) fn check(mesh: Node) -> Result<()> {
    let points = rest_points(
        mesh.unqualified_attribute("points")
            .ok_or("missing required attribute points")?,
    )
    .map_err(|e| format!("invalid points: {e}"))?;
    if points.len() < 3 {
        return Err("a mesh needs at least three points".into());
    }
    triangles(
        mesh.unqualified_attribute("triangles")
            .ok_or("missing required attribute triangles")?,
        points.len(),
    )?;
    if mesh.children().any(|c| {
        c.has_tag_name("animate") && c.unqualified_attribute("attributeName") == Some("points")
    }) && mesh.children().any(|c| c.has_tag_name("skin"))
    {
        return Err("a skinned mesh's points take no track".into());
    }
    Ok(())
}

fn cells(warp: Node, name: &str) -> Result<usize> {
    let raw = warp
        .unqualified_attribute(name)
        .ok_or_else(|| format!("missing required attribute {name}"))?;
    raw.parse::<usize>()
        .ok()
        .filter(|n| *n >= 1 && *n <= 64)
        .ok_or_else(|| format!("{name} must be a whole number from 1 to 64"))
}

fn extent(warp: Node, name: &str, positive: bool) -> Result<f64> {
    let raw = warp.unqualified_attribute(name);
    let value = match raw {
        Some(raw) => raw.parse::<f64>().ok().filter(|v| v.is_finite()),
        None if !positive => Some(0.0),
        None => return Err(format!("missing required attribute {name}")),
    };
    value.filter(|v| !positive || *v > 0.0).ok_or_else(|| {
        format!(
            "{name} must be a finite number{}",
            if positive { " greater than 0" } else { "" }
        )
    })
}

/// Document checks of one `warp`.
pub(crate) fn check_warp(warp: Node) -> Result<()> {
    let columns = cells(warp, "columns")?;
    let rows = cells(warp, "rows")?;
    for (name, positive) in [
        ("x", false),
        ("y", false),
        ("width", true),
        ("height", true),
    ] {
        extent(warp, name, positive)?;
    }
    if let Some(raw) = warp.unqualified_attribute("points") {
        let points = rest_points(raw).map_err(|e| format!("invalid points: {e}"))?;
        let expected = (columns + 1) * (rows + 1);
        if points.len() != expected {
            return Err(format!(
                "a warp of {columns} × {rows} cells has {expected} points, not {}",
                points.len()
            ));
        }
    }
    Ok(())
}

/// A warp's rest rectangle and deformed control points, sampled at one instant.
pub(crate) struct Lattice {
    origin: Point,
    size: (f64, f64),
    columns: usize,
    rows: usize,
    points: Vec<Point>,
}

impl Lattice {
    fn corner(&self, i: usize, j: usize) -> Point {
        self.points[j * (self.columns + 1) + i]
    }

    /// Bilinear inside the rest rectangle; outside, the nearest rim point plus the rim's
    /// first derivatives times the distance past it, so the map stays continuous and linear.
    pub(crate) fn map(&self, p: Point) -> Point {
        let u = (p.x - self.origin.x) / self.size.0 * self.columns as f64;
        let v = (p.y - self.origin.y) / self.size.1 * self.rows as f64;
        let i = (u.floor().max(0.0) as usize).min(self.columns - 1);
        let j = (v.floor().max(0.0) as usize).min(self.rows - 1);
        let (fu, fv) = (u - i as f64, v - j as f64);
        let (cu, cv) = (fu.clamp(0.0, 1.0), fv.clamp(0.0, 1.0));
        let p00 = self.corner(i, j).to_vec2();
        let p10 = self.corner(i + 1, j).to_vec2();
        let p01 = self.corner(i, j + 1).to_vec2();
        let p11 = self.corner(i + 1, j + 1).to_vec2();
        let at = p00 * ((1.0 - cu) * (1.0 - cv))
            + p10 * (cu * (1.0 - cv))
            + p01 * ((1.0 - cu) * cv)
            + p11 * (cu * cv);
        let du = (p10 - p00) * (1.0 - cv) + (p11 - p01) * cv;
        let dv = (p01 - p00) * (1.0 - cu) + (p11 - p10) * cu;
        (at + du * (fu - cu) + dv * (fv - cv)).to_point()
    }
}

/// Whether the node lies inside a warp, so its own transform is baked into mesh points.
pub(crate) fn in_warp(node: Node) -> bool {
    node.ancestors().skip(1).any(|n| n.has_tag_name("warp"))
}

/// Whether the preview writes no SVG transform for this drawable.
pub(crate) fn flattened(node: Node) -> bool {
    matches!(tag(node), "mesh" | "warp") || in_warp(node)
}

fn lattice(ctx: &mut Context, warp: Node) -> Result<Rc<Lattice>> {
    if let Some(found) = ctx.meshes.lattices.get(&warp.id()) {
        return Ok(found.clone());
    }
    let error = |ctx: &Context, e: String| ctx.error(warp, &e);
    let columns = cells(warp, "columns").map_err(|e| error(ctx, e))?;
    let rows = cells(warp, "rows").map_err(|e| error(ctx, e))?;
    let x = extent(warp, "x", false).map_err(|e| error(ctx, e))?;
    let y = extent(warp, "y", false).map_err(|e| error(ctx, e))?;
    let width = extent(warp, "width", true).map_err(|e| error(ctx, e))?;
    let height = extent(warp, "height", true).map_err(|e| error(ctx, e))?;
    let points: Vec<Point> = if warp.has_unqualified_attribute("points") {
        ctx.sample
            .points(warp)
            .map_err(|e| ctx.error(warp, &e))?
            .into_iter()
            .map(|(x, y)| Point::new(x, y))
            .collect()
    } else {
        (0..=rows)
            .flat_map(|j| {
                (0..=columns).map(move |i| {
                    Point::new(
                        x + width * i as f64 / columns as f64,
                        y + height * j as f64 / rows as f64,
                    )
                })
            })
            .collect()
    };
    let lattice = Rc::new(Lattice {
        origin: Point::new(x, y),
        size: (width, height),
        columns,
        rows,
        points,
    });
    ctx.meshes.lattices.insert(warp.id(), lattice.clone());
    Ok(lattice)
}

/// The mesh's points in the space where SVG transforms resume: the parent of its outermost
/// warp, or its own parent when no warp encloses it.
pub(super) fn flat_points(ctx: &mut Context, mesh: Node) -> Result<Vec<Point>> {
    let rest = ctx.sample.points(mesh).map_err(|e| ctx.error(mesh, &e))?;
    let skinned = super::skin::points(ctx, mesh, rest)?;
    let offset = super::skin::mesh_offset(ctx, mesh)?;
    let mut points: Vec<Point> = skinned
        .into_iter()
        .map(|(x, y)| offset * Point::new(x, y))
        .collect();
    let Some(outermost) = mesh.ancestors().filter(|n| n.has_tag_name("warp")).last() else {
        return Ok(points);
    };
    for node in mesh.ancestors().skip(1) {
        match tag(node) {
            "group" => {
                let m = ctx.mesh_transform(node)?;
                points.iter_mut().for_each(|p| *p = m * *p);
            }
            "warp" => {
                let lattice = lattice(ctx, node)?;
                points.iter_mut().for_each(|p| *p = lattice.map(*p));
            }
            _ => {}
        }
        if node == outermost {
            break;
        }
    }
    Ok(points)
}

/// Map flat mesh points or a clipped drawable's content to output pixels.
/// The outermost warp already includes all transforms below it.
pub(super) fn device(ctx: &mut Context, mesh: Node) -> Result<Affine> {
    let start = mesh
        .ancestors()
        .filter(|n| n.has_tag_name("warp"))
        .last()
        .unwrap_or(mesh);
    let mut result = Affine::IDENTITY;
    for node in start.ancestors() {
        if matches!(tag(node), "shape" | "group" | "sequence") {
            result = ctx.mesh_transform(node)? * result;
        }
    }
    Ok(ctx.meshes.camera * result)
}

pub(super) fn texture(ctx: &mut Context, mesh: Node) -> Result<Rc<Texture>> {
    let href = mesh.unqualified_attribute("href").unwrap_or("");
    let key = ctx.resolve_local(href);
    if let Some(found) = ctx.meshes.textures.get(&key) {
        return Ok(found.clone());
    }
    let (media_type, bytes) = ctx.read_image(mesh)?;
    if media_type != "image/png" {
        return Err(ctx.error(mesh, "a mesh paints a PNG"));
    }
    let invalid = |e: png::DecodingError| ctx.error(mesh, &format!("invalid PNG {href:?}: {e}"));
    let mut decoder = png::Decoder::new(std::io::Cursor::new(&bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(invalid)?;
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| ctx.error(mesh, "PNG is too large"))?;
    let mut decoded = buffer(size).map_err(|e| ctx.error(mesh, &e))?;
    decoded.resize(size, 0);
    let info = reader.next_frame(&mut decoded).map_err(invalid)?;
    let (width, height) = (info.width as usize, info.height as usize);
    let channels = info.color_type.samples();
    let pixels = width
        .checked_mul(height)
        .ok_or_else(|| ctx.error(mesh, "PNG is too large"))?;
    let mut rgba = buffer(pixels).map_err(|e| ctx.error(mesh, &e))?;
    for y in 0..height {
        let row = &decoded[y * info.line_size..];
        for x in 0..width {
            let s = &row[x * channels..x * channels + channels];
            let (r, g, b, a) = match channels {
                1 => (s[0], s[0], s[0], 255),
                2 => (s[0], s[0], s[0], s[1]),
                3 => (s[0], s[1], s[2], 255),
                _ => (s[0], s[1], s[2], s[3]),
            };
            let a = f32::from(a) / 255.0;
            rgba.push([
                f32::from(r) / 255.0 * a,
                f32::from(g) / 255.0 * a,
                f32::from(b) / 255.0 * a,
                a,
            ]);
        }
    }
    let texture = Rc::new(Texture {
        width,
        height,
        rgba,
    });
    ctx.meshes.textures.insert(key, texture.clone());
    Ok(texture)
}

impl Texture {
    /// Bilinear, premultiplied, clamped to the edge.
    fn sample(&self, x: f64, y: f64) -> [f32; 4] {
        let fx = (x - 0.5).clamp(0.0, (self.width - 1) as f64);
        let fy = (y - 0.5).clamp(0.0, (self.height - 1) as f64);
        let (x0, y0) = (fx.floor() as usize, fy.floor() as usize);
        let (x1, y1) = ((x0 + 1).min(self.width - 1), (y0 + 1).min(self.height - 1));
        let (tx, ty) = ((fx - x0 as f64) as f32, (fy - y0 as f64) as f32);
        let at = |x: usize, y: usize| self.rgba[y * self.width + x];
        let (a, b, c, d) = (at(x0, y0), at(x1, y0), at(x0, y1), at(x1, y1));
        std::array::from_fn(|k| {
            let top = a[k] + (b[k] - a[k]) * tx;
            let bottom = c[k] + (d[k] - c[k]) * tx;
            top + (bottom - top) * ty
        })
    }
}

/// One triangle in device pixels with the map back to texture pixels.
struct Triangle {
    corners: [Point; 3],
    /// Edge i runs from corner i to corner i + 1; counter-clockwise in a y-down frame.
    top_left: [bool; 3],
    to_texture: Affine,
    bounds: (f64, f64, f64, f64),
}

fn edge(a: Point, b: Point, p: Point) -> f64 {
    // Evaluate from the lower endpoint, so a shared edge gives exact opposites in its two
    // triangles and no subsample on it is counted twice or lost.
    if (a.y, a.x) <= (b.y, b.x) {
        (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x)
    } else {
        -((a.x - b.x) * (p.y - b.y) - (a.y - b.y) * (p.x - b.x))
    }
}

fn triangle(device: [Point; 3], rest: [Point; 3]) -> Option<Triangle> {
    let area = edge(device[0], device[1], device[2]);
    if area == 0.0 || !area.is_finite() {
        return None;
    }
    let (corners, rest) = if area < 0.0 {
        (
            [device[0], device[2], device[1]],
            [rest[0], rest[2], rest[1]],
        )
    } else {
        (device, rest)
    };
    // Map device to texture: solve for the affine through three pairs.
    let from = Affine::new([
        corners[1].x - corners[0].x,
        corners[1].y - corners[0].y,
        corners[2].x - corners[0].x,
        corners[2].y - corners[0].y,
        corners[0].x,
        corners[0].y,
    ]);
    let to = Affine::new([
        rest[1].x - rest[0].x,
        rest[1].y - rest[0].y,
        rest[2].x - rest[0].x,
        rest[2].y - rest[0].y,
        rest[0].x,
        rest[0].y,
    ]);
    // An edge that two triangles share is walked in opposite directions. Exactly one of the
    // two counts a subsample that lies on it: the one where it runs up, or right when level.
    let top_left = std::array::from_fn(|i| {
        let (a, b) = (corners[i], corners[(i + 1) % 3]);
        b.y < a.y || (b.y == a.y && b.x > a.x)
    });
    let xs = corners.map(|p| p.x);
    let ys = corners.map(|p| p.y);
    let min = |v: [f64; 3]| v[0].min(v[1]).min(v[2]);
    let max = |v: [f64; 3]| v[0].max(v[1]).max(v[2]);
    Some(Triangle {
        corners,
        top_left,
        to_texture: to * from.inverse(),
        bounds: (min(xs), min(ys), max(xs), max(ys)),
    })
}

impl Triangle {
    fn passes(&self, i: usize, p: Point) -> bool {
        let e = edge(self.corners[i], self.corners[(i + 1) % 3], p);
        e > 0.0 || (e == 0.0 && self.top_left[i])
    }

    #[cfg(test)]
    fn covers(&self, p: Point) -> bool {
        (0..3).all(|i| self.passes(i, p))
    }

    /// The run of subsamples `from..to` in `lo..hi` on the row at `y` that the triangle covers,
    /// where subsample `sx` lies at `left + (sx + 0.5) * step`. Each edge test is monotone in x
    /// on a row: `edge` is a fixed product minus a constant times `x - a.x`, and rounding is
    /// monotone. So the covered subsamples of a row form one run, and finding its ends with the
    /// exact test gives the same set as testing every subsample.
    fn span(&self, y: f64, left: f64, step: f64, lo: usize, hi: usize) -> (usize, usize) {
        let at = |sx: usize| Point::new(left + (sx as f64 + 0.5) * step, y);
        let (mut from, mut to) = (lo, hi);
        for i in 0..3 {
            if from >= to {
                break;
            }
            let (a, b) = (self.corners[i], self.corners[(i + 1) % 3]);
            if a.y == b.y {
                // Level edge: the test does not depend on x.
                if !self.passes(i, at(from)) {
                    return (lo, lo);
                }
                continue;
            }
            // Where the edge's line crosses this row, as a subsample index, to start the search.
            let cross = a.x + (b.x - a.x) * (y - a.y) / (b.y - a.y);
            let guess = ((cross - left) / step - 0.5).ceil();
            let guess = if guess.is_finite() {
                (guess.max(from as f64) as usize).clamp(from, to)
            } else {
                from
            };
            // The first index of the second part, between `from` and `to`, where the test flips
            // from `first` to `!first`.
            let first = b.y > a.y;
            let mut k = guess;
            while k < to && self.passes(i, at(k)) == first {
                k += 1;
            }
            while k > from && self.passes(i, at(k - 1)) != first {
                k -= 1;
            }
            if first {
                to = k;
            } else {
                from = k;
            }
        }
        if from >= to { (lo, lo) } else { (from, to) }
    }
}

/// A rasterized mesh: straight-alpha RGBA rows at device pixels from `origin`.
pub(super) struct Raster {
    pub(super) origin: (i64, i64),
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) rgba: Vec<u8>,
}

/// PNG dimensions must fit in u32 even when the device coordinates are wider.
fn raster_extent(min: i64, max: i64) -> Result<u32> {
    let length = max.checked_sub(min).ok_or(TOO_LARGE)?;
    u32::try_from(length).map_err(|_| TOO_LARGE.into())
}

pub(super) fn rasterize(
    texture: &Texture,
    rest: &[Point],
    device: &[Point],
    triangles: &[[usize; 3]],
    clip: (f64, f64),
    coverage_only: bool,
) -> Result<Option<Raster>> {
    let tris: Vec<Triangle> = triangles
        .iter()
        .filter_map(|t| triangle(t.map(|i| device[i]), t.map(|i| rest[i])))
        .collect();
    if tris.is_empty() {
        return Ok(None);
    }
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for t in &tris {
        x0 = x0.min(t.bounds.0);
        y0 = y0.min(t.bounds.1);
        x1 = x1.max(t.bounds.2);
        y1 = y1.max(t.bounds.3);
    }
    // Keep a generous margin around the viewport so a parent's later transform can still
    // reveal a little more; beyond that nothing is visible without a camera.
    let margin = MARGIN as f64;
    let x0 = x0.max(-margin).floor() as i64;
    let y0 = y0.max(-margin).floor() as i64;
    let x1 = x1.min(clip.0 + margin).ceil() as i64;
    let y1 = y1.min(clip.1 + margin).ceil() as i64;
    if x1 <= x0 || y1 <= y0 {
        return Ok(None);
    }
    let (w, h) = (raster_extent(x0, x1)?, raster_extent(y0, y1)?);
    let (width, height) = (w as usize, h as usize);
    let bytes = width
        .checked_mul(height)
        .and_then(|n| n.checked_mul(4))
        .ok_or(TOO_LARGE)?;
    let sw = width.checked_mul(SUB).ok_or(TOO_LARGE)?;
    let samples = sw.checked_mul(BAND * SUB).ok_or(TOO_LARGE)?;
    let mut rgba = buffer(bytes)?;
    let mut owner = buffer(samples)?;
    rgba.resize(bytes, 0u8);
    owner.resize(samples, u32::MAX);
    let step = 1.0 / SUB as f64;
    let mut band_start = 0;
    while band_start < height {
        let band_rows = BAND.min(height - band_start);
        owner[..sw * band_rows * SUB].fill(u32::MAX);
        let band_y0 = (y0 + band_start as i64) as f64;
        let band_y1 = band_y0 + band_rows as f64;
        for (index, t) in tris.iter().enumerate() {
            if t.bounds.3 < band_y0 || t.bounds.1 > band_y1 {
                continue;
            }
            let sy_from = (((t.bounds.1 - band_y0) * SUB as f64 - 0.5).floor().max(0.0)) as usize;
            let sy_to = ((((t.bounds.3 - band_y0) * SUB as f64 - 0.5).ceil() + 1.0).max(0.0)
                as usize)
                .min(band_rows * SUB);
            let sx_from = (((t.bounds.0 - x0 as f64) * SUB as f64 - 0.5)
                .floor()
                .max(0.0)) as usize;
            let sx_to = ((((t.bounds.2 - x0 as f64) * SUB as f64 - 0.5).ceil() + 1.0).max(0.0)
                as usize)
                .min(sw);
            for sy in sy_from..sy_to {
                let y = band_y0 + (sy as f64 + 0.5) * step;
                let (from, to) = t.span(y, x0 as f64, step, sx_from, sx_to.max(sx_from));
                if from < to {
                    owner[sy * sw + from..sy * sw + to].fill(index as u32);
                }
            }
        }
        for row in 0..band_rows {
            for col in 0..width {
                let mut counts: [(u32, u32); SUB * SUB] = [(u32::MAX, 0); SUB * SUB];
                let mut distinct = 0;
                // Most pixels lie inside one triangle or none: skip the tally for them.
                let base = row * SUB * sw + col * SUB;
                let only = owner[base];
                if (0..SUB).all(|sy| owner[base + sy * sw..][..SUB].iter().all(|&w| w == only)) {
                    if only == u32::MAX {
                        continue;
                    }
                    counts[0] = (only, (SUB * SUB) as u32);
                    distinct = 1;
                }
                let tally = distinct == 0;
                for sy in (0..SUB).filter(|_| tally) {
                    let line = &owner[(row * SUB + sy) * sw + col * SUB..];
                    for &who in &line[..SUB] {
                        if who == u32::MAX {
                            continue;
                        }
                        match counts[..distinct].iter_mut().find(|c| c.0 == who) {
                            Some(c) => c.1 += 1,
                            None => {
                                counts[distinct] = (who, 1);
                                distinct += 1;
                            }
                        }
                    }
                }
                if distinct == 0 {
                    continue;
                }
                let centre = Point::new(
                    (x0 + col as i64) as f64 + 0.5,
                    (y0 + (band_start + row) as i64) as f64 + 0.5,
                );
                let mut sum = [0f32; 4];
                for &(who, n) in &counts[..distinct] {
                    let share = n as f32 / (SUB * SUB) as f32;
                    let color = if coverage_only {
                        [1.0; 4]
                    } else {
                        let uv = tris[who as usize].to_texture * centre;
                        texture.sample(uv.x, uv.y)
                    };
                    for k in 0..4 {
                        sum[k] += color[k] * share;
                    }
                }
                let a = sum[3].min(1.0);
                if a <= 0.0 {
                    continue;
                }
                let at = ((band_start + row) * width + col) * 4;
                for k in 0..3 {
                    rgba[at + k] = ((sum[k] / a).clamp(0.0, 1.0) * 255.0).round() as u8;
                }
                rgba[at + 3] = (a * 255.0).round() as u8;
            }
        }
        band_start += band_rows;
    }
    Ok(Some(Raster {
        origin: (x0, y0),
        width: w,
        height: h,
        rgba,
    }))
}

pub(super) fn encode(raster: &Raster) -> Result<String> {
    let mut bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut bytes, raster.width, raster.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Fastest);
        let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
        writer
            .write_image_data(&raster.rgba)
            .map_err(|e| e.to_string())?;
    }
    Ok(base64::engine::general_purpose::STANDARD.encode(bytes))
}

/// Paint one mesh into the picture of its parent space.
pub(crate) fn paint(ctx: &mut Context, mesh: Node, picture: &mut String) -> Result<()> {
    let raw = mesh.unqualified_attribute("points").unwrap_or("");
    let rest: Vec<Point> = rest_points(raw)
        .map_err(|e| ctx.error(mesh, &e))?
        .into_iter()
        .map(|(x, y)| Point::new(x, y))
        .collect();
    let tris = triangles(
        mesh.unqualified_attribute("triangles").unwrap_or(""),
        rest.len(),
    )
    .map_err(|e| ctx.error(mesh, &e))?;
    let texture = texture(ctx, mesh)?;
    let flat = flat_points(ctx, mesh)?;
    let device_map = device(ctx, mesh)?;
    if device_map.determinant() == 0.0 {
        return Ok(());
    }
    let device: Vec<Point> = flat.iter().map(|p| device_map * *p).collect();
    let Some(raster) = rasterize(
        &texture,
        &rest,
        &device,
        &tris,
        ctx.viewport_size(),
        ctx.meshes.coverage,
    )
    .map_err(|e| ctx.error(mesh, &e))?
    else {
        return Ok(());
    };
    let back = device_map.inverse().as_coeffs();
    picture.push_str(&format!(
        r#"<image x="{}" y="{}" width="{}" height="{}" transform="matrix({} {} {} {} {} {})" href="data:image/png;base64,{}"/>"#,
        raster.origin.0,
        raster.origin.1,
        raster.width,
        raster.height,
        back[0],
        back[1],
        back[2],
        back[3],
        back[4],
        back[5],
        encode(&raster).map_err(|e| ctx.error(mesh, &e))?
    ));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid(columns: usize, rows: usize, w: f64, h: f64) -> Lattice {
        Lattice {
            origin: Point::new(0.0, 0.0),
            size: (w, h),
            columns,
            rows,
            points: (0..=rows)
                .flat_map(|j| {
                    (0..=columns).map(move |i| {
                        Point::new(w * i as f64 / columns as f64, h * j as f64 / rows as f64)
                    })
                })
                .collect(),
        }
    }

    #[test]
    fn a_rest_lattice_is_the_identity_inside_and_outside() {
        let lattice = grid(3, 2, 90.0, 40.0);
        for p in [
            (0.0, 0.0),
            (45.0, 20.0),
            (-30.0, 55.0),
            (130.0, -9.0),
            (90.0, 40.0),
        ] {
            let q = lattice.map(Point::new(p.0, p.1));
            assert!(
                (q.x - p.0).abs() < 1e-9 && (q.y - p.1).abs() < 1e-9,
                "{p:?} → {q:?}"
            );
        }
    }

    #[test]
    fn a_moved_corner_bends_its_cell_and_extends_linearly() {
        let mut lattice = grid(1, 1, 10.0, 10.0);
        lattice.points[3] = Point::new(20.0, 20.0); // bottom-right corner doubled
        let mid = lattice.map(Point::new(5.0, 5.0));
        assert!((mid.x - 7.5).abs() < 1e-9 && (mid.y - 7.5).abs() < 1e-9);
        // Past the right rim at v = 0.5 the map continues along the rim's derivative.
        let rim = lattice.map(Point::new(10.0, 5.0));
        let out = lattice.map(Point::new(15.0, 5.0));
        let further = lattice.map(Point::new(20.0, 5.0));
        assert!(((out - rim) - (further - out)).hypot() < 1e-9);
    }

    #[test]
    fn a_row_span_is_the_set_of_covered_subsamples() {
        // A small deterministic generator, so the case needs no dependency.
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 11) as f64 / (1u64 << 53) as f64
        };
        let step = 0.25;
        for case in 0..4000 {
            // Some cases snap corners to the subsample grid, so samples fall on edges exactly.
            let snap = case % 3 == 0;
            let mut corner = || {
                let (x, y) = (next() * 40.0 - 4.0, next() * 40.0 - 4.0);
                if snap {
                    Point::new((x * 8.0).round() / 8.0, (y * 8.0).round() / 8.0)
                } else {
                    Point::new(x, y)
                }
            };
            let device = [corner(), corner(), corner()];
            let Some(t) = triangle(device, device) else {
                continue;
            };
            for sy in 0..160 {
                let y = -4.0 + (sy as f64 + 0.5) * step;
                let expected: Vec<usize> = (0..160)
                    .filter(|&sx| t.covers(Point::new(-4.0 + (sx as f64 + 0.5) * step, y)))
                    .collect();
                let (from, to) = t.span(y, -4.0, step, 0, 160);
                assert_eq!(
                    (from..to).collect::<Vec<_>>(),
                    expected,
                    "case {case} row {sy}"
                );
            }
        }
    }

    #[test]
    fn unrepresentable_rasters_are_refused_before_allocation() {
        assert!(raster_extent(-MARGIN, i64::MAX).is_err());
        assert!(raster_extent(0, i64::from(u32::MAX) + 1).is_err());
        let texture = Texture {
            width: 1,
            height: 1,
            rgba: vec![[1.0; 4]],
        };
        let n = f64::from(u32::MAX);
        let points = [Point::ORIGIN, Point::new(n, 0.0), Point::new(0.0, n)];
        assert!(rasterize(&texture, &points, &points, &[[0, 1, 2]], (n, n), false).is_err());
    }

    #[test]
    fn shared_edges_cover_each_subsample_once() {
        let texture = Texture {
            width: 2,
            height: 2,
            rgba: vec![[1.0, 1.0, 1.0, 1.0]; 4],
        };
        let rest = [(0.0, 0.0), (2.0, 0.0), (2.0, 2.0), (0.0, 2.0)].map(|p| Point::new(p.0, p.1));
        let device =
            [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)].map(|p| Point::new(p.0, p.1));
        let raster = rasterize(
            &texture,
            &rest,
            &device,
            &[[0, 1, 2], [0, 2, 3]],
            (100.0, 100.0),
            false,
        )
        .unwrap()
        .unwrap();
        // The diagonal is shared: every pixel inside is exactly opaque white, no seam.
        for y in 0..10 {
            for x in 0..10 {
                let at = (y * raster.width as usize + x) * 4;
                assert_eq!(
                    &raster.rgba[at..at + 4],
                    &[255, 255, 255, 255],
                    "({x}, {y})"
                );
            }
        }
    }
}
