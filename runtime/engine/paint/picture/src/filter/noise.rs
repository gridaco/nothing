//! Four-channel gradient noise. Keep the seeded table and grid coordinates
//! common to the painter and point queries. In particular, rounding a large
//! absolute coordinate to f32 before finding its cell can change the seed
//! seen at a tile seam.
use super::Region;
use crate::Shared;

#[derive(Clone, Debug, PartialEq)]
pub struct Noise {
    pub lattice: Shared<Lattice>,
    pub fractal: bool,
    axes: [Axis; 2],
    octaves: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Axis {
    origin: f64,
    frequency: f64,
    stitch: Option<(i64, i64)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Lattice {
    pub order: [u8; 256],
    /// One x and one y gradient component for each of four channels.
    pub gradients: [[[f32; 4]; 2]; 256],
}

impl Lattice {
    pub fn new(seed: i64) -> Self {
        // Park–Miller minimal standard. Even the order of the four
        // independent streams is part of the definition of the noise.
        const M: i64 = 2_147_483_647;
        let mut state = if seed <= 0 {
            1 - seed % (M - 1)
        } else {
            seed.min(M - 1)
        };
        let mut next = || {
            state = state * 16807 % M;
            state
        };
        let mut gradients = [[[0.; 4]; 2]; 256];
        for channel in 0..4 {
            for vector in &mut gradients {
                let [x, y] = [0, 1].map(|_| (next() % 512 - 256) as f64);
                let length = (x * x + y * y).sqrt().max(1.);
                vector[0][channel] = (x / length) as f32;
                vector[1][channel] = (y / length) as f32;
            }
        }
        let mut order = std::array::from_fn(|i| i as u8);
        for i in (1..256).rev() {
            order.swap(i, (next() % 256) as usize);
        }
        Self { order, gradients }
    }
}

impl Noise {
    pub fn new(
        seed: i64,
        frequency: [f32; 2],
        origin: [f32; 2],
        octaves: u32,
        fractal: bool,
        tile: Option<Region>,
    ) -> Self {
        let axes = [0, 1].map(|i| {
            let mut frequency = f64::from(frequency[i]);
            let origin = f64::from(origin[i]);
            let stitch = tile
                .filter(|t| t.size()[i] != 0 && frequency != 0.)
                .map(|tile| {
                    // Choose an integral number of cycles across a whole tile.
                    let size = f64::from(tile.size()[i]);
                    let cycles = frequency.abs() * size;
                    let nearest = if cycles / cycles.floor() < cycles.ceil() / cycles {
                        cycles.floor()
                    } else {
                        cycles.ceil()
                    };
                    frequency = (nearest / size).copysign(frequency);
                    let start = if frequency < 0. {
                        tile.max[i]
                    } else {
                        tile.min[i]
                    };
                    let end = (f64::from(start) - origin) * frequency + 4096. + nearest;
                    (end as i64, nearest as i64)
                });
            Axis {
                origin: if frequency < 0. { origin - 1. } else { origin },
                frequency,
                stitch,
            }
        });
        Self {
            lattice: Lattice::new(seed).into(),
            axes,
            octaves: octaves.min(24),
            fractal,
        }
    }

    pub fn octaves(&self) -> u32 {
        self.octaves
    }

    /// The two lattice coordinates and the fraction between them. A painter
    /// can compute this once per row and column, even for the finest octave.
    pub fn cell(&self, axis: usize, pixel: i32, octave: u32) -> [f32; 3] {
        let Axis {
            origin,
            frequency,
            stitch,
        } = self.axes[axis];
        let scale = 1i64 << octave;
        let x = (f64::from(pixel) - origin) * frequency * scale as f64 + 4096.;
        let left = x as i64;
        let index = |mut point: i64| {
            if let Some((end, width)) = stitch {
                let boundary = (end.wrapping_sub(4096))
                    .wrapping_mul(scale)
                    .wrapping_add(4096);
                if point >= boundary {
                    point = point.wrapping_sub(width.wrapping_mul(scale));
                }
            }
            f32::from(point as u8)
        };
        [
            index(left),
            index(left.wrapping_add(1)),
            if x.is_finite() { x.fract() as f32 } else { 0. },
        ]
    }
}
