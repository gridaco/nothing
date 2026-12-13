//! Geometry and validation shared by painted rig readers. No rasterizer state.
use crate::UnqualifiedAttributes;
use kurbo::Point;
use roxmltree::Node;
type Result<T> = std::result::Result<T, String>;
fn tag<'i>(node: Node<'_, 'i>) -> &'i str {
    node.tag_name().name()
}

pub mod clip;
pub mod order;

fn tokens(raw: &str) -> impl Iterator<Item = &str> {
    raw.split(|c: char| c == ',' || c.is_ascii_whitespace())
        .filter(|t| !t.is_empty())
}

pub fn triangles(raw: &str, points: usize) -> Result<Vec<[usize; 3]>> {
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

pub fn rest_points(raw: &str) -> Result<Vec<(f64, f64)>> {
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
pub fn check_point_track(track: Node) -> Result<()> {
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
pub fn check(mesh: Node) -> Result<()> {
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
    let href = mesh
        .unqualified_attribute("href")
        .ok_or("missing required attribute href")?;
    let path = std::path::Path::new(href);
    if !path.is_relative() || href.contains(':') {
        return Err("a mesh requires a local relative reference".into());
    }
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("png"))
    {
        return Err("a mesh paints a PNG".into());
    }
    if mesh.ancestors().any(|n| n.has_tag_name("plane")) {
        return Err("a mesh cannot be inside a plane".into());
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

fn check_lattice_size(columns: usize, rows: usize, count: usize) -> Result<()> {
    let expected = (columns + 1) * (rows + 1);
    if count != expected {
        return Err(format!(
            "a warp of {columns} × {rows} cells has {expected} points, not {count}"
        ));
    }
    Ok(())
}

/// Document checks of one `warp`.
pub fn check_warp(warp: Node) -> Result<()> {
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
        check_lattice_size(columns, rows, points.len())?;
    }
    Ok(())
}

/// A warp's rest rectangle and deformed control points, sampled at one instant.
pub struct Lattice {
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
    pub fn map(&self, p: Point) -> Point {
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
pub fn in_warp(node: Node) -> bool {
    node.ancestors().skip(1).any(|n| n.has_tag_name("warp"))
}

/// Resolve the lattice once for the warp at the current instant.
pub fn lattice(sample: &crate::Sample, warp: Node) -> Result<Lattice> {
    let columns = cells(warp, "columns")?;
    let rows = cells(warp, "rows")?;
    let x = extent(warp, "x", false)?;
    let y = extent(warp, "y", false)?;
    let width = extent(warp, "width", true)?;
    let height = extent(warp, "height", true)?;
    let points: Vec<Point> = if warp.has_unqualified_attribute("points") {
        sample
            .points(warp)?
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
    // Keep corner indexing valid even if the reader skipped its schema checks.
    check_lattice_size(columns, rows, points.len())?;
    Ok(Lattice {
        origin: Point::new(x, y),
        size: (width, height),
        columns,
        rows,
        points,
    })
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
}
