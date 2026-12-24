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
pub(crate) enum Brush {
    Paint {
        color: Color,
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
pub(crate) enum Color {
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

impl Brush {
    fn entry(&self) -> &'static str {
        let (color, weighed) = match self {
            Self::Paint { color, weighed, .. } => (color, weighed),
            Self::Mask | Self::Unmask => return "nothing",
            Self::Spare => return "spare",
        };
        match (color, weighed) {
            (Color::Plain, false) => "plain",
            (Color::Plain, true) => "plain_toned",
            (Color::Gradient, false) => "with_gradient",
            (Color::Gradient, true) => "with_gradient_toned",
            (Color::Pixels, false) => "with_pixels",
            (Color::Pixels, true) => "with_pixels_toned",
            (Color::Still, false) => "with_still",
            (Color::Still, true) => "with_still_toned",
            (Color::Image, _) => "with_image",
            (Color::Weight, _) => "with_weight",
            (Color::Below, _) => "with_below",
            (Color::Rest, false) => "with_rest",
            (Color::Rest, true) => "with_rest_weighed",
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

/// Everything that the device needs to draw with a brush. It is made when a
/// brush is used for the first time.
pub(crate) struct Brushes {
    device: wgpu::Device,
    bindings: Bindings,
    /// For brushes that read less than others.
    empty: wgpu::BindGroupLayout,
    /// Takes the place of what a color comes from. When a brush had no group
    /// there at all, wgpu 30 would leave the next one where it was for the
    /// brush before.
    pub(crate) nothing: wgpu::BindGroup,
    shaders: wgpu::ShaderModule,
    made: HashMap<Brush, wgpu::RenderPipeline>,
}

impl Brushes {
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

    /// Make a brush ready.
    pub(crate) fn want(&mut self, brush: Brush) {
        if !self.made.contains_key(&brush) {
            let pipeline = self.make(brush);
            self.made.insert(brush, pipeline);
        }
    }

    pub(crate) fn pipeline(&self, brush: Brush) -> &wgpu::RenderPipeline {
        &self.made[&brush]
    }

    fn make(&self, brush: Brush) -> wgpu::RenderPipeline {
        let (bindings, empty) = (&self.bindings, &self.empty);
        let (source, share) = match brush {
            Brush::Paint { color, weighed, .. } => {
                let source = match color {
                    Color::Plain | Color::Gradient | Color::Weight => empty,
                    Color::Pixels | Color::Still => &bindings.pixels,
                    Color::Image | Color::Below | Color::Rest => &bindings.sheet,
                };
                let share = match color {
                    Color::Weight | Color::Rest => &bindings.sheet,
                    _ => &bindings.tone,
                };
                (source, weighed.then_some(share))
            }
            Brush::Mask | Brush::Unmask => (empty, None),
            Brush::Spare => (&bindings.pixels, None),
        };
        let layout = (self.device).create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("fill"),
            bind_group_layouts: &[Some(&bindings.turn), Some(source), share],
            ..Default::default()
        });
        let (blend, step) = match brush {
            Brush::Paint { mix, .. } => (Some(mix.blend()), mix.step()),
            Brush::Mask | Brush::Unmask | Brush::Spare => (None, 0),
        };
        let stencil = |compare, pass_op| wgpu::StencilFaceState {
            compare,
            fail_op: wgpu::StencilOperation::Keep,
            depth_fail_op: wgpu::StencilOperation::Keep,
            pass_op,
        };
        let stencil = match brush {
            Brush::Paint { .. } => {
                stencil(wgpu::CompareFunction::Equal, wgpu::StencilOperation::Keep)
            }
            // Where triangles lie on each other, only the first one counts.
            Brush::Mask => stencil(
                wgpu::CompareFunction::Equal,
                wgpu::StencilOperation::IncrementClamp,
            ),
            Brush::Unmask => stencil(wgpu::CompareFunction::Less, wgpu::StencilOperation::Replace),
            Brush::Spare => stencil(
                wgpu::CompareFunction::Always,
                wgpu::StencilOperation::Replace,
            ),
        };
        // What is spared stays so. No count is the same there.
        let (read, write) = match brush {
            Brush::Paint { .. } | Brush::Mask => (COUNTED | SPARED, COUNTED),
            Brush::Unmask => (COUNTED, COUNTED),
            Brush::Spare => (SPARED, SPARED),
        };
        let constants = [("step", f64::from(step))];
        let options = || wgpu::PipelineCompilationOptions {
            constants: &constants,
            ..Default::default()
        };
        self.device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(brush.entry()),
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
                    entry_point: Some(brush.entry()),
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
