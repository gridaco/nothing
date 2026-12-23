//! Device-to-texture coefficients for the affine triangles in tone.wgsl.
//! Keep the rounding boundaries of SkMatrix::PolyToPoly and setConcat.

use skia_safe::{Matrix, Point, Scalar};

type Affine = [f32; 6];
const IDENTITY: Affine = [1., 0., 0., 0., 1., 0.];

// Poly3Proc takes point 2 along x and point 1 along y. Subtract in f32.
fn basis(p: &[Point]) -> Affine {
    let o = p[0];
    [
        p[2].x - o.x,
        p[1].x - o.x,
        o.x,
        p[2].y - o.y,
        p[1].y - o.y,
        o.y,
    ]
}

// General affine product. Narrow each double dot product *before* adding
// the translation. Reassociating the two products can change a gray byte.
fn concat([a, b, c, d, e, f]: Affine, right: Affine) -> Affine {
    let [p, q, r, s, t, u] = right.map(f64::from);
    let row = |x: f32, y: f32, z: f32| {
        let (x, y) = (f64::from(x), f64::from(y));
        [
            (x * p + y * s) as f32,
            (x * q + y * t) as f32,
            (x * r + y * u) as f32 + z,
        ]
    };
    let [a, b, c] = row(a, b, c);
    let [d, e, f] = row(d, e, f);
    [a, b, c, d, e, f]
}

fn skia(pos: &[Point], uv: &[Point], inverse: &Matrix) -> Option<Affine> {
    let local = Matrix::poly_to_poly(pos, uv)?;
    let map = Matrix::concat(&local, inverse);
    Some(std::array::from_fn(|i| map[i]))
}

/// Both slices are one triangle. A failed position inverse skips just
/// this triangle. A nonfinite result sends the whole mark back to Skia.
pub(super) fn texture_map(pos: &[Point], uv: &[Point], inverse: &Matrix) -> Option<Affine> {
    let [a, b, c, d, e, f] = basis(pos).map(f64::from);
    if b == 0. && d == 0. {
        // Scale/translate inversion uses f32 and has no determinant cutoff.
        return skia(pos, uv, inverse);
    }
    let det = a * e - b * d;
    const CUTOFF: f32 = f32::NEARLY_ZERO * f32::NEARLY_ZERO * f32::NEARLY_ZERO;
    if (det as f32).abs() <= CUTOFF {
        return None;
    }
    let scale = 1. / det;
    let inv = [e, -b, b * f - e * c, -d, a, d * c - a * f].map(|x| (x * scale) as f32);
    if !inv.iter().all(|v| v.is_finite()) {
        return None;
    }

    // A collapsed texture edge is valid on the fringe. Identity products
    // copy their other operand, including the sign of zero.
    let tex = basis(uv);
    let local = if tex == IDENTITY {
        inv
    } else {
        concat(tex, inv)
    };
    if local[1] == 0. && local[3] == 0. {
        // Let Skia handle its special scale/translate concatenation.
        return skia(pos, uv, inverse);
    }
    let device = std::array::from_fn(|i| inverse[i]);
    Some(if device == IDENTITY {
        local
    } else {
        concat(local, device)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coefficients_match_skia_bit_for_bit() {
        let cutoff = 2_f32.powi(-36);
        let inv_map = [
            Matrix::new_identity(),
            Matrix::scale_translate((-1.5, 0.875), (15.25, -0.)),
            Matrix::new_all(1.25, 0.13, -91.75, 0.7, 0.99, 32.3, 0., 0., 1.),
        ];
        for pos in [
            [(1.3, -21.7), (1.5, -20.1), (90.6, 11.4)],
            [(0., 0.), (8., 0.), (8., 8.)],
            // A single-precision determinant would cancel to zero.
            [
                (0., 0.),
                (8195. / 64., 8193. / 64.),
                (8193. / 64., 8191. / 64.),
            ],
            [(0., 0.), (1., cutoff), (1., 0.)],
            [(0., 0.), (1., cutoff.next_up()), (1., 0.)],
            [(0., 0.), (0., cutoff), (1., 0.)],
            [(-0., 0.), (0., 1.), (1., -0.)],
        ] {
            let pos = pos.map(Point::from);
            for uv in [
                // Both halves of a band, a collapsed fringe and identity.
                [(3.1, 2.5), (3.1, 5.0), (17.8, 2.5)],
                [(17.8, 2.5), (3.1, 5.0), (17.8, 5.0)],
                [(3.1, 0.), (3.1, 0.), (17.8, 0.)],
                [(-0., 0.), (0., 1.), (1., -0.)],
                // The 8 × 8 triangle gives a scale/translate local map.
                [(2., 4.), (18., 4.), (18., 20.)],
            ] {
                let uv = uv.map(Point::from);
                for inverse in &inv_map {
                    let bits = |m: Affine| m.map(f32::to_bits);
                    assert_eq!(
                        texture_map(&pos, &uv, inverse).map(bits),
                        skia(&pos, &uv, inverse).map(bits),
                        "{pos:?} {uv:?} {inverse:?}"
                    );
                }
            }
        }
    }
}
