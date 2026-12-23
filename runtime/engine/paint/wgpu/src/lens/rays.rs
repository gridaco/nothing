//! Which rays a pixel follows.
use super::part::SHARE;
use crate::average::Quality;
use nothing_picture::Lens;
use std::f64::consts::{FRAC_PI_2, GOLDEN_RATIO, PI};

/// For each ray where it crosses the pixel, and where it passes the opening of
/// the lens, from its middle.
pub(super) fn rays(lens: &Lens, quality: Quality) -> Vec<[f32; 4]> {
    let count = count(lens, quality);
    // Each reads an area. They pass that much nearer to the middle, so that a
    // blur doesn't become wider than the opening makes it.
    let radius = lens.radius * (1. - PI * SHARE / f64::from(count)).sqrt();
    let ray = |number| {
        let [x, y] = even(number).map(|n| n + 0.5 / f64::from(count));
        let [right, down] = seed(number / 4, count / 4, number % 4).map(|n| n * radius);
        [x, y, right, down].map(|n| n as f32)
    };
    (0..count).map(ray).collect()
}

/// How many rays a pixel follows.
pub(super) fn count(lens: &Lens, quality: Quality) -> u32 {
    quality.rays() * if lens.radius > 0. { 4 } else { 1 }
}

/// Points of a square, one after another. The first ones are spread as evenly
/// as can be if a power of four of them is taken: cut the square into so many
/// boxes of one shape, and each has one.
fn even(number: u32) -> [f64; 2] {
    let (mut second, mut step, mut left) = (0_u32, 1_u32 << 31, number);
    while left != 0 {
        if left & 1 == 1 {
            second ^= step;
        }
        left >>= 1;
        step ^= step >> 1;
    }
    [number.reverse_bits(), second].map(|bits| f64::from(bits) / 2_f64.powi(32))
}

/// Points of a disk with a radius of one, like the seeds of a sunflower: each
/// has as much room as any other. A quarter turn makes another set of them, and
/// four sets fill the gaps of each other.
fn seed(number: u32, count: u32, turns: u32) -> [f64; 2] {
    let away = ((f64::from(number) + 0.5) / f64::from(count)).sqrt();
    let angle = (f64::from(turns) + f64::from(number) * GOLDEN_RATIO) * FRAC_PI_2;
    [away * angle.cos(), away * angle.sin()]
}

#[cfg(test)]
mod tests {
    use super::*;
    use nothing_picture::Pose;

    fn lens(radius: f64) -> Lens {
        Lens {
            pose: Pose::at([0.; 3]),
            projection: 1.,
            radius,
            focus: 1.,
            near: 1.,
            far: 2.,
        }
    }

    #[test]
    fn rays_are_spread_evenly() {
        for quality in [Quality::Draft, Quality::Finished, Quality::Exact] {
            for radius in [0., 3.] {
                let rays = rays(&lens(radius), quality);
                // Each stands in a column and in a row of its own.
                for axis in 0..2 {
                    let mut places: Vec<_> = rays.iter().map(|ray| ray[axis]).collect();
                    places.sort_by(f32::total_cmp);
                    for (number, place) in places.iter().enumerate() {
                        let middle = (number as f32 + 0.5) / rays.len() as f32;
                        assert!((place - middle).abs() < 1e-5);
                    }
                }

                // They see the opening from its middle. With what each reads
                // around it, they are spread as widely as its points.
                let count = rays.len() as f64;
                let through = || rays.iter().map(|ray| [ray[2], ray[3]].map(f64::from));
                let middle = through().fold([0.; 2], |sum, [x, y]| [sum[0] + x, sum[1] + y]);
                assert!(middle.iter().all(|sum| sum.abs() < 1e-3), "{middle:?}");
                let square = |[x, y]: [f64; 2]| x * x + y * y;
                let spread = through().map(square).sum::<f64>() / count;
                // Half of the square of its side for both ways together: a
                // sixth of it because pixels are averages of their area, and
                // the rest from reading between them.
                let read = PI * SHARE * radius * radius / count / 2.;
                assert!((spread + read - radius * radius / 2.).abs() < 1e-3);
            }
        }
    }
}
