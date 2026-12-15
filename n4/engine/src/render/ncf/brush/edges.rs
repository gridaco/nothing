//! Pixel ownership for a tonal triangle in the CPU mask's device space.
//! Match the pinned Skia rasterizer (SkEdge::setLine and SkScan::FillTriangle).
//! The unbroken edge and one of the two shorter edges bound each row.

use skia_safe::Point;

/// Produce three row boundaries followed by (first x, x advance) for
/// the full, upper and lower edges. Each interval is half open. At row
/// `y`, the pixel boundary is `(x + advance * (y - first_row)) >> 16`.
/// Use the smaller boundary on the left, regardless of winding.
pub(super) fn setup(points: [Point; 3]) -> Option<[i32; 9]> {
    // Beyond this range Skia switches to general path clipping.
    const LIMIT: f32 = 16_383.;
    if !points
        .iter()
        .all(|p| p.x.abs() <= LIMIT && p.y.abs() <= LIMIT)
    {
        return None;
    }
    // Quantize before clipping. Even vertices outside the mask contribute
    // to the slope, and truncation toward zero matters for negative values.
    let mut vertices = points.map(|p| [(p.x * 64.) as i32, (p.y * 64.) as i32]);
    vertices.sort_unstable_by_key(|v| v[1]);
    let [a, b, c] = vertices;
    let [top, mid, bottom] = vertices.map(|[_, y]| (y + 32) >> 6);
    let [x, dx] = edge(a, c, top, bottom);
    let [u, du] = edge(a, b, top, mid);
    let [v, dv] = edge(b, c, mid, bottom);
    Some([top, mid, bottom, x, dx, u, du, v, dv])
}

fn edge([x, y]: [i32; 2], end: [i32; 2], first: i32, last: i32) -> [i32; 2] {
    if first == last {
        return [0; 2];
    }
    let dx = end[0] - x;
    let dy = end[1] - y;
    // The slope has 16 fractional bits. The narrow division is exact
    // even at i32::MIN, while the wide division saturates symmetrically.
    let step = if i16::try_from(dx).is_ok() {
        (dx << 16) / dy
    } else {
        let limit = i64::from(i32::MAX);
        ((i64::from(dx) << 16) / i64::from(dy)).clamp(-limit, limit) as i32
    };
    // Snap the first intersection down to a 1/64 pixel before stepping.
    // Include the half-pixel rounding bias once for the entire edge.
    let offset = first * 64 + 32 - y;
    let start = x + ((i64::from(step) * i64::from(offset)) >> 16) as i32;
    [(start << 10) + (1 << 15), step]
}

/// Conservative pixel bounds for binning, clipped to the mask.
/// Right and bottom are exclusive. Each edge is monotone on its rows,
/// so only the two visible endpoints are needed.
pub(super) fn bounds(edges: &[i32; 9], size: [u32; 2]) -> Option<[u32; 4]> {
    band(edges, size, 0, size[1])
}

pub(super) fn band(edges: &[i32; 9], size: [u32; 2], from: u32, to: u32) -> Option<[u32; 4]> {
    let [top, mid, bottom, x, dx, u, du, v, dv] = *edges;
    let first = top.max(from as i32);
    let end = bottom.min(size[1].min(to) as i32);
    if first >= end {
        return None;
    }
    let mut left = size[0] as i32;
    let mut right = 0;
    for (from, to, start, step) in [
        (top, bottom, x, dx),
        (top, mid, u, du),
        (mid, bottom, v, dv),
    ] {
        let lo = first.max(from);
        let hi = end.min(to);
        if lo < hi {
            let at = |row: i32| (start + step * (row - from)) >> 16;
            let (a, b) = (at(lo), at(hi - 1));
            left = left.min(a.min(b));
            right = right.max(a.max(b));
        }
    }
    let left = left.max(0);
    let right = right.min(size[0] as i32);
    (left < right).then_some([left as u32, first as u32, right as u32, end as u32])
}

#[cfg(test)]
mod tests {
    use super::*;
    use skia_safe::{BlendMode, Color, Paint, surfaces, vertices};

    #[test]
    fn triangle_rows_match_cpu_vertices() {
        const SIZE: [u32; 2] = [17, 13];
        let mut surface = surfaces::raster_n32_premul((17, 13)).unwrap();
        let cases = [
            [(0., 0.), (17., 0.), (0., 13.)],
            [(0., 13.), (17., 0.), (17., 13.)],
            [(2.5, 1.5), (7.5, 11.5), (12.5, 1.5)],
            [(14.501, 3.499), (0.125, 2.093), (8.23, 11.87)],
            [(18.12, 11.01), (-3.18, -5.81), (3.495, 4.499)],
            [(5.6, -4.3), (-3.2, -1.2), (8.7, 17.6)],
            [(4., 2.01), (12., 2.4), (1., 2.1)],
            [(-1000., 3.49), (1200., 3.5), (5., 13.)],
        ];
        for triangle in cases {
            let points = triangle.map(Point::from);
            let edges = setup(points).unwrap();
            let clip = bounds(&edges, SIZE);
            let [top, mid, bottom, x, dx, u, du, v, dv] = edges;
            let mut mesh = vertices::Builder::new(
                vertices::VertexMode::Triangles,
                3,
                0,
                vertices::BuilderFlags::empty(),
            );
            mesh.positions().copy_from_slice(&points);
            surface.canvas().clear(Color::TRANSPARENT).draw_vertices(
                &mesh.detach(),
                BlendMode::Modulate,
                &Paint::default(),
            );
            let map = surface.peek_pixels().unwrap();
            let bytes = map.bytes().unwrap();
            for row in 0..SIZE[1] as i32 {
                let (a, b) = if !(top..bottom).contains(&row) {
                    (0, 0)
                } else {
                    let a = (x + dx * (row - top)) >> 16;
                    let b = if row < mid {
                        (u + du * (row - top)) >> 16
                    } else {
                        (v + dv * (row - mid)) >> 16
                    };
                    (a, b)
                };
                for col in 0..SIZE[0] as i32 {
                    let inside = (a.min(b)..a.max(b)).contains(&col);
                    let index = row as usize * map.row_bytes() + col as usize * 4;
                    assert_eq!(inside, bytes[index + 3] != 0, "{points:?} at {col},{row}");
                    if inside {
                        let [l, t, r, b] = clip.unwrap();
                        assert!((l..r).contains(&(col as u32)) && (t..b).contains(&(row as u32)));
                    }
                }
            }
        }
    }

    #[test]
    fn clipped_rows_and_path_fallback_are_distinct() {
        let offscreen = [(-12., 0.), (-4., 7.), (-1., 0.)].map(Point::from);
        let triangle = setup(offscreen).unwrap();
        assert_eq!(bounds(&triangle, [17, 13]), None);
        for x in [-16_384., 16_384., f32::NAN] {
            assert!(setup([(x, 0.), (12., 1.), (0., 4.)].map(Point::from)).is_none());
        }
    }
}
