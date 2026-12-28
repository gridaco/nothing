//! The passes: where their samples lie, and their average.
//!
//! The device tells for four points of a pixel whether a triangle covers them.
//! Each pass moves everything by a part of a pixel first, so together the
//! passes look at many more points. A sample counts for the pixel that it
//! really lies in. So a shape whose edge stands between two pixels fills the
//! one completely and leaves the other alone.
//!
//! The samples of a pixel only differ where a [line](crate::split) splits it.
//! Everywhere else one sample stands for all of them.
use crate::{
    bindings::Bindings, pixels::Block, pool, recorder::Recorder, shader::own_shader, sheet::Tiles,
};
use std::ops::Range;

/// The format of a painted picture.
pub(crate) const PICTURE: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// The most passes that a turn has room for.
const MOST: usize = 64;

/// How far the passes of a draft move everything, in 64ths of a pixel. No two
/// of all samples share a column or a row. Of all such sets that were tried
/// this one measures edges best, whatever their angle and wherever they
/// stand.
const DRAFT: [[u8; 2]; 8] = [
    [21, 29],
    [19, 43],
    [11, 33],
    [41, 25],
    [13, 55],
    [17, 15],
    [15, 3],
    [7, 21],
];

/// The same for finished pictures, in 128ths of a pixel.
const FINISHED: [[u8; 2]; 16] = [
    [33, 31],
    [25, 93],
    [75, 119],
    [41, 101],
    [35, 47],
    [101, 41],
    [103, 113],
    [31, 123],
    [15, 115],
    [91, 107],
    [77, 97],
    [81, 35],
    [83, 53],
    [29, 109],
    [23, 57],
    [21, 39],
];

/// The same for rough images. In 16ths of a pixel for drafts, and in 32nds for
/// finished pictures.
const ROUGH_DRAFT: [[u8; 2]; 2] = [[9, 7], [7, 13]];
const ROUGH_FINISHED: [[u8; 2]; 4] = [[21, 27], [9, 25], [23, 7], [11, 5]];

/// How closely a picture is painted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quality {
    /// 32 samples in each pixel. For pictures that the next one replaces at
    /// once.
    Draft,
    /// 64 samples in each pixel.
    Finished,
    /// 256 samples in each pixel, to check the others against.
    #[cfg(test)]
    Exact,
}

impl Quality {
    /// How often a picture is painted.
    pub(crate) fn passes(self) -> usize {
        match self {
            Self::Draft => 8,
            Self::Finished => 16,
            #[cfg(test)]
            Self::Exact => 64,
        }
    }

    /// How often images are painted whose pixels nobody can tell apart.
    pub(crate) fn rough_passes(self) -> usize {
        self.passes() / 4
    }

    /// How many rays each pixel follows through a lens that isn't open.
    pub(crate) fn rays(self) -> u32 {
        match self {
            Self::Draft => 4,
            Self::Finished => 16,
            #[cfg(test)]
            Self::Exact => 64,
        }
    }
}

/// How far each of so many passes moves everything, in pixels.
pub(crate) fn shifts(passes: usize) -> Vec<[f32; 2]> {
    let parts = |shifts: &[[u8; 2]], of: f32| -> Vec<_> {
        let part = |&number: &u8| f32::from(number) / of;
        shifts.iter().map(|[x, y]| [part(x), part(y)]).collect()
    };
    match passes {
        // Enough where all samples of a pixel are the same.
        1 => vec![[0.; 2]],
        2 => parts(&ROUGH_DRAFT, 16.),
        4 => parts(&ROUGH_FINISHED, 32.),
        8 => parts(&DRAFT, 64.),
        16 => parts(&FINISHED, 128.),
        64 => {
            // Points of a slanted grid, so that none stand in rows.
            let part = |number: u16, off: f32| (f32::from(number % 64) * 4. + off) / 256.;
            (0..64)
                .map(|number| [part(number, 1.5), part(number * 53, 2.5)])
                .collect()
        }
        _ => unreachable!("no picture takes {passes} passes"),
    }
}

/// The same as `Tiles` in `passes.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
struct TilesData {
    size: [u32; 2],
    columns: u32,
    count: u32,
}

impl From<Tiles> for TilesData {
    fn from(tiles: Tiles) -> Self {
        Self {
            size: tiles.size,
            columns: tiles.columns,
            count: tiles.count,
        }
    }
}

