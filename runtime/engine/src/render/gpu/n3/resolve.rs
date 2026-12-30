//! N3 hands Nothing linear light. The only readback here is the finished
//! group in the normal Final store format. Live pictures stay on the card.
use super::Gpu;
use anyhow::Result;
use nothing_spatial_n3::render::{Guide, Guides, Layer, Picture, Renderer};
use wgpu::{CommandEncoder, RenderPipeline, Texture, TextureView, util::DeviceExt};

const LINEAR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

pub(super) struct Resolve {
    film: RenderPipeline,
    filter: RenderPipeline,
}

impl Resolve {
    pub(super) fn new(gpu: &Gpu) -> Result<Self> {
        Ok(Self {
            film: Gpu::pipeline(&gpu.device, "N3 film", include_str!("film.wgsl"), None)?,
            filter: Gpu::pipeline_for(
                &gpu.device,
                "N3 spatial denoise",
                include_str!("denoise.wgsl"),
                None,
                LINEAR,
            )?,
        })
    }

    pub(super) fn draw(
        &self,
        gpu: &Gpu,
        commands: &mut CommandEncoder,
        renderer: &mut Renderer,
        picture: &Picture,
        size: [u32; 2],
        exposure: Option<f32>,
    ) -> Texture {
        let target = gpu.render_texture("N3 spatial group", size);
        let attachment = |name| {
            gpu.attachment(name, picture.size().into(), LINEAR)
                .create_view(&Default::default())
        };
        let light = attachment("N3 light");
        let art = if picture.keeps_layers() {
            let art = attachment("N3 artwork");
            renderer.paint_layer(picture, Layer::Artwork, commands, &art, LINEAR);
            renderer.paint_layer(picture, Layer::Scene, commands, &light, LINEAR);
            Some(art)
        } else {
            renderer.paint(picture, commands, &light, LINEAR);
            None
        };
        if picture.guides() != Guides::None {
            let base = attachment("N3 surface color");
            let normal = attachment("N3 normals");
            let temp = attachment("N3 denoise");
            renderer.paint_guide(picture, Guide::SurfaceColor, commands, &base, LINEAR);
            renderer.paint_guide(picture, Guide::Normal, commands, &normal, LINEAR);
            let sensitivity = (0.4 * (picture.samples() as f32).sqrt()).clamp(0.3, 12.);
            // A moving picture usually has just one sample on a half-size
            // grid. Give it wider support without carrying any history.
            let passes = if picture.size().to_array() == size {
                2
            } else {
                4
            };
            for step in 0..passes {
                let (from, to) = if step % 2 == 0 {
                    (&light, &temp)
                } else {
                    (&temp, &light)
                };
                let stride = (1u32 << step) as f32;
                apply(
                    gpu,
                    commands,
                    &self.filter,
                    &[from, &base, &normal],
                    [stride, sensitivity, 0., 0.],
                    to,
                );
            }
        }
        let offset = picture.place_in_pixel().unwrap_or_default();
        apply(
            gpu,
            commands,
            &self.film,
            &[&light, art.as_ref().unwrap_or(&light)],
            [
                exposure.map_or(-1., f32::exp2),
                u8::from(art.is_some()) as f32,
                size[0] as f32,
                size[1] as f32,
                offset.x,
                offset.y,
                0.,
                0.,
            ],
            &target.create_view(&Default::default()),
        );
        target
    }
}

fn apply<const N: usize>(
    gpu: &Gpu,
    commands: &mut CommandEncoder,
    pipeline: &RenderPipeline,
    inputs: &[&TextureView],
    parameters: [f32; N],
    target: &TextureView,
) {
    let params = gpu
        .device
        .create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("N3 resolve settings"),
            contents: parameters.map(f32::to_le_bytes).as_flattened(),
            usage: wgpu::BufferUsages::UNIFORM,
        });
    let mut entries: Vec<_> = inputs
        .iter()
        .enumerate()
        .map(|(i, texture)| wgpu::BindGroupEntry {
            binding: i as u32,
            resource: wgpu::BindingResource::TextureView(texture),
        })
        .collect();
    entries.push(wgpu::BindGroupEntry {
        binding: entries.len() as u32,
        resource: params.as_entire_binding(),
    });
    let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("N3 resolve"),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &entries,
    });
    let mut pass = commands.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("N3 resolve"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: target,
            resolve_target: None,
            depth_slice: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                store: wgpu::StoreOp::Store,
            },
        })],
        ..Default::default()
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, &group, &[]);
    pass.draw(0..3, 0..1);
}
