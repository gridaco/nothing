//! A bounded graph on a sampled picture's pixel grid. Each step reads
//! earlier images, makes one image and describes exactly where it is
//! defined. Outside those half-open regions every channel is zero.
//!
//! Each operation sees premultiplied RGBA. The source and the last result
//! use stored colors. Changes of space and alpha extraction are ordinary
//! steps, so a branch can keep the original alongside a converted copy.
//! Results are normalized bytes, except for the intermediate sums of a
//! separable resampling. Rounding those too soon loses faint shadows.
mod noise;
pub use noise::{Lattice, Noise};

use crate::{Artwork, Blend, ColorSpace, Shared};

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Region {
    pub min: [i32; 2],
    pub max: [i32; 2],
}

impl Region {
    pub fn grid(size: [u32; 2]) -> Self {
        Self {
            min: [0; 2],
            max: size.map(|v| i32::try_from(v).unwrap_or(i32::MAX)),
        }
    }

    pub fn size(self) -> [u32; 2] {
        [0, 1].map(|i| self.max[i].saturating_sub(self.min[i]).max(0) as u32)
    }

    pub fn contains(self, at: [i32; 2]) -> bool {
        (0..2).all(|i| (self.min[i]..self.max[i]).contains(&at[i]))
    }

    pub fn intersect(self, other: Self) -> Self {
        Self {
            min: [0, 1].map(|i| self.min[i].max(other.min[i])),
            max: [0, 1].map(|i| self.max[i].min(other.max[i])),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Input(usize);

impl Input {
    /// The unfiltered picture.
    pub const SOURCE: Self = Self(0);

    pub fn index(self) -> usize {
        self.0
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Graph {
    steps: Vec<Step>,
    work: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub region: Region,
    pub operation: Operation,
}

impl Graph {
    pub fn steps(&self) -> &[Step] {
        &self.steps
    }

    pub fn output(&self) -> Input {
        Input(self.steps.len())
    }

    pub fn step(&self, input: Input) -> Option<&Step> {
        input.0.checked_sub(1).and_then(|i| self.steps.get(i))
    }

    pub fn region(&self, input: Input, size: [u32; 2]) -> Region {
        self.step(input).map_or(Region::grid(size), |s| s.region)
    }

    /// Check references, the size of each neighborhood and the aggregate
    /// number of taps, before allocating any images or running any shaders.
    pub fn push(&mut self, region: Region, operation: Operation) -> Option<Input> {
        if self.steps.len() >= 4096 || operation.inputs().any(|v| v.0 > self.steps.len()) {
            return None;
        }
        let [w, h] = region.size();
        let taps = operation.taps(region)?;
        // Leave room for doubling and convolution in signed grid arithmetic.
        if w.max(h) > 16384
            || region
                .min
                .into_iter()
                .chain(region.max)
                .any(|v| v.unsigned_abs() > 1 << 24)
        {
            return None;
        }
        let work = self.work.checked_add(u64::from(w) * u64::from(h) * taps)?;
        if work > 1 << 32 {
            return None;
        }
        self.work = work;
        self.steps.push(Step { region, operation });
        Some(self.output())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Operation {
    Flood([f32; 4]),
    /// Place the other picture's top left at this step's origin.
    Image(Shared<Artwork>),
    Alpha(Input),
    Convert(Input, ColorSpace),
    /// Four rows acting on straight RGBA and a constant one.
    Matrix(Input, [f32; 20]),
    /// Piecewise linear maps on straight channels. Each pair gives the
    /// values at the ends of one interval, so jumps are possible.
    Transfer(Input, Shared<[Vec<[f32; 2]>; 4]>),
    Blend {
        source: Input,
        backdrop: Input,
        mode: Blend,
        composite: bool,
    },
    Composite {
        source: Input,
        backdrop: Input,
        operator: Composite,
    },
    Offset(Input, [i32; 2]),
    /// Repeat the whole cell, including any transparent margins.
    Tile(Input, Region),
    Displace {
        source: Input,
        map: Input,
        scale: [f32; 2],
        channels: [usize; 2],
    },
    Convolve(Input, Kernel),
    /// One axis of a separable weighted sum.
    Resample {
        source: Input,
        axis: usize,
        weights: Weights,
        /// Retain fractions of a byte between the two axes of one sum.
        keep_fraction: bool,
    },
    /// Channelwise maximum or minimum at the center and the given
    /// distances on either side. Successive steps grow a box.
    Extrema {
        source: Input,
        axis: usize,
        distance: i32,
        maximum: bool,
    },
    Lighting(Input, Lighting),
    Noise(Noise),
}

impl Operation {
    pub fn keeps_fraction(&self) -> bool {
        matches!(
            self,
            Self::Resample {
                keep_fraction: true,
                ..
            }
        )
    }

    pub fn inputs(&self) -> impl Iterator<Item = Input> {
        use Operation::*;
        let pair = match *self {
            Flood(_) | Image(_) | Noise(_) => [None, None],
            Blend {
                source, backdrop, ..
            }
            | Composite {
                source, backdrop, ..
            } => [Some(source), Some(backdrop)],
            Displace { source, map, .. } => [Some(source), Some(map)],
            Alpha(src)
            | Convert(src, _)
            | Matrix(src, _)
            | Transfer(src, _)
            | Offset(src, _)
            | Tile(src, _)
            | Convolve(src, _)
            | Lighting(src, _)
            | Resample { source: src, .. }
            | Extrema { source: src, .. } => [Some(src), None],
        };
        pair.into_iter().flatten()
    }

    fn taps(&self, region: Region) -> Option<u64> {
        use Operation::*;
        Some(match self {
            Image(art) if art.picture.size != region.size() => return None,
            Transfer(_, f) if f.iter().any(|v| v.is_empty() || v.len() > 65536) => return None,
            Tile(_, cell)
                if cell
                    .min
                    .into_iter()
                    .chain(cell.max)
                    .any(|v| v.unsigned_abs() > 1 << 24) =>
            {
                return None;
            }
            Offset(_, delta) if delta.iter().any(|v| v.unsigned_abs() > 1 << 24) => return None,
            Blend { .. } | Composite { .. } => 2,
            Displace { channels, .. } if channels.iter().all(|&c| c < 4) => 2,
            Displace { .. } => return None,
            Convolve(_, kernel) => {
                let count = kernel.weights.len();
                if count > 4096
                    || kernel.size.contains(&0)
                    || kernel.size.map(u64::from).into_iter().product::<u64>() != count as u64
                    || (0..2).any(|i| kernel.target[i] >= kernel.size[i])
                {
                    return None;
                }
                count as u64 + 1
            }
            Resample {
                axis: 0..=1,
                weights,
                ..
            } => match weights {
                Weights::Halve => 4,
                Weights::Double => 2,
                Weights::Symmetric(v) if (1..=64).contains(&v.len()) => 2 * v.len() as u64 - 1,
                _ => return None,
            },
            Extrema {
                axis: 0..=1,
                distance: 1..=16384,
                ..
            } => 3,
            Resample { .. } | Extrema { .. } => return None,
            Lighting(..) => 9,
            Noise(n) => 4 * u64::from(n.octaves()),
            _ => 1,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Composite {
    Over,
    In,
    Out,
    Atop,
    Xor,
    Lighter,
    /// Coefficients of source × backdrop, source, backdrop and one.
    Arithmetic([f32; 4]),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Weights {
    /// 1, 3, 3, 1 over 8, centered halfway between the two pixels.
    Halve,
    /// Linear interpolation a quarter pixel to either side of the center.
    Double,
    /// From the center outwards, with the center counted once.
    Symmetric(Vec<f32>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Kernel {
    pub size: [u32; 2],
    pub target: [u32; 2],
    /// Row major, in sampling order, already divided by the divisor.
    pub weights: Vec<f32>,
    pub bias: f32,
    pub edge: Boundary,
    pub preserve_alpha: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Boundary {
    Transparent,
    Clamp,
    Repeat,
    Mirror,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lighting {
    pub light: Light,
    pub reflection: Reflection,
    pub color: [f32; 3],
    /// Height above the surface at full opacity, in surface units.
    pub height: f32,
    /// Surface units to grid pixels.
    pub scale: [f32; 2],
    pub origin: [f32; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Light {
    Distant {
        direction: [f32; 3],
    },
    Point {
        position: [f32; 3],
    },
    Spot {
        position: [f32; 3],
        direction: [f32; 3],
        exponent: f32,
        cone_cosine: Option<f32>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reflection {
    Diffuse { constant: f32 },
    Specular { constant: f32, exponent: f32 },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_graph_cannot_read_its_own_result_or_an_unbounded_neighborhood() {
        let mut graph = Graph::default();
        let cell = Region::grid([10, 12]);
        let later = graph.push(cell, Operation::Alpha(Input::SOURCE)).unwrap();
        let mut empty = Graph::default();
        assert_eq!(empty.push(cell, Operation::Alpha(later)), None);
        assert_eq!(
            graph.push(
                cell,
                Operation::Displace {
                    source: later,
                    map: later,
                    channels: [4, 1],
                    scale: [2.; 2],
                }
            ),
            None
        );
        assert_eq!(
            graph.push(
                cell,
                Operation::Resample {
                    source: later,
                    axis: 0,
                    keep_fraction: false,
                    weights: Weights::Symmetric(vec![1.; 65]),
                }
            ),
            None
        );
        let kernel = Kernel {
            size: [8, 8],
            target: [4, 4],
            weights: vec![1.; 64],
            bias: 0.,
            edge: Boundary::Clamp,
            preserve_alpha: true,
        };
        assert_eq!(
            graph.push(Region::grid([16384; 2]), Operation::Convolve(later, kernel)),
            None
        );
        assert_eq!(graph.output(), later);
        assert_eq!(graph.steps().len(), 1);
    }

    #[test]
    fn edges_and_empty_intersections_stay_half_open() {
        let r = Region {
            min: [-10, 3],
            max: [5, 9],
        };
        assert_eq!(r.size(), [15, 6]);
        assert!(r.contains([-10, 3]));
        assert!(!r.contains([-1, 9]));
        assert_eq!(r.intersect(Region::grid([2, 2])).size(), [2, 0]);
    }
}
