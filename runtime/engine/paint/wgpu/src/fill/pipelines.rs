//! How the device draws triangles, for each way to color them and to mix them
//! with what is there.
use super::Corner;
use crate::{
    bindings::Bindings,
    shader::own_shader,
    sheet::{COUNTED, DEPTH, SAMPLES, SHEET, SPARED},
};
use std::collections::HashMap;

/// One way to draw. Nothing paints a sample twice where its triangles lie on
/// each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Pipeline {
    Paint {
        colored: Colored,
        /// Whether a tone or a weight says how much of it shows.
        weighed: bool,
        mix: Mix,
    },
    /// Count one mask more.
    Mask,
    /// Forget the masks above a number.
    Unmask,
    /// Paint nothing more on pixels that no line splits.
    Spare,
}

/// Where the color comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Colored {
    Plain,
    Gradient,
    Pixels,
    Still,
    Image,
    Mixed,
    Weight,
    Below,
    /// The same, laid with [`Mix::Rest`].
    Rest,
}

/// How a color changes what is there, both multiplied by their alpha.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Mix {
    Over,
    Screen,
    /// The first step to multiply. It darkens what is there and leaves its
    /// alpha.
    Darken,
    /// The second step: the color shows as far as nothing was there.
    Under,
    Replace,
    Keep,
    /// The first step to leave only a part of what is there. The color takes
    /// the rest of it, as if it were opaque.
    Rest,
    /// The second step: take away the alpha that is too much then.
    RestAlpha,
}

impl Pipeline {
    fn entry(&self) -> &'static str {
        let (colored, weighed) = match self {
            Self::Paint {
                colored, weighed, ..
            } => (colored, weighed),
            Self::Mask | Self::Unmask => return "nothing",
            Self::Spare => return "spare",
        };
        match (colored, weighed) {
            (Colored::Plain, false) => "plain",
            (Colored::Plain, true) => "plain_toned",
            (Colored::Gradient, false) => "with_gradient",
            (Colored::Gradient, true) => "with_gradient_toned",
            (Colored::Pixels, false) => "with_pixels",
            (Colored::Pixels, true) => "with_pixels_toned",
            (Colored::Still, false) => "with_still",
            (Colored::Still, true) => "with_still_toned",
            (Colored::Image, _) => "with_image",
            (Colored::Mixed, _) => "with_blend",
            (Colored::Weight, _) => "with_weight",
            (Colored::Below, _) => "with_below",
            (Colored::Rest, false) => "with_rest",
            (Colored::Rest, true) => "with_rest_weighed",
        }
    }
}

impl Mix {
    /// Which of two steps it is, or none.
    fn step(self) -> u32 {
        match self {
            Self::Darken | Self::Rest => 1,
            Self::Under | Self::RestAlpha => 2,
            _ => 0,
        }
    }

    fn blend(self) -> wgpu::BlendState {
        use wgpu::BlendFactor::*;
        let add = |src_factor, dst_factor| wgpu::BlendComponent {
            src_factor,
            dst_factor,
            operation: wgpu::BlendOperation::Add,
        };
        let over = add(One, OneMinusSrcAlpha);
        let (color, alpha) = match self {
            Self::Over => (over, over),
            Self::Screen => (add(One, OneMinusSrc), over),
            Self::Darken => (add(Zero, Src), add(Zero, One)),
            Self::Under => (add(OneMinusDstAlpha, One), over),
            Self::Replace => (add(One, Zero), add(One, Zero)),
            Self::Keep => (add(Zero, SrcAlpha), add(Zero, SrcAlpha)),
            Self::Rest => (over, over),
            Self::RestAlpha => {
                let take = wgpu::BlendComponent {
                    operation: wgpu::BlendOperation::ReverseSubtract,
                    ..add(One, One)
                };
                (add(Zero, One), take)
            }
        };
        wgpu::BlendState { color, alpha }
    }
}

/// How the device draws in each of these ways. A pipeline is made when it is
/// used for the first time.
pub(crate) struct Pipelines {
    device: wgpu::Device,
    bindings: Bindings,
    shaders: wgpu::ShaderModule,
    made: HashMap<(Pipeline, bool), wgpu::RenderPipeline>,
}

impl Pipelines {
    pub(crate) fn new(device: &wgpu::Device, bindings: &Bindings) -> Self {
        let source = concat!(
            include_str!("../shaders/passes.wgsl"),
            include_str!("../shaders/light.wgsl"),
            include_str!("../shaders/blend.wgsl"),
            include_str!("../shaders/fill.wgsl"),
        );
        Self {
            bindings: bindings.clone(),
            shaders: own_shader(device, "fill", source),
            made: HashMap::new(),
            device: device.clone(),
        }
    }

