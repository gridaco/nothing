//! The five authored values of a layer's transform, the matrix made from them
//! and the values read back from a matrix. A gesture in the picture changes the
//! matrix. What is written is the values.
//!
//! `M = T(position) · T(pivot) · R(rotation) · K(skew) · S(scale) · T(−pivot)`
//!
//! Points are columns and y points down, so a positive rotation is clockwise on
//! screen. `K` is `skewX` of CSS and SVG.

/// A value the matrix does not determine below this is kept from the hint.
const FLAT: f64 = 1e-9;

/// Rows of an affine map: `x′ = a·x + c·y + e` and `y′ = b·x + d·y + f`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub e: f64,
    pub f: f64,
}

impl Affine {
    pub const IDENTITY: Self = Self {
        a: 1.,
        b: 0.,
        c: 0.,
        d: 1.,
        e: 0.,
        f: 0.,
    };

    /// From the two rows the geometry report gives: `[[a, c, e], [b, d, f]]`.
    pub fn from_rows([[a, c, e], [b, d, f]]: [[f64; 3]; 2]) -> Self {
        Self { a, b, c, d, e, f }
    }

    pub(super) fn rows(self) -> [[f64; 3]; 2] {
        [[self.a, self.c, self.e], [self.b, self.d, self.f]]
    }

    pub fn translation([x, y]: [f64; 2]) -> Self {
        Self {
            e: x,
            f: y,
            ..Self::IDENTITY
        }
    }

    /// A turn of `degrees` about `center`.
    pub fn rotation(degrees: f64, center: [f64; 2]) -> Self {
        Values {
            pivot: center,
            rotation: degrees,
            ..Values::default()
        }
        .matrix()
    }

    /// A scale by `factors` along the axes, about `center`.
    pub fn scale(factors: [f64; 2], center: [f64; 2]) -> Self {
        Values {
            pivot: center,
            scale: factors,
            ..Values::default()
        }
        .matrix()
    }

    /// `self` after `first`: the map that applies `first`, then `self`.
    pub fn after(self, first: Self) -> Self {
        Self {
            a: self.a * first.a + self.c * first.b,
            b: self.b * first.a + self.d * first.b,
            c: self.a * first.c + self.c * first.d,
            d: self.b * first.c + self.d * first.d,
            e: self.a * first.e + self.c * first.f + self.e,
            f: self.b * first.e + self.d * first.f + self.f,
        }
    }

    pub fn determinant(self) -> f64 {
        self.a * self.d - self.b * self.c
    }

    /// Nothing for a map that flattens the plane.
    pub fn inverse(self) -> Option<Self> {
        let det = self.determinant();
        let size = (self.a.hypot(self.b)) * (self.c.hypot(self.d));
        if !det.is_finite() || det.abs() <= FLAT * size.max(FLAT) {
            return None;
        }
        let (a, b, c, d) = (self.d / det, -self.b / det, -self.c / det, self.a / det);
        Some(Self {
            a,
            b,
            c,
            d,
            e: -(a * self.e + c * self.f),
            f: -(b * self.e + d * self.f),
        })
    }

    pub fn apply(self, [x, y]: [f64; 2]) -> [f64; 2] {
        [
            self.a * x + self.c * y + self.e,
            self.b * x + self.d * y + self.f,
        ]
    }
}

/// What a file says about where a layer is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Values {
    /// Where the layer's origin lands, in pixels of the parent.
    pub position: [f64; 2],
    /// The point the layer turns, skews and scales about, in its own pixels.
    pub pivot: [f64; 2],
    /// Degrees, clockwise on screen. More than a full turn is kept.
    pub rotation: f64,
    /// Degrees, within a quarter turn either way.
    pub skew: f64,
    pub scale: [f64; 2],
}

impl Default for Values {
    fn default() -> Self {
        Self {
            position: [0.; 2],
            pivot: [0.; 2],
            rotation: 0.,
            skew: 0.,
            scale: [1.; 2],
        }
    }
}

impl Values {
    pub fn matrix(&self) -> Affine {
        let (sin, cos) = self.rotation.to_radians().sin_cos();
        let tan = self.skew.to_radians().tan();
        let [sx, sy] = self.scale;
        let (a, b) = (sx * cos, sx * sin);
        let (c, d) = (sy * (tan * cos - sin), sy * (tan * sin + cos));
        let [px, py] = self.pivot;
        Affine {
            a,
            b,
            c,
            d,
            e: self.position[0] + px - (a * px + c * py),
            f: self.position[1] + py - (b * px + d * py),
        }
    }

