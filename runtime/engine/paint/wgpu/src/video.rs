//! The frames of movies. A movie holds its colors in a way of its own, and the
//! device turns them into those of a picture.
use crate::{average::PICTURE, carrier::Carrier, recorder::Recorder, shader::own_shader};
use nothing_picture::{Format, Pixels, video_tones};
use wgpu::util::DeviceExt;

/// Finds out the colors of movies.
pub(crate) struct Developer {
    device: wgpu::Device,
    pipeline: wgpu::RenderPipeline,
    tones: wgpu::Buffer,
}

impl Developer {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let shaders = own_shader(device, "video", include_str!("shaders/video.wgsl"));
        Self {
            device: device.clone(),
            pipeline: device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("video"),
                layout: None,
                vertex: wgpu::VertexState {
                    module: &shaders,
                    entry_point: Some("everywhere"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shaders,
                    entry_point: Some("color"),
                    compilation_options: Default::default(),
                    targets: &[Some(PICTURE.into())],
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            }),
            tones: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("tones"),
                contents: bytemuck::cast_slice(video_tones()),
                usage: wgpu::BufferUsages::STORAGE,
            }),
        }
    }

    /// A texture with the colors of a [`Format::Video`], for all passes that are
    /// recorded from now on.
    pub(crate) fn develop(
        &self,
        recorder: &mut Recorder<'_>,
        carrier: &mut Carrier,
        frame: &Pixels,
    ) -> wgpu::Texture {
        assert_eq!(frame.format(), Format::Video);
        let [width, height] = frame.size();
        let mut load = carrier.load(frame.bytes().len() as u64);
        let stored = load.add(&frame.bytes()[..]);
        let size = load.add(&frame.size());
        load.send(recorder);
        let resources = [
            stored.binding(None),
            size.binding(None),
            self.tones.as_entire_binding(),
        ];
        let entries: Vec<_> = (0..)
            .zip(resources)
            .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
            .collect();
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("a video"),
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &entries,
        });
        let colors = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("a video"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: PICTURE,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = colors.create_view(&Default::default());
        let mut pass = recorder.pass("a video", &view, true, None);
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
        drop(pass);
        colors
    }
}
