//! Where a local vector drawing lands: transparent CPU pixels, or a compositor texture that Skia
//! draws on the engine's own wgpu device. Both receive the same canvas calls.
use crate::graphics::Raster;
use anyhow::Result;
use nothing_picture::Picture;
use skia_safe::Canvas;

/// Size and origin have been validated by the caller. The canvas is in local units.
pub(crate) trait Painter {
    type Picture;
    fn paint(
        &mut self,
        size: [u32; 2],
        origin: [i32; 2],
        draw: impl FnOnce(&Canvas) -> Result<()>,
    ) -> Result<Self::Picture>;
}

/// Premultiplied RGBA8 in memory. Every consumer that reads pixels uses this.
pub(crate) struct Cpu;

impl Painter for Cpu {
    type Picture = Raster;
    fn paint(
        &mut self,
        size: [u32; 2],
        origin: [i32; 2],
        draw: impl FnOnce(&Canvas) -> Result<()>,
    ) -> Result<Raster> {
        super::path::rasterize(size, origin, draw)
    }
}

/// A texture the compositor samples, and the local position of its first texel.
pub(crate) type Texture = (wgpu::Texture, [i32; 2]);

#[cfg(feature = "skia-gpu")]
mod graphite {
    use super::super::skia::{self, BrushBatch, Part};
    use super::{Painter, Picture, Texture};
    use anyhow::{Context as _, Result, ensure};
    use skia_safe::gpu::graphite;
    use skia_safe::{
        AlphaType, Canvas, Color, ColorSpace, ColorType, Image, ImageInfo, gpu,
        image::RequiredProperties,
    };
    use std::{cell::RefCell, collections::VecDeque, rc::Rc};

    const RASTER_CACHE_BYTES: usize = 32 << 20;
    const RASTER_CACHE_ENTRIES: usize = 32;

    struct UploadedImage {
        key: (u32, bool),
        image: Image,
        bytes: usize,
    }

    #[derive(Default)]
    struct RasterCache {
        recent: VecDeque<UploadedImage>,
        bytes: usize,
        failed: Option<u32>,
    }

    #[derive(Clone, Default)]
    struct RasterImages(Rc<RefCell<RasterCache>>);

    impl graphite::ImageProvider for RasterImages {
        fn find_or_create(
            &self,
            recorder: &graphite::BorrowedRecorder,
            image: &Image,
            required: RequiredProperties,
        ) -> Option<Image> {
            let key = (image.unique_id(), required.mipmapped);
            {
                let mut cache = self.0.borrow_mut();
                if let Some(index) = cache.recent.iter().position(|entry| entry.key == key) {
                    let entry = cache.recent.remove(index).unwrap();
                    let image = entry.image.clone();
                    cache.recent.push_back(entry);
                    return Some(image);
                }
            }

            // Graphite can call the provider recursively while replaying a picture image.
            // Release the cache borrow before asking it to upload or replay the source.
            let uploaded = if image.is_texture_backed() {
                None
            } else {
                recorder.texture_from_image(image, required)
            };
            let mut cache = self.0.borrow_mut();
            let Some(uploaded) = uploaded else {
                cache.failed.get_or_insert(key.0);
                return None;
            };
            let bytes = uploaded.texture_size();
            if (1..=RASTER_CACHE_BYTES).contains(&bytes) {
                while cache.recent.len() >= RASTER_CACHE_ENTRIES
                    || cache.bytes + bytes > RASTER_CACHE_BYTES
                {
                    cache.bytes -= cache.recent.pop_front().unwrap().bytes;
                }
                cache.recent.push_back(UploadedImage {
                    key,
                    bytes,
                    image: uploaded.clone(),
                });
                cache.bytes += bytes;
            }
            Some(uploaded)
        }
    }

    /// Skia's Graphite renderer on the compositor's device and queue. Its submissions precede
    /// the compositor's own, so a painted texture is complete before a pass samples it.
    pub(crate) struct SkiaGpu {
        device: wgpu::Device,
        context: graphite::Context,
        recorder: RefCell<graphite::Recorder>,
        queue: wgpu::Queue,
        brush_pipeline: std::cell::OnceCell<Option<wgpu::ComputePipeline>>,
        raster_images: RasterImages,
        kept: skia::Kept,
    }

    impl SkiaGpu {
        pub(crate) fn clear_image_cache(&mut self) {
            *self.raster_images.0.borrow_mut() = RasterCache::default();
            self.kept = skia::Kept::default();
        }