/// The same as `Turn` in `passes.wgsl`: what all draws on a sheet share, while
/// some passes are painted.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct TurnData {
    here: TilesData,
    shown: TilesData,
    below: TilesData,
    share: f32,
    through: f32,
    first: u32,
    unused: u32,
    shifts: [[f32; 4]; MOST],
}

impl TurnData {
    /// `sheets` has the tiles of all sheets, and `here` says which one is
    /// painted. The turn takes these of all passes, which move everything by
    /// `shifts`.
    pub(crate) fn new(
        sheets: &[Tiles],
        here: usize,
        shifts: &[[f32; 2]],
        these: Range<usize>,
    ) -> Self {
        let passes = shifts.len();
        let through = (these.start + these.end) as f32 / (2 * passes) as f32;
        let first = u32::from(these.start == 0);
        let shifts = &shifts[these];
        let tiles = |number: usize| {
            let tiles = sheets.get(number).copied().unwrap_or_default();
            TilesData {
                count: shifts.len() as u32,
                ..tiles.into()
            }
        };
        let mut all = [[0.; 4]; MOST];
        for (all, [x, y]) in all.iter_mut().zip(shifts) {
            *all = [*x, *y, 0., 0.];
        }
        Self {
            here: tiles(here),
            shown: tiles(here + 1),
            below: tiles(here.wrapping_sub(1)),
            share: 1. / (passes * 4) as f32,
            through,
            first,
            unused: 0,
            shifts: all,
        }
    }
}

/// How the device averages the samples of a sheet, and puts finished windows
/// together.
pub(crate) struct Averager {
    average: wgpu::RenderPipeline,
    single: wgpu::RenderPipeline,
    /// For the bytes of a picture.
    settle: wgpu::RenderPipeline,
    /// For a study.
    keep: wgpu::RenderPipeline,
}

