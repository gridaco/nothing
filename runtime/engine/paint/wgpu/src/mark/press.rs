//! How the device lays the artwork of brushes.
use super::{Corner, Lay};
use crate::fill::brush::Layouts;
use nothing_picture::Overlap;
use std::collections::HashMap;

/// The format of tones.
pub(crate) const TONE: wgpu::TextureFormat = wgpu::TextureFormat::R16Float;
/// Tells where a strip lies already.
pub(crate) const TAKEN: wgpu::TextureFormat = wgpu::TextureFormat::Depth16Unorm;

/// Each way to lay artwork is made ready when it is used for the first time.
pub(crate) struct Press {
    device: wgpu::Device,
    layout: wgpu::PipelineLayout,
    shaders: wgpu::ShaderModule,
    ways: HashMap<Lay, wgpu::RenderPipeline>,
}

impl Press {
    pub(crate) fn new(device: &wgpu::Device, layouts: &Layouts) -> Self {
        let source = concat!(
            include_str!("../shaders/together.wgsl"),
            include_str!("../shaders/mark.wgsl"),
        );
        Self {
            shaders: device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("marks"),
                source: wgpu::ShaderSource::Wgsl(source.into()),
            }),
            layout: device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("marks"),
                bind_group_layouts: &[Some(&layouts.pixels)],
                ..Default::default()
            }),
            device: device.clone(),
            ways: HashMap::new(),
        }
    }

    pub(crate) fn want(&mut self, lay: Lay) {
        if !self.ways.contains_key(&lay) {
            let pipeline = self.make(lay);
            self.ways.insert(lay, pipeline);
        }
    }

    pub(crate) fn pipeline(&self, lay: Lay) -> &wgpu::RenderPipeline {
        &self.ways[&lay]
    }

    fn make(&self, lay: Lay) -> wgpu::RenderPipeline {
        use wgpu::{BlendFactor::*, BlendOperation::*, CompareFunction::*};
        let part = |src_factor, dst_factor, operation| wgpu::BlendComponent {
            src_factor,
            dst_factor,
            operation,
        };
        let strongest = part(One, One, Max);
        let (entry, mix, shows) = match lay {
            Lay::Strips => ("strip", strongest, Always),
            Lay::Beyond => ("strip", strongest, Less),
            Lay::Copies(Overlap::Strongest) => ("copy", strongest, Always),
            Lay::Copies(Overlap::Accumulate) => ("copy", part(OneMinusDst, One, Add), Always),
        };
        // What lies beyond strips is in the middle between them and nothing.
        let far = f64::from(u8::from(lay == Lay::Beyond)) / 2.;
        self.device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&self.layout),
                vertex: wgpu::VertexState {
                    module: &self.shaders,
                    entry_point: Some("lay"),
                    compilation_options: wgpu::PipelineCompilationOptions {
                        constants: &[("far", far)],
                        ..Default::default()
                    },
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: size_of::<Corner>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2],
                    })],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &self.shaders,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: TONE,
                        blend: Some(wgpu::BlendState {
                            color: mix,
                            alpha: mix,
                        }),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: Default::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: TAKEN,
                    depth_write_enabled: Some(lay == Lay::Strips),
                    depth_compare: Some(shows),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
    }
}