    /// The values of `matrix`, as close to `self` as the matrix allows.
    ///
    /// The pivot is kept. One linear map can be written two ways: a rotation
    /// with a scale, or that rotation plus 180 with both scales negated. While
    /// the picture is not mirrored against `self`, both scales keep their signs,
    /// so a turn of any size is a change of rotation. When it is mirrored, one
    /// axis has flipped, and the way whose rotation is nearer says which. The
    /// rotation is on the turn nearest `self`. A value the matrix does not
    /// determine, at a scale of zero, is kept.
    pub fn read(&self, matrix: Affine) -> Self {
        let Affine { a, b, c, d, e, f } = matrix;
        let length = a.hypot(b);
        let (rotation, sx) = if length > FLAT {
            let [hx, hy] = self.scale;
            let mirrored = matrix.determinant() * hx * hy < 0.;
            let mut best: Option<(f64, f64, f64)> = None;
            for sign in [1., -1.] {
                if hx * hy != 0. && !mirrored && sign * hx < 0. {
                    continue;
                }
                let angle = (sign * b).atan2(sign * a).to_degrees();
                let rotation = angle + 360. * ((self.rotation - angle) / 360.).round();
                let distance = (rotation - self.rotation).abs();
                if best.is_none_or(|(nearest, ..)| distance < nearest - FLAT) {
                    best = Some((distance, rotation, sign * length));
                }
            }
            let (_, rotation, sx) = best.expect("one way to write a linear map is always allowed");
            (rotation, sx)
        } else {
            (self.rotation, 0.)
        };
        let (sin, cos) = rotation.to_radians().sin_cos();
        let sy = -c * sin + d * cos;
        // Skew stays within a quarter turn either way. The sign of sy is a flip.
        let skew = if sy.abs() > FLAT {
            ((c * cos + d * sin) / sy).atan().to_degrees()
        } else {
            self.skew
        };
        let [px, py] = self.pivot;
        Self {
            position: [e - px + a * px + c * py, f - py + b * px + d * py],
            pivot: self.pivot,
            rotation,
            skew,
            scale: [sx, sy],
        }
    }

