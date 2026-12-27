//! Which pixels a line splits.
//!
//! Most pixels lie inside of one thing completely, and all of their samples
//! look the same. One pass is enough for them. The others are only needed where
//! something begins or ends within a pixel. So all lines at which that can
//! happen are drawn on a texture first, wide enough to come over the middle of
//! every pixel that they run through.
use crate::{pool, portions::Portions, recorder::Recorder, shader::own_shader, sheet::LONGEST};
use nothing_picture::Bounds;
use std::ops::Range;

/// The format of a texture that says which pixels are split.
pub(crate) const SPLIT: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;

/// How far the edge of a pixel is from its middle, and a little more. A device
/// may move each corner by a 32nd of a pixel, that of a shape as well as that of
/// the box around a line.
const REACH: f64 = 0.5 + 1. / 16.;

/// No sample lies this close to the edge of its pixel. So what begins or ends
/// here, between two pixels, splits neither of them.
pub(crate) const CLOSE: f64 = 1. / 1024.;

/// A line at which something begins or ends, in pixels.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct Line {
    from: [f32; 2],
    to: [f32; 2],
    /// How far left and right of it, and up and down, the middle of a pixel is
    /// that it may split.
    reach: f32,
}

impl Line {
    /// A line, unless it can't split a pixel. The thing that ends there may be so
    /// many pixels away from it.
    pub(crate) fn new([from, to]: [[f64; 2]; 2], astray: f64) -> Option<Self> {
        let is_between = |axis: usize| {
            let edge = from[axis].round();
            let away = [from, to].map(|end| (end[axis] - edge).abs() + astray);
            away.into_iter().all(|away| away < CLOSE)
        };
        let new = || Self {
            from: from.map(|at| at as f32),
            to: to.map(|at| at as f32),
            reach: (REACH + astray) as f32,
        };
        (!is_between(0) && !is_between(1)).then(new)
    }

    /// The part of it that can split pixels of an area.
    pub(crate) fn within(ends: [[f64; 2]; 2], area: &Bounds, astray: f64) -> Option<Self> {
        let line = Self::new(ends, astray)?;
        let [from, to] = ends;
        let (mut first, mut last) = (0_f64, 1_f64);
        for axis in 0..2 {
            let [min, max] = [area.min[axis] - astray, area.max[axis] + astray];
            let way = to[axis] - from[axis];
            if way == 0. {
                if !(min..=max).contains(&from[axis]) {
                    return None;
                }
                continue;
            }
            let [enters, leaves] = [min, max].map(|edge| (edge - from[axis]) / way);
            first = first.max(enters.min(leaves));
            last = last.min(enters.max(leaves));
        }
        let at =
            |along: f64| [0, 1].map(|axis| (from[axis] + (to[axis] - from[axis]) * along) as f32);
        (first <= last).then(|| Self {
            from: at(first),
            to: at(last),
            ..line
        })
    }

    pub(crate) fn moved(self, by: [f32; 2]) -> Self {
        let moved = |at: [f32; 2]| [at[0] + by[0], at[1] + by[1]];
        Self {
            from: moved(self.from),
            to: moved(self.to),
            ..self
        }
    }
}

/// Finds out on the device which pixels lines split.
pub(crate) struct Splitter {
    pipeline: wgpu::RenderPipeline,
}

impl Splitter {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let shaders = own_shader(device, "split", include_str!("shaders/split.wgsl"));
        let line = wgpu::VertexBufferLayout {
            array_stride: size_of::<Line>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32],
        };
        Self {
            pipeline: device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("split"),
                layout: None,
                vertex: wgpu::VertexState {
                    module: &shaders,
                    entry_point: Some("along"),
                    compilation_options: Default::default(),
                    buffers: &[Some(line)],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shaders,
                    entry_point: Some("split"),
                    compilation_options: Default::default(),
                    targets: &[Some(SPLIT.into())],
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleStrip,
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            }),
        }
    }

    /// Note on a texture which pixels some lines split.
    pub(crate) fn split(
        &self,
        recorder: &mut Recorder<'_>,
        lines: &Portions,
        these: &Range<u32>,
        to: &pool::Finished,
    ) {
        let mut pass = recorder.pass("split", &to.view, true, None);
        // See `SIDE` in `split.wgsl`.
        let side = LONGEST as f32;
        pass.set_viewport(0., 0., side, side, 0., 1.);
        pass.set_pipeline(&self.pipeline);
        lines.draw(&mut pass, these, &mut None, |pass, these| {
            pass.draw(0..4, these);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_between_two_pixels_splits_neither() {
        let area = Bounds::of([20., 10.]);
        let splits = |from: [f64; 2], to: [f64; 2], astray: f64| {
            let there = Line::within([from, to], &area, astray).is_some();
            let back = Line::within([to, from], &area, astray).is_some();
            assert_eq!(there, back);
            there
        };
        // Upright and level, also where numbers were rounded.
        assert!(!splits([3., 1.5], [3., 9.], 0.));
        assert!(!splits([2.25, 4.], [9.5, 4.], 0.));
        assert!(!splits([3. + 1e-9, 1.5], [3. - 1e-9, 9.], 1e-6));
        // Within a pixel, slanted, or astray.
        assert!(splits([3.01, 1.5], [3.01, 9.], 0.));
        assert!(splits([3., 1.], [4., 9.], 0.));
        assert!(splits([3., 1.5], [3., 9.], 0.01));
    }
}