impl Averager {
    pub(crate) fn new(device: &wgpu::Device, bindings: &Bindings) -> Self {
        let make = |label,
                    shaders: &wgpu::ShaderModule,
                    groups: &[&wgpu::BindGroupLayout],
                    format,
                    adds: bool| {
            let groups: Vec<_> = groups.iter().copied().map(Some).collect();
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &groups,
                ..Default::default()
            });
            let sum = wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            };
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: shaders,
                    entry_point: Some("everywhere"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: shaders,
                    entry_point: Some(label),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: adds.then_some(wgpu::BlendState {
                            color: sum,
                            alpha: sum,
                        }),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let passes = include_str!("shaders/passes.wgsl");
        let average = [passes, include_str!("shaders/average.wgsl")].concat();
        let average = own_shader(device, "average", &average);
        let settle = own_shader(device, "settle", include_str!("shaders/settle.wgsl"));
        let settle = |format| make("settle", &settle, &[&bindings.tone], format, false);
        Self {
            average: make(
                "average",
                &average,
                &[&bindings.turn, &bindings.sheet, &bindings.tone],
                pool::STILL,
                true,
            ),
            single: make(
                "average",
                &average,
                &[&bindings.turn, &bindings.sheet, &bindings.tone],
                PICTURE,
                false,
            ),
            settle: settle(PICTURE),
            keep: settle(pool::STILL),
        }
    }

    /// Add up what the passes of one turn left. The first turn starts anew.
    /// `split` says which pixels need more than that one.
    pub(crate) fn average<'r>(
        &self,
        recorder: &'r mut Recorder<'_>,
        (sheet, split): (&pool::Sheet, &pool::Finished),
        to: &wgpu::TextureView,
        first: bool,
    ) -> wgpu::RenderPass<'r> {
        // All multiples of 1/2048 from average.wgsl fit exactly in
        // float16. A single turn needs no intermediate sum.
        let (name, pipeline) = if to.texture().format() == PICTURE {
            ("settle", &self.single)
        } else {
            ("average", &self.average)
        };
        let mut pass = recorder.pass(name, to, first, None);
        pass.set_pipeline(pipeline);
        pass.set_bind_group(1, &sheet.samples, &[]);
        pass.set_bind_group(2, &split.tone, &[]);
        pass
    }

    /// Put a finished window where it belongs on the texture of a picture or of a
    /// study. The first window starts it anew.
    pub(crate) fn settle(
        &self,
        recorder: &mut Recorder<'_>,
        still: &pool::Finished,
        onto: &wgpu::TextureView,
        window: &Block,
        first: bool,
    ) {
        let [x, y] = window.min.map(|at| at as u32);
        let [width, height] = window.size.map(|side| side as f32);
        let mut pass = recorder.pass("settle", onto, first, None);
        let is_picture = onto.texture().format() == PICTURE;
        pass.set_pipeline(if is_picture { &self.settle } else { &self.keep });
        pass.set_bind_group(0, &still.tone, &[]);
        pass.set_viewport(x as f32, y as f32, width, height, 0., 1.);
        // The shader takes the corner out of this number.
        let corner = y << 16 | x;
        pass.draw(0..3, corner..corner + 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::split;

    /// Where the four samples of a pixel lie, see `SAMPLES` in `passes.wgsl`.
    const SAMPLES: [[f32; 2]; 4] = [
        [0.375, 0.125],
        [0.875, 0.375],
        [0.125, 0.625],
        [0.625, 0.875],
    ];

    /// All points of a pixel that a picture looks at.
    fn points(quality: Quality) -> Vec<[f64; 2]> {
        let shifts = shifts(quality.passes()).into_iter();
        let points = shifts.flat_map(|shift| {
            SAMPLES.map(|sample| {
                [0, 1].map(|axis| f64::from(sample[axis] - shift[axis]).rem_euclid(1.))
            })
        });
        points.collect()
    }

    #[test]
    fn no_sample_lies_close_to_the_edge_of_its_pixel() {
        // A corner is rounded as well when it goes to the device.
        let least = 1.5 * split::CLOSE;
        for passes in [1, 2, 4, 8, 16, 64] {
            for (shift, sample) in shifts(passes)
                .iter()
                .flat_map(|shift| SAMPLES.map(|at| (shift, at)))
            {
                for axis in 0..2 {
                    let at = f64::from(sample[axis] - shift[axis]);
                    assert!((at - at.round()).abs() > least, "{passes} passes: {at}");
                }
            }
        }
    }

    #[test]
    fn upright_and_level_edges_move_in_even_steps() {
        for (quality, steps) in [(Quality::Draft, 32), (Quality::Finished, 64)] {
            let points = points(quality);
            assert_eq!(points.len(), steps as usize);
            for axis in 0..2 {
                let mut along: Vec<_> = points.iter().map(|point| point[axis]).collect();
                along.sort_by(f64::total_cmp);
                along.dedup();
                let even = (0..steps).map(|step| (f64::from(step) + 0.5) / f64::from(steps));
                assert!(along.into_iter().eq(even), "{quality:?}");
            }
        }
    }

    /// How far off the measured size of a half plane is, for edges at every
    /// angle and in every place.
    fn error(points: &[[f64; 2]]) -> (f64, f64) {
        let (mut most, mut squares, mut count) = (0_f64, 0., 0.);
        for angle in 0..90 {
            let (sine, cosine) = (f64::from(angle) * 4. + 1.3).to_radians().sin_cos();
            for place in -35..=35 {
                let away = f64::from(place) / 50.;
                let inside = |[x, y]: [f64; 2]| (x - 0.5) * cosine + (y - 0.5) * sine <= away;
                let share = |points: &mut dyn Iterator<Item = [f64; 2]>| {
                    let (mut all, mut covered) = (0., 0.);
                    for point in points {
                        all += 1.;
                        covered += f64::from(u8::from(inside(point)));
                    }
                    covered / all
                };
                let fine = |number: i32| (f64::from(number) + 0.5) / 100.;
                let mut grid = (0..100).flat_map(|x| (0..100).map(move |y| [fine(x), fine(y)]));
                let off = share(&mut points.iter().copied()) - share(&mut grid);
                most = most.max(off.abs());
                squares += off * off;
                count += 1.;
            }
        }
        (most, f64::sqrt(squares / count))
    }

    #[test]
    fn an_edge_covers_its_share_at_every_angle() {
        for (quality, most, usually) in [
            (Quality::Draft, 0.08, 0.02),
            (Quality::Finished, 0.05, 0.0125),
            (Quality::Exact, 0.03, 0.006),
        ] {
            let error = error(&points(quality));
            assert!(error.0 < most && error.1 < usually, "{quality:?} {error:?}");
        }
    }
}