    /// The values after `edit`, a change in the pixels of the picture, for a
    /// layer under `parent`, the map from the parent's pixels to the picture.
    /// Nothing where the parent is flat.
    pub fn edited(&self, edit: Affine, parent: Affine) -> Option<Self> {
        let local = parent
            .inverse()?
            .after(edit)
            .after(parent)
            .after(self.matrix());
        Some(self.read(local))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small generator, so the cases are the same on every run.
    struct Cases(u64);

    impl Cases {
        fn unit(&mut self) -> f64 {
            // SplitMix64.
            self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
        }

        fn within(&mut self, low: f64, high: f64) -> f64 {
            low + (high - low) * self.unit()
        }

        fn scale(&mut self, flips: bool) -> f64 {
            let value = self.within(0.05, 4.);
            if flips && self.unit() < 0.3 {
                -value
            } else {
                value
            }
        }

        fn values(&mut self, flips: bool, skew: bool) -> Values {
            Values {
                position: [self.within(-2000., 2000.), self.within(-2000., 2000.)],
                pivot: [self.within(-500., 500.), self.within(-500., 500.)],
                rotation: self.within(-1500., 1500.),
                skew: if skew && self.unit() < 0.5 {
                    self.within(-75., 75.)
                } else {
                    0.
                },
                scale: [self.scale(flips), self.scale(flips)],
            }
        }
    }

    fn list(v: &Values) -> [f64; 9] {
        [
            v.position[0],
            v.position[1],
            v.pivot[0],
            v.pivot[1],
            v.rotation,
            v.skew,
            v.scale[0],
            v.scale[1],
            0.,
        ]
    }

    fn rows(m: Affine) -> [f64; 6] {
        [m.a, m.b, m.c, m.d, m.e, m.f]
    }

    #[track_caller]
    fn close(actual: &[f64], expected: &[f64], tolerance: f64) {
        for (a, e) in actual.iter().zip(expected) {
            assert!(
                (a - e).abs() <= tolerance * 1_f64.max(a.abs()).max(e.abs()),
                "{actual:?} != {expected:?}"
            );
        }
    }

    #[test]
    fn values_survive_their_own_matrix_through_turns_flips_skew_and_zero() {
        let mut cases = Cases(12);
        for round in 0..20_000 {
            let mut values = cases.values(true, true);
            match round % 8 {
                5 => values.scale[0] = 0.,
                6 => values.scale[1] = 0.,
                7 => values.scale = [0.; 2],
                _ => {}
            }
            close(&list(&values.read(values.matrix())), &list(&values), 1e-6);
        }
    }

    #[test]
    fn any_matrix_is_rebuilt_from_its_values() {
        let mut cases = Cases(7);
        for _ in 0..20_000 {
            let matrix = Affine {
                a: cases.within(-3., 3.),
                b: cases.within(-3., 3.),
                c: cases.within(-3., 3.),
                d: cases.within(-3., 3.),
                e: cases.within(-900., 900.),
                f: cases.within(-900., 900.),
            };
            if matrix.determinant().abs() < 0.05 {
                continue;
            }
            let values = Values::default().read(matrix);
            close(&rows(values.matrix()), &rows(matrix), 1e-6);
            assert!(values.skew.abs() < 90. && values.rotation.abs() <= 180.);
        }
    }

    #[test]
    fn a_turn_changes_rotation_and_position_only_and_turns_add_up() {
        let mut cases = Cases(3);
        for _ in 0..5_000 {
            let values = cases.values(true, true);
            // A parent that keeps shapes: turned and scaled alike on both axes.
            let size = cases.within(0.2, 3.);
            let parent = Values {
                scale: [size; 2],
                ..cases.values(false, false)
            }
            .matrix();
            let angle = cases.within(-170., 170.);
            let about = [cases.within(0., 960.), cases.within(0., 540.)];
            let after = values
                .edited(Affine::rotation(angle, about), parent)
                .unwrap();
            close(&[after.rotation], &[values.rotation + angle], 1e-6);
            close(
                &[after.skew, after.scale[0], after.scale[1]],
                &[values.skew, values.scale[0], values.scale[1]],
                1e-6,
            );
        }
        // Twelve turns of 150 degrees are five full turns.
        let start = cases.values(true, true);
        let mut turned = start;
        for _ in 0..12 {
            turned = turned
                .edited(Affine::rotation(150., [480., 270.]), Affine::IDENTITY)
                .unwrap();
        }
        close(&[turned.rotation], &[start.rotation + 1800.], 1e-6);
    }

    #[test]
    fn a_handle_along_the_layers_own_axes_changes_scale_and_position_only() {
        let mut cases = Cases(5);
        for _ in 0..5_000 {
            let values = cases.values(true, false);
            let factors = [cases.within(0.2, 3.), cases.within(0.2, 3.)];
            let about = [cases.within(-200., 200.), cases.within(-200., 200.)];
            let matrix = values.matrix();
            let edit = matrix
                .after(Affine::scale(factors, about))
                .after(matrix.inverse().unwrap());
            let after = values.edited(edit, Affine::IDENTITY).unwrap();
            close(
                &[after.rotation, after.skew],
                &[values.rotation, values.skew],
                1e-6,
            );
            close(
                &after.scale,
                &[values.scale[0] * factors[0], values.scale[1] * factors[1]],
                1e-6,
            );
        }
        // Pulled through its opposite side, a handle flips its axis and keeps the rotation.
        let values = Values {
            rotation: 30.,
            scale: [2., 3.],
            ..Values::default()
        };
        let matrix = values.matrix();
        let edit = matrix
            .after(Affine::scale([-0.5, 1.], [0.; 2]))
            .after(matrix.inverse().unwrap());
        let flipped = values.edited(edit, Affine::IDENTITY).unwrap();
        close(
            &[flipped.rotation, flipped.scale[0], flipped.scale[1]],
            &[30., -1., 3.],
            1e-9,
        );
    }

    #[test]
    fn an_edit_in_the_picture_and_a_new_parent_are_exact_and_can_need_skew() {
        let mut cases = Cases(9);
        let mut skewed = 0_f64;
        for _ in 0..5_000 {
            let values = cases.values(true, true);
            let parent = cases.values(true, true).matrix();
            let other = cases.values(true, true).matrix();
            let turned = Values {
                pivot: [480., 270.],
                rotation: cases.within(0., 360.),
                scale: [cases.within(0.3, 3.), cases.within(0.3, 3.)],
                ..Values::default()
            }
            .matrix();
            let after = values.edited(turned, parent).unwrap();
            let wanted = turned.after(parent).after(values.matrix());
            close(&rows(parent.after(after.matrix())), &rows(wanted), 1e-5);
            skewed = skewed.max((after.skew - values.skew).abs());
            // Under another parent the picture stays.
            let world = parent.after(values.matrix());
            let moved = values.read(other.inverse().unwrap().after(world));
            close(&rows(other.after(moved.matrix())), &rows(world), 1e-5);
        }
        assert!(skewed > 10., "an edit under a turned parent needs skew");
    }

    #[test]
    fn a_pivot_alone_does_not_move_a_plain_layer_and_its_correction_keeps_a_turned_one() {
        let mut cases = Cases(21);
        for _ in 0..2_000 {
            let values = cases.values(true, true);
            let pivot = [cases.within(-500., 500.), cases.within(-500., 500.)];
            let plain = Values {
                rotation: 0.,
                skew: 0.,
                scale: [1.; 2],
                ..values
            };
            close(
                &rows(Values { pivot, ..plain }.matrix()),
                &rows(plain.matrix()),
                1e-9,
            );
            let after = Values { pivot, ..values }.read(values.matrix());
            close(&rows(after.matrix()), &rows(values.matrix()), 1e-5);
            close(
                &[after.rotation, after.skew, after.scale[0], after.scale[1]],
                &[
                    values.rotation,
                    values.skew,
                    values.scale[0],
                    values.scale[1],
                ],
                1e-6,
            );
        }
    }

    #[test]
    fn a_flat_parent_takes_no_edit() {
        let flat = Values {
            scale: [0., 1.],
            ..Values::default()
        }
        .matrix();
        assert!(Values::default().edited(Affine::IDENTITY, flat).is_none());
    }
}
