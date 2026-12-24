//! How the device draws triangles, for each way to color them and to mix them
//! with what is there.
use super::Corner;
use crate::bindings::Bindings;
use std::collections::HashMap;

/// The format of every sheet.
pub(crate) const SHEET: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// Counts masks, and tells what has painted a sample last.
pub(crate) const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth24PlusStencil8;
/// Every device keeps so many samples of a pixel.
pub(crate) const SAMPLES: u32 = 4;
/// Masks are counted in these bits of a sample.
pub(crate) const COUNTED: u32 = 0x7f;
/// This one says that nothing is painted there.
pub(crate) const SPARED: u32 = 0x80;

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
    /// For pipelines that read less than others.
    empty: wgpu::BindGroupLayout,
    /// Takes the place of what a color comes from. When a pipeline had no group
    /// there at all, wgpu 30 would leave the next one where it was for the
    /// pipeline before.
    pub(crate) nothing: wgpu::BindGroup,
    shaders: wgpu::ShaderModule,
    made: HashMap<Pipeline, wgpu::RenderPipeline>,
}

impl Pipelines {
    pub(crate) fn new(device: &wgpu::Device, bindings: &Bindings) -> Self {
        let source = concat!(
            include_str!("../shaders/passes.wgsl"),
            include_str!("../shaders/fill.wgsl"),
        );
        let empty = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("nothing"),
            entries: &[],
        });
        Self {
            nothing: device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("nothing"),
                layout: &empty,
                entries: &[],
            }),
            empty,
            bindings: bindings.clone(),
            shaders: device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("fill"),
                source: wgpu::ShaderSource::Wgsl(source.into()),
            }),
            made: HashMap::new(),
            device: device.clone(),
        }
    }

    /// Make a pipeline ready.
    pub(crate) fn want(&mut self, which: Pipeline) {
        if !self.made.contains_key(&which) {
            let pipeline = self.make(which);
            self.made.insert(which, pipeline);
        }
    }

    pub(crate) fn get(&self, which: Pipeline) -> &wgpu::RenderPipeline {
        &self.made[&which]
    }

    fn make(&self, which: Pipeline) -> wgpu::RenderPipeline {
        let (bindings, empty) = (&self.bindings, &self.empty);
        let (source, share) = match which {
            Pipeline::Paint {
                colored, weighed, ..
            } => {
                let source = match colored {
                    Colored::Plain | Colored::Gradient | Colored::Weight => empty,
                    Colored::Pixels | Colored::Still => &bindings.pixels,
                    Colored::Image | Colored::Below | Colored::Rest => &bindings.sheet,
                };
                let share = match colored {
                    Colored::Weight | Colored::Rest => &bindings.sheet,
                    _ => &bindings.tone,
                };
                (source, weighed.then_some(share))
            }
            Pipeline::Mask | Pipeline::Unmask => (empty, None),
            Pipeline::Spare => (&bindings.pixels, None),
        };
        let layout = (self.device).create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("fill"),
            bind_group_layouts: &[Some(&bindings.turn), Some(source), share],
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
                    count: SAMPLES,
                    ..Default::default()
                },
                multiview_mask: None,
                cache: None,
            })
    }
}