        pub(crate) fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Result<Self> {
            let mut context = graphite::wgpu::context_factory::make_wgpu(device, queue, None)
                .context("Skia cannot draw on this wgpu device")?;
            let raster_images = RasterImages::default();
            let mut options = graphite::RecorderOptions::new();
            options.set_image_provider(raster_images.clone());
            let recorder = context
                .make_recorder(Some(&options))
                .context("create Skia recorder")?;
            Ok(Self {
                device: device.clone(),
                context,
                recorder: RefCell::new(recorder),
                queue: queue.clone(),
                brush_pipeline: Default::default(),
                raster_images,
                kept: skia::Kept::default(),
            })
        }

        /// Paint a picture. `first` is the image of the background and of so
        /// many things after it, if there is one already.
        pub(crate) fn paint_picture(
            &mut self,
            picture: &Picture,
            first: Option<(usize, Image)>,
        ) -> Result<Texture> {
            self.paint_srgb(picture.size, [0; 2], |canvas, brushes| {
                let part = match first {
                    Some((count, image)) => {
                        canvas.draw_image(image, (0., 0.), None);
                        Part::After(count)
                    }
                    None => Part::All,
                };
                skia::paint_part(canvas, brushes.kept, Some(brushes), picture, part)
            })
        }

        /// Draw in encoded sRGB, matching the color space of the CPU artwork raster.
        pub(crate) fn paint_srgb(
            &mut self,
            size: [u32; 2],
            origin: [i32; 2],
            draw: impl FnOnce(&Canvas, &BrushBatch<'_>) -> Result<()>,
        ) -> Result<Texture> {
            self.paint_in(size, origin, Some(ColorSpace::new_srgb()), draw)
        }

        /// Paint the background and the first things of a picture. The image
        /// stays on this Graphite context for later pictures to start from.
        pub(crate) fn paint_first(&mut self, picture: &Picture, count: usize) -> Result<Image> {
            self.validate_size(picture.size)?;
            let [width, height] = picture.size.map(|side| side as i32);
            let info = ImageInfo::new(
                (width, height),
                ColorType::RGBA8888,
                AlphaType::Premul,
                ColorSpace::new_srgb(),
            );
            let painted = (|| {
                let mut surface = graphite::surfaces::render_target(
                    self.recorder.get_mut(),
                    &info,
                    gpu::Mipmapped::No,
                    None,
                    Some("prepared NCF artwork"),
                )
                .context("create Skia artwork surface")
                .map_err(crate::GpuArtworkFault)?;
                let canvas = surface.canvas();
                canvas.clear(Color::TRANSPARENT);
                self.draw(canvas, |canvas, brushes| {
                    let part = Part::First(count);
                    skia::paint_part(canvas, brushes.kept, Some(brushes), picture, part)
                })?;
                // This image shares the surface's backing. Dropping the surface freezes its
                // contents and adds its pending work to the recorder before we snap it.
                graphite::surfaces::as_image(&surface)
                    .context("create Skia artwork image")
                    .map_err(|error| crate::GpuArtworkFault(error).into())
            })();
            self.submit(painted)
        }

        fn paint_in(
            &mut self,
            size: [u32; 2],
            origin: [i32; 2],
            color_space: Option<ColorSpace>,
            draw: impl FnOnce(&Canvas, &BrushBatch<'_>) -> Result<()>,
        ) -> Result<Texture> {
            self.validate_size(size)?;
            let texture = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("compositor input drawn by Skia"),
                size: wgpu::Extent3d {
                    width: size[0],
                    height: size[1],
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::COPY_SRC
                    | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            let painted = (|| {
                let mut surface = graphite::wgpu::surfaces::wrap_texture(
                    self.recorder.get_mut(),
                    &texture,
                    ColorType::RGBA8888,
                    color_space,
                    None,
                )
                .context("wrap compositor texture for Skia")
                .map_err(crate::GpuArtworkFault)?;
                let canvas = surface.canvas();
                canvas.clear(Color::TRANSPARENT);
                canvas.translate((-(origin[0] as f32), -(origin[1] as f32)));
                self.draw(canvas, draw)
            })();
            self.submit(painted)?;
            Ok((texture, origin))
        }

        fn draw(
            &self,
            canvas: &Canvas,
            draw: impl FnOnce(&Canvas, &BrushBatch<'_>) -> Result<()>,
        ) -> Result<()> {
            let brushes = BrushBatch::new(
                &self.device,
                &self.queue,
                Some(&self.recorder),
                &self.brush_pipeline,
                &self.kept,
            );
            if let Err(error) = draw(canvas, &brushes) {
                // Dropping open upload views schedules queue writes. Submit
                // those writes without dispatching abandoned masks. Otherwise
                // each failed drawing pins its staging until a successful one.
                drop(brushes);
                self.queue.submit([]);
                return Err(error);
            }
            brushes.submit();
            self.kept.sweep();
            Ok(())
        }

        fn validate_size(&self, size: [u32; 2]) -> Result<()> {
            let limit = self.device.limits().max_texture_dimension_2d;
            ensure!(
                size.iter().all(|&n| n > 0 && n <= limit),
                "drawing {} × {} exceeds the supported range 1..={limit}",
                size[0],
                size[1]
            );
            Ok(())
        }

        fn submit<T>(&mut self, painted: Result<T>) -> Result<T> {
            // Discard any partial recording on failure before the recorder is reused.
            let recording = self.recorder.get_mut().snap();
            let result = (|| {
                let picture = painted?;
                if let Some(id) = self.raster_images.0.borrow().failed {
                    return Err(crate::GpuArtworkFault(anyhow::anyhow!(
                        "upload image {id} for Skia drawing"
                    ))
                    .into());
                }
                let mut recording = recording
                    .context("record Skia drawing")
                    .map_err(crate::GpuArtworkFault)?;
                let status = self
                    .context
                    .insert_recording(&graphite::InsertRecordingInfo::new(&mut recording));
                if status != graphite::InsertStatus::Success {
                    return Err(crate::GpuArtworkFault(anyhow::anyhow!(
                        "insert Skia drawing: {status:?}"
                    ))
                    .into());
                }
                if !self.context.submit(None) {
                    return Err(
                        crate::GpuArtworkFault(anyhow::anyhow!("submit Skia drawing")).into(),
                    );
                }
                self.context.check_async_work_completion();
                Ok(picture)
            })();
            if result.is_err() {
                // The cache may refer to textures that the discarded recording never filled.
                self.clear_image_cache();
            }
            result
        }
    }

    impl Painter for SkiaGpu {
        type Picture = Texture;
        fn paint(
            &mut self,
            size: [u32; 2],
            origin: [i32; 2],
            draw: impl FnOnce(&Canvas) -> Result<()>,
        ) -> Result<Texture> {
            self.paint_in(size, origin, None, |canvas, _| draw(canvas))
        }
    }
}

#[cfg(feature = "skia-gpu")]
pub(crate) use graphite::SkiaGpu;

/// A build without the painter has no value of this type, so its call sites need no conditions.
#[cfg(not(feature = "skia-gpu"))]
pub(crate) enum SkiaGpu {}

#[cfg(not(feature = "skia-gpu"))]
impl SkiaGpu {
    pub(crate) fn clear_image_cache(&mut self) {
        match *self {}
    }

    pub(crate) fn new(_: &wgpu::Device, _: &wgpu::Queue) -> Result<Self> {
        anyhow::bail!("GPU artwork painting is unavailable in this build")
    }

    pub(crate) fn paint_picture(
        &mut self,
        _: &Picture,
        _: Option<(usize, skia_safe::Image)>,
    ) -> Result<Texture> {
        match *self {}
    }

    pub(crate) fn paint_first(&mut self, _: &Picture, _: usize) -> Result<skia_safe::Image> {
        match *self {}
    }
}

#[cfg(not(feature = "skia-gpu"))]
impl Painter for SkiaGpu {
    type Picture = Texture;
    fn paint(
        &mut self,
        _: [u32; 2],
        _: [i32; 2],
        _: impl FnOnce(&Canvas) -> Result<()>,
    ) -> Result<Texture> {
        match *self {}
    }
}

/// Bytes that differ by more than a rounding step. A native path is drawn on the device and an
/// SVG of the same shape on the CPU, so their antialiased edges may round differently.
#[cfg(test)]
pub(crate) fn bytes_beyond_edge_rounding(left: &[u8], right: &[u8]) -> usize {
    assert_eq!(left.len(), right.len());
    left.iter()
        .zip(right)
        .filter(|(a, b)| a.abs_diff(**b) > 1)
        .count()
}
