//! The compositor: it paints the frames of a film on the graphics card.
mod card;
mod compose;
mod layer;
#[cfg(target_os = "macos")]
mod metal_queue;
#[cfg(nothing_n3)]
pub(crate) mod n3;
mod readback;
mod scenes;
pub(crate) mod spatial;

use crate::{render_policy::DeviceLost, render_runtime::RenderBackend};
use anyhow::{Result, bail, ensure};
pub(crate) use card::Card;
#[cfg(test)]
pub(crate) use card::coarse;
pub(crate) use compose::{FrameInputs, PrimaryPicture};
use nothing_picture::{Format, Pixels};
pub(crate) use readback::Readback;
use scenes::Scenes;
#[cfg(any(nothing_n3, test, feature = "cycles"))]
use std::cell::RefCell;

pub(crate) struct Gpu {
    card: Card,
    device: wgpu::Device,
    queue: wgpu::Queue,
    layer_pipeline: wgpu::RenderPipeline,
    exposure_pipeline: wgpu::RenderPipeline,
    scenes: Scenes,
    #[cfg(any(feature = "cycles", all(test, not(nothing_n3))))]
    spatial: RefCell<Option<spatial::SpatialPass>>,
    #[cfg(nothing_n3)]
    n3: RefCell<Option<Box<n3::Pass>>>,
}

const TARGET_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

fn extent([width, height]: [u32; 2]) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    }
}

/// How much light a stored value of a color is.
fn linear(value: u8) -> f32 {
    let stored = f32::from(value) / 255.;
    if stored <= 0.04045 {
        stored / 12.92
    } else {
        ((stored + 0.055) / 1.055).powf(2.4)
    }
}

impl Gpu {
    #[cfg(test)]
    pub(crate) fn new() -> Result<Self> {
        Self::new_for_backend(RenderBackend::Auto)
    }