    /// Make the first draws of a window ready together.
    pub(crate) fn want(&mut self, draws: impl Iterator<Item = Pipeline>, single: bool) {
        let mut missing = Vec::new();
        for key in draws {
            if single && key == Pipeline::Spare {
                continue;
            }
            let key = (key, single);
            if !self.made.contains_key(&key) && !missing.contains(&key) {
                missing.push(key);
            }
        }
        if !missing.is_empty() {
            #[cfg(test)]
            let _pipeline = crate::testing::cost::Part::Pipeline.start();
            let made = crate::shader::compile(&missing, |(key, single)| self.make(key, single));
            self.made.extend(missing.into_iter().zip(made));
        }
    }

    pub(crate) fn get(&self, which: Pipeline, single: bool) -> &wgpu::RenderPipeline {
        &self.made[&(which, single)]
    }

    fn make(&self, which: Pipeline, single: bool) -> wgpu::RenderPipeline {
        let bindings = &self.bindings;
        let (source, share) = match which {
            Pipeline::Paint {
                colored, weighed, ..
            } => {
                let source = match colored {
                    Colored::Plain | Colored::Gradient | Colored::Weight => None,
                    Colored::Pixels | Colored::Still => Some(&bindings.pixels),
                    Colored::Image | Colored::Mixed | Colored::Below | Colored::Rest => {
                        Some(&bindings.sheet)
                    }
                };
                let share = match colored {
                    Colored::Mixed | Colored::Weight | Colored::Rest => &bindings.sheet,
                    _ => &bindings.tone,
                };
                (source, weighed.then_some(share))
            }
            Pipeline::Mask | Pipeline::Unmask => (None, None),
            Pipeline::Spare => (Some(&bindings.pixels), None),
        };
        let layout = (self.device).create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("fill"),
            bind_group_layouts: &[Some(&bindings.turn), source, share],
            ..Default::default()
        });
        let (blend, step) = match which {
            Pipeline::Paint { mix, .. } => (Some(mix.blend()), mix.step()),
            Pipeline::Mask | Pipeline::Unmask | Pipeline::Spare => (None, 0),
        };
        let stencil = |compare, pass_op| wgpu::StencilFaceState {
            compare,
            fail_op: wgpu::StencilOperation::Keep,
            depth_fail_op: wgpu::StencilOperation::Keep,
            pass_op,
        };
        let stencil = match which {
            Pipeline::Paint { .. } => {
                stencil(wgpu::CompareFunction::Equal, wgpu::StencilOperation::Keep)
            }
            // Where triangles lie on each other, only the first one counts.
            Pipeline::Mask => stencil(
                wgpu::CompareFunction::Equal,
                wgpu::StencilOperation::IncrementClamp,
            ),
            Pipeline::Unmask => {
                stencil(wgpu::CompareFunction::Less, wgpu::StencilOperation::Replace)
            }
            Pipeline::Spare => stencil(
                wgpu::CompareFunction::Always,
                wgpu::StencilOperation::Replace,
            ),
        };
        // What is spared stays so. No count is the same there.
        let (read, write) = match which {
            Pipeline::Paint { .. } | Pipeline::Mask => (COUNTED | SPARED, COUNTED),
            Pipeline::Unmask => (COUNTED, COUNTED),
            Pipeline::Spare => (SPARED, SPARED),
        };
        let constants = [("step", f64::from(step))];
        let options = || wgpu::PipelineCompilationOptions {
            constants: &constants,
            ..Default::default()
        };
        self.device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(which.entry()),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &self.shaders,
                    entry_point: Some("cover"),
                    compilation_options: options(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: size_of::<Corner>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &wgpu::vertex_attr_array![
                            0 => Float32x2,
                            1 => Uint32,
                            2 => Float32,
                        ],
                    })],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &self.shaders,
                    entry_point: Some(which.entry()),
                    compilation_options: options(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: SHEET,
                        blend,
                        write_mask: match blend {
                            Some(_) => wgpu::ColorWrites::ALL,
                            None => wgpu::ColorWrites::empty(),
                        },
                    })],
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(blend.is_some()),
                    depth_compare: Some(match blend {
                        Some(_) => wgpu::CompareFunction::Less,
                        None => wgpu::CompareFunction::Always,
                    }),
                    stencil: wgpu::StencilState {
                        front: stencil,
                        back: stencil,
                        read_mask: read,
                        write_mask: write,
                    },
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState {
                    count: if single { 1 } else { SAMPLES },
                    ..Default::default()
                },
                multiview_mask: None,
                cache: None,
            })
    }
}