    pub(crate) fn new_for_backend(backend: RenderBackend) -> Result<Self> {
        ensure!(
            std::env::var_os("NOTHING_SKIA_GPU").is_none(),
            "NOTHING_SKIA_GPU chose between two painters. There is only one now, \
             and it paints on the graphics card. Remove the variable."
        );
        let (card, device, queue) = Card::open(match backend {
            RenderBackend::Auto => wgpu::Backends::all(),
            RenderBackend::Metal => wgpu::Backends::METAL,
        })?;
        let pipelines = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<_> {
            let over = Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);
            Ok([
                Self::pipeline(&device, "a layer", include_str!("gpu/layer.wgsl"), over)?,
                Self::pipeline(
                    &device,
                    "the exposure",
                    include_str!("gpu/exposure.wgsl"),
                    None,
                )?,
            ])
        }));
        let scenes = Scenes::new(&device, &queue);
        if let Some(trouble) = card.trouble() {
            return Err(trouble);
        }
        let [layer_pipeline, exposure_pipeline] =
            pipelines.unwrap_or_else(|panic| std::panic::resume_unwind(panic))?;
        Ok(Self {
            card,
            device,
            queue,
            layer_pipeline,
            exposure_pipeline,
            scenes,
            #[cfg(any(feature = "cycles", all(test, not(nothing_n3))))]
            spatial: Default::default(),
            #[cfg(nothing_n3)]
            n3: Default::default(),
        })
    }

    /// Runs `fragment` for every pixel that the scissor leaves.
    fn pipeline(
        device: &wgpu::Device,
        name: &str,
        fragment: &str,
        blend: Option<wgpu::BlendState>,
    ) -> Result<wgpu::RenderPipeline> {
        Self::pipeline_for(device, name, fragment, blend, TARGET_FORMAT)
    }

    fn pipeline_for(
        device: &wgpu::Device,
        name: &str,
        fragment: &str,
        blend: Option<wgpu::BlendState>,
        format: wgpu::TextureFormat,
    ) -> Result<wgpu::RenderPipeline> {
        let errors = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let text = [include_str!("gpu/fullscreen.wgsl"), fragment].join("\n");
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(name),
            source: wgpu::ShaderSource::Wgsl(text.into()),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(name),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vertex"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fragment"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        if let Some(error) = pollster::block_on(errors.pop()) {
            bail!("the shader for {name}: {error}");
        }
        Ok(pipeline)
    }

    pub(crate) fn clear_scenes(&mut self) {
        self.scenes.clear();
        #[cfg(nothing_n3)]
        self.n3.take();
    }

    pub(crate) fn allocation_probe(&self) -> impl Fn() -> Option<u64> + Send + 'static {
        #[cfg(target_os = "macos")]
        let device = self.device.clone();
        move || {
            #[cfg(target_os = "macos")]
            {
                use objc2_metal::MTLDevice;
                // Only read Metal's allocation counter while the wgpu HAL guard is alive.
                let hal = unsafe { device.as_hal::<wgpu::hal::api::Metal>() }?;
                Some(hal.raw_device().currentAllocatedSize() as u64)
            }
            #[cfg(not(target_os = "macos"))]
            {
                None
            }
        }
    }

    pub(crate) fn is_lost(&self) -> bool {
        self.card.is_lost()
    }

    /// What the graphics card says went wrong since this was asked the last
    /// time. What is kept may miss what the card refused to do, so all of it
    /// goes.
    pub(crate) fn take_trouble(&mut self) -> Option<anyhow::Error> {
        let mut trouble = self.card.trouble()?;
        self.card.forgive();
        if let Some(lost) = trouble.downcast_mut::<DeviceLost>() {
            lost.shaders = self.scenes.suspects(self.card.gave_up_on());
        }
        self.scenes = Scenes::new(&self.device, &self.queue);
        #[cfg(any(feature = "cycles", all(test, not(nothing_n3))))]
        self.spatial.take();
        #[cfg(nothing_n3)]
        self.n3.take();
        Some(trouble)
    }

    /// Ask the graphics card for something that it can't do.
    #[cfg(test)]
    pub(crate) fn ask_too_much(&self) {
        self.render_texture("too large", [u32::MAX, 1]);
    }

    pub(crate) fn adapter_name(&self) -> &str {
        self.card.name()
    }

    /// What a scene's picture looks like before anything is stacked on it.
    #[cfg(test)]
    pub(crate) fn paint_picture(&self, picture: &nothing_picture::Picture) -> Result<Vec<u8>> {
        let quality = nothing_paint_wgpu::Quality::Finished;
        let all = (picture, picture.size);
        self.read_texture(&self.scenes.paint(all, quality, "a picture")?)
    }

    #[cfg(test)]
    pub(crate) fn coarse(&self) -> u8 {
        coarse(&self.device)
    }

    fn render_texture(&self, label: &str, size: [u32; 2]) -> wgpu::Texture {
        self.attachment(label, size, TARGET_FORMAT)
    }

    fn attachment(
        &self,
        label: &str,
        size: [u32; 2],
        format: wgpu::TextureFormat,
    ) -> wgpu::Texture {
        self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: extent(size),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            view_formats: &[],
            texture_binding_view_dimension: None,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST,
        })
    }

    fn clear(commands: &mut wgpu::CommandEncoder, texture: &wgpu::Texture, clear: wgpu::Color) {
        let view = texture.create_view(&Default::default());
        let _clear = commands.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("clear"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(clear),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
    }

    /// A picture that comes from elsewhere, in sRGB.
    fn upload(&self, label: &str, size: [u32; 2], rgba: &[u8]) -> Result<wgpu::Texture> {
        let [width, height] = size;
        self.check_size(size)?;
        ensure!(
            rgba.len() as u64 == u64::from(width) * u64::from(height) * 4,
            "wrong RGBA8 byte count for {width} × {height}: {}",
            rgba.len()
        );
        let texture = self.render_texture(label, size);
        self.queue.write_texture(
            texture.as_image_copy(),
            rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: None,
            },
            extent(size),
        );
        Ok(texture)
    }

    fn check_size(&self, [width, height]: [u32; 2]) -> Result<()> {
        let limit = self.device.limits().max_texture_dimension_2d;
        ensure!(
            [width, height]
                .iter()
                .all(|side| (1..=limit).contains(side)),
            "image dimensions {width} × {height} exceed the supported range 1..={limit}"
        );
        Ok(())
    }

    /// A texture with the frame of a movie.
    fn movie_frame(
        &self,
        commands: &mut wgpu::CommandEncoder,
        frame: &Pixels,
    ) -> Result<wgpu::Texture> {
        let label = "a movie's frame";
        if frame.format() != Format::Video {
            return self.upload(label, frame.size(), frame.bytes());
        }
        self.check_size(frame.size())?;
        let colors = self.scenes.develop(frame);
        let texture = self.render_texture(label, frame.size());
        commands.copy_texture_to_texture(
            colors.as_image_copy(),
            texture.as_image_copy(),
            texture.size(),
        );
        Ok(texture)
    }

    /// Copy a finished RGBA8 texture to memory, outside any frame in progress.
    #[cfg(any(test, feature = "cycles"))]
    pub(crate) fn read_texture(&self, texture: &wgpu::Texture) -> Result<Vec<u8>> {
        let commands = self.device.create_command_encoder(&Default::default());
        Ok(self.readback(commands, texture)?.pixels)
    }

    fn readback(&self, commands: wgpu::CommandEncoder, target: &wgpu::Texture) -> Result<Readback> {
        let on = (&self.card, &self.device, &self.queue);
        Readback::of(target, commands, on, || self.scenes.finished())
    }
}
