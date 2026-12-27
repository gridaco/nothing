//! One frame of a film, from what lies under everything up to the scene on
//! top.
use super::{
    Gpu, TARGET_FORMAT, extent,
    layer::{Layer, TexelColor},
    linear,
    readback::Readback,
    scenes::Extent,
};
use crate::{
    camera::Camera,
    graphics::{Exposure, Graphic, PaintCache, PaintStats, SampleTime, SceneLayer, grow},
    render::{
        affine::SampledTransform,
        ncf::{ArtworkPatch, Shown},
    },
    render_snapshot::{RasterTarget, RenderViewport},
};
use anyhow::{Context, Result, ensure};
use nothing_picture::Pixels;
use std::time::Instant;

pub(crate) struct FrameInputs<'a> {
    /// The film's own size. The raster can have another one.
    pub(crate) size: [u32; 2],
    pub(crate) primary: PrimaryPicture<'a>,
    /// What the shot shows over that.
    pub(crate) graphic: Option<&'a Graphic>,
    /// The shot's own frame. Its camera goes by it, too.
    pub(crate) clock: u32,
    pub(crate) camera: Option<&'a Camera>,
    /// The scenes above the shot from the lowest up, each with its own frame.
    pub(crate) overlays: Vec<(&'a SceneLayer, u32)>,
    pub(crate) exposure: Option<Exposure>,
    /// How far this moment is on the way to the next frame.
    pub(crate) fraction: Option<(u32, u32)>,
    pub(crate) raster: RasterTarget,
    /// What is being edited right now.
    pub(crate) edit: Option<&'a ArtworkPatch>,
    /// Whether the shaders that scenes link may run.
    pub(crate) shaders: bool,
}

#[cfg(test)]
impl<'a> FrameInputs<'a> {
    /// A picture of this size with nothing above what lies under everything.
    pub(super) fn only(size: [u32; 2], primary: PrimaryPicture<'a>) -> Self {
        Self {
            size,
            primary,
            graphic: None,
            clock: 0,
            camera: None,
            overlays: vec![],
            exposure: None,
            fraction: None,
            raster: RasterTarget::native(size),
            edit: None,
            shaders: false,
        }
    }
}

/// What lies under everything.
#[derive(Clone, Copy)]
pub(crate) enum PrimaryPicture<'a> {
    /// The frame of a movie, as large as the film.
    Decoded(&'a Pixels),
    /// An even color in sRGB.
    Background([u8; 3]),
    /// Nothing. The picture keeps its alpha.
    Transparent,
}

/// What lies under everything, as a texture.
struct Base {
    texture: wgpu::Texture,
    color: TexelColor,
    /// Whether it has to be laid over black. If not, it is a picture already, and
    /// everything else can be painted on it.
    is_laid: bool,
    /// See [`Layer::clamp_edges`].
    clamp_edges: bool,
}

/// What it takes to paint something into a frame.
pub(super) struct Painting<'a> {
    pub(super) gpu: &'a Gpu,
    pub(super) commands: &'a mut wgpu::CommandEncoder,
    pub(super) cache: &'a mut PaintCache,
    pub(super) stats: &'a mut PaintStats,
    edit: Option<&'a ArtworkPatch>,
    shaders: bool,
}

impl Painting<'_> {
    pub(super) fn scene(
        &mut self,
        (layer, extent): (&SceneLayer, Extent),
        time: SampleTime,
        viewport: RenderViewport,
    ) -> Result<wgpu::Texture> {
        let shown = Shown {
            viewport,
            standalone: layer.standalone,
            time,
            fps: layer.fps,
            shaders: self.shaders,
        };
        let scenes = &self.gpu.scenes;
        let shown = (shown, extent);
        let texture = scenes.texture(&layer.scene, shown, self.edit, self.stats)?;
        grow(&mut self.stats.ncf_artwork_extent, &texture);
        Ok(texture)
    }

    /// Paint a scene and lay it over the picture.
    pub(super) fn lay_scene(
        &mut self,
        target: &wgpu::Texture,
        (layer, extent): (&SceneLayer, Extent),
        time: SampleTime,
        viewport: RenderViewport,
        transform: Option<SampledTransform>,
    ) -> Result<()> {
        let texture = self.scene((layer, extent), time, viewport)?;
        let texels = [texture.width(), texture.height()];
        let laid = Layer {
            texture: &texture,
            color: TexelColor::SrgbPremultiplied,
            scale: layer
                .scene
                .artwork_scale(viewport, layer.standalone, texels),
            transform,
            clamp_edges: false,
        };
        self.gpu.lay(self.commands, target, &laid);
        Ok(())
    }

    /// Begin a picture with what lies under everything.
    fn lay_base(
        &mut self,
        target: &wgpu::Texture,
        base: &Base,
        transform: Option<SampledTransform>,
    ) {
        if base.is_laid {
            Gpu::clear(self.commands, target, wgpu::Color::BLACK);
            let laid = Layer {
                texture: &base.texture,
                color: base.color,
                scale: [1.; 2],
                transform,
                clamp_edges: base.clamp_edges,
            };
            self.gpu.lay(self.commands, target, &laid);
        } else if *target != base.texture {
            self.commands.copy_texture_to_texture(
                base.texture.as_image_copy(),
                target.as_image_copy(),
                target.size(),
            );
        }
    }

    /// Paint all that a frame shows at one moment. While a shutter is open, it
    /// has several of them.
    fn moment(
        &mut self,
        target: &wgpu::Texture,
        base: &Base,
        inputs: &FrameInputs<'_>,
        index: u32,
    ) -> Result<()> {
        let &FrameInputs {
            size: authored,
            graphic,
            clock,
            camera,
            ref overlays,
            exposure,
            fraction,
            raster,
            ..
        } = inputs;
        let viewport = RenderViewport { authored, raster };
        let fit = SampledTransform::scale(raster.scale(authored));
        let at = |frame| SampleTime::at(frame, exposure, index).with_fraction(fraction);
        let time = at(clock);
        let view = match camera.and_then(|camera| camera.affine(time, authored)) {
            Some(moved) => Some(fit.map_or(moved, |fit| moved.then(fit))),
            None => fit,
        };
        self.lay_base(target, base, view);
        match graphic {
            Some(Graphic::Scene(layer)) => {
                let extent = camera.map_or(Extent::Frame, |_| Extent::Whole);
                self.lay_scene(target, (layer, extent), time, viewport, view)?;
            }
            Some(Graphic::Scene3d(scene)) => {
                let eye = camera
                    .and_then(|camera| camera.perspective(time))
                    .context("a scene3d requires a selected perspective camera")?;
                self.lay_scene_3d(target, scene, time, viewport, eye, view)?;
            }
            None => {}
        }
        for &(layer, frame) in overlays {
            self.lay_scene(target, (layer, Extent::Frame), at(frame), viewport, fit)?;
        }
        Ok(())
    }
}

impl Gpu {
    /// Paint a frame and get its pixels.
    pub(crate) fn compose(
        &self,
        inputs: &FrameInputs<'_>,
        cache: &mut PaintCache,
    ) -> Result<(Vec<u8>, PaintStats)> {
        let frame = self.compose_once(inputs, cache);
        if frame.is_err() {
            // What was painted for them may never have reached the graphics card.
            cache.live_surfaces.clear();
        }
        frame
    }

    fn compose_once(
        &self,
        inputs: &FrameInputs<'_>,
        cache: &mut PaintCache,
    ) -> Result<(Vec<u8>, PaintStats)> {
        let &FrameInputs {
            primary,
            graphic,
            ref overlays,
            exposure,
            raster,
            edit,
            shaders,
            ..
        } = inputs;
        let [width, height] = raster.size;
        let limit = self.device.limits().max_texture_dimension_2d;
        ensure!(
            [width, height]
                .iter()
                .all(|side| (1..=limit).contains(side)),
            "output extent {width} × {height} exceeds the supported range 1..={limit}"
        );
        let count = exposure.map_or(1, |e| u32::from(e.samples));
        ensure!(
            exposure.is_none()
                || u64::from(width) * u64::from(height) * 4 * u64::from(count) <= 256 * 1024 * 1024,
            "temporal sample array exceeds the 256 MiB study limit"
        );
        let mut commands = self.device.create_command_encoder(&Default::default());
        let base = self.base(&mut commands, inputs)?;
        // The rest is painted right into the base, unless the next sample needs
        // that once more.
        let target = if base.is_laid || exposure.is_some() {
            self.render_texture("composited picture", raster.size)
        } else {
            base.texture.clone()
        };
        let samples = exposure.map(|_| self.samples(count, raster.size));
        let mut stats = PaintStats {
            temporal_samples: count,
            ..Default::default()
        };
        let shown = graphic.into_iter().flat_map(Graphic::scenes);
        let above = overlays.iter().map(|&(layer, _)| layer);
        self.scenes
            .begin_frame(shown.chain(above).map(|layer| &layer.scene));
        let mut painting = Painting {
            gpu: self,
            commands: &mut commands,
            cache,
            stats: &mut stats,
            edit,
            shaders,
        };
        for index in 0..count {
            painting.moment(&target, &base, inputs, index)?;
            if let Some(array) = &samples {
                let (from, size) = (target.as_image_copy(), target.size());
                let mut sample = array.as_image_copy();
                sample.origin.z = index;
                painting
                    .commands
                    .copy_texture_to_texture(from, sample, size);
            }
        }
        if let Some(samples) = samples {
            self.average(&mut commands, &samples, &target);
        }
        let began = Instant::now();
        let Readback {
            mut pixels,
            size,
            stride,
            longest_pass,
        } = self.readback(commands, &target)?;
        stats.final_target_size = raster.size;
        stats.readback_size = size;
        stats.readback_row_pitch = stride;
        stats.longest_pass_us = longest_pass.map(|took| took.as_micros() as u64);
        if matches!(primary, PrimaryPicture::Transparent) {
            straight_srgb(&mut pixels);
        }
        stats.submit_and_readback_us = began.elapsed().as_micros() as u64;
        Ok((pixels, stats))
    }

    /// Get ready what lies under everything.
    fn base(&self, commands: &mut wgpu::CommandEncoder, inputs: &FrameInputs<'_>) -> Result<Base> {
        let &FrameInputs {
            primary,
            camera,
            raster,
            ..
        } = inputs;
        let mut even = |color| {
            let texture = self.render_texture("a background", raster.size);
            Self::clear(commands, &texture, color);
            (texture, TexelColor::LinearPremultiplied)
        };
        let (texture, color) = match primary {
            PrimaryPicture::Decoded(frame) => {
                (self.movie_frame(commands, frame)?, frame.format().into())
            }
            PrimaryPicture::Background(color) => {
                let [r, g, b] = color.map(|value| f64::from(linear(value)));
                even(wgpu::Color { r, g, b, a: 1. })
            }
            PrimaryPicture::Transparent => even(wgpu::Color::TRANSPARENT),
        };
        // The frame of a movie can have another size than the picture, and a
        // camera moves it. Every other base is as large as the picture and stays.
        let resized = texture.size() != extent(raster.size);
        let moved = matches!(primary, PrimaryPicture::Decoded(_))
            && matches!(camera, Some(Camera::Orthographic { .. }));
        Ok(Base {
            is_laid: resized || moved || color == TexelColor::LinearStraight,
            clamp_edges: resized && !moved,
            texture,
            color,
        })
    }

    /// Room for all moments that a frame has while a shutter is open.
    fn samples(&self, count: u32, size: [u32; 2]) -> wgpu::Texture {
        self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("temporal sample array"),
            size: wgpu::Extent3d {
                depth_or_array_layers: count,
                ..extent(size)
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: TARGET_FORMAT,
            view_formats: &[],
            texture_binding_view_dimension: None,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        })
    }

    /// The mean of what a frame shows while the shutter is open.
    fn average(
        &self,
        commands: &mut wgpu::CommandEncoder,
        samples: &wgpu::Texture,
        target: &wgpu::Texture,
    ) {
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("temporal samples"),
            layout: &self.exposure_pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(
                    &samples.create_view(&Default::default()),
                ),
            }],
        });
        let view = target.create_view(&Default::default());
        let mut pass = commands.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("resolve temporal exposure"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.exposure_pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    }
}

/// In the picture, colors are multiplied by their alpha as linear light. A
/// scene on its own goes out with its colors as they are.
fn straight_srgb(rgba: &mut [u8]) {
    for [r, g, b, a] in rgba.as_chunks_mut::<4>().0 {
        if *a == u8::MAX {
            continue;
        }
        if *a == 0 {
            [r, g, b].into_iter().for_each(|value| *value = 0);
            continue;
        }
        let alpha = f32::from(*a) / 255.;
        for value in [r, g, b] {
            let linear = (linear(*value) / alpha).min(1.);
            let encoded = if linear <= 0.0031308 {
                12.92 * linear
            } else {
                1.055 * linear.powf(1. / 2.4) - 0.055
            };
            *value = (255. * encoded).round() as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        FrameRate,
        graphics::{AnimatedScalar, ScalarKey, Timing},
        render::ncf::testing,
    };
    use nothing_picture::{Alpha, Format};
    use std::sync::Arc;

    fn decoded(size: [u32; 2], pixels: impl IntoIterator<Item = [u8; 4]>, alpha: Alpha) -> Pixels {
        let bytes = Arc::new(pixels.into_iter().flatten().collect());
        Pixels::new(size, Format::Color(alpha), bytes).unwrap()
    }

    #[test]
    fn a_movie_with_alpha_lies_over_black() -> Result<()> {
        let gpu = Gpu::new()?;
        let pixels = [[250, 128, 7, 0], [255, 0, 0, 128], [0, 0, 255, 255]];
        let movie = decoded([3, 1], pixels, Alpha::Straight);
        let inputs = FrameInputs::only([3, 1], PrimaryPicture::Decoded(&movie));
        let (picture, _) = gpu.compose(&inputs, &mut PaintCache::default())?;
        let expected = [[0, 0, 0, 255], [188, 0, 0, 255], [0, 0, 255, 255]];
        assert!(
            picture
                .iter()
                .zip(expected.as_flattened())
                .all(|(a, b)| a.abs_diff(*b) <= 1),
            "{picture:?}"
        );
        Ok(())
    }

    /// Everything here is as high as the picture, so a row says it all.
    #[test]
    fn a_shots_camera_moves_its_movie_and_its_scene_and_nothing_above() -> Result<()> {
        const RED: [u8; 4] = [255, 0, 0, 255];
        const BLUE: [u8; 4] = [0, 0, 255, 255];
        let gpu = Gpu::new()?;
        let columns = |x: u32| if x % 8 < 4 { RED } else { BLUE };
        let movie = decoded([8, 4], (0..8 * 4).map(columns), Alpha::Opaque);
        let movie = PrimaryPicture::Decoded(&movie);
        let bar = |x: u32, color: &str| -> Result<SceneLayer> {
            let scene = testing::source(&format!(
                r#"<scene width="8" height="4"><shape><path d="M{x} 0h2v4h-2Z"/><fill><paint><solid color="{color}"/></paint></fill></shape></scene>"#
            ))?;
            Ok(Arc::new(scene).layer(FrameRate(24, 1)))
        };
        let green = Graphic::Scene(bar(4, "#00FF00FF")?);
        let white = bar(0, "#FFFFFFFF")?;
        let still = |value: f32| value.try_into().map(AnimatedScalar::Value);
        let camera = |center_x, zoom| -> Result<Camera> {
            Ok(Camera::Orthographic {
                id: "view".into(),
                center_x: Some(center_x),
                center_y: Some(still(2.)?),
                zoom: Some(still(zoom)?),
                roll: None,
            })
        };
        // A pixel to the right with each frame.
        let mut keys = vec![];
        for (frame, value) in [(0, 4.), (4, 8.)] {
            let (value, ease) = (f32::try_into(value)?, Timing::Linear);
            keys.push(ScalarKey { frame, value, ease });
        }
        let pan = camera(AnimatedScalar::Keys(keys), 1.)?;
        let row = |primary, camera, clock, raster: RasterTarget| -> Result<String> {
            let inputs = FrameInputs {
                graphic: Some(&green),
                clock,
                camera: Some(camera),
                overlays: vec![(&white, 0)],
                raster,
                ..FrameInputs::only([8, 4], primary)
            };
            let (picture, _) = gpu.compose(&inputs, &mut PaintCache::default())?;
            let [width, height] = raster.size.map(|side| side as usize);
            let row = &picture.as_chunks::<4>().0[height / 2 * width..][..width];
            Ok(row
                .iter()
                .map(|pixel| match pixel {
                    &RED => 'R',
                    &BLUE => 'B',
                    [0, 255, 0, 255] => 'G',
                    [255, 255, 255, 255] => 'W',
                    [0, 0, 0, 255] => '.',
                    [90, 90, 90, 255] => 'o',
                    _ => '?',
                })
                .collect())
        };
        let native = RasterTarget::native([8, 4]);
        assert_eq!(row(movie, &pan, 0, native)?, "WWRRGGBB");
        assert_eq!(row(movie, &pan, 1, native)?, "WWRGGBB.");
        assert_eq!(row(movie, &pan, 2, native)?, "WWGGBB..");
        let half = RasterTarget::for_extent([8, 4], [4, 2]);
        assert_eq!(row(movie, &pan, 2, half)?, "WGB.");

        // A background is everywhere, so it has no place that could move.
        let gray = PrimaryPicture::Background([90; 3]);
        assert_eq!(row(gray, &pan, 2, native)?, "WWGGoooo");

        // Twice as large around the middle. Colors mix where they meet.
        let close = row(movie, &camera(still(4.)?, 2.)?, 0, native)?;
        assert_eq!([&close[..3], &close[5..7]], ["WWR", "GG"], "{close}");
        Ok(())
    }

    /// Without a camera only the corner of a larger scene is painted. That must
    /// not be all that a camera finds later.
    #[test]
    fn a_camera_finds_what_the_film_has_no_room_for() -> Result<()> {
        const GREEN: [u8; 4] = [0, 255, 0, 255];
        const RED: [u8; 4] = [255, 0, 0, 255];
        let gpu = Gpu::new()?;
        let scene = testing::source(
            r##"<scene width="16" height="8" background="#00FF00FF"><shape><path d="M8 0h8v8h-8Z"/>
<fill><paint><solid color="#FF0000FF"/></paint></fill></shape></scene>"##,
        )?;
        let wide = Graphic::Scene(Arc::new(scene).layer(FrameRate(24, 1)));
        let still = |value: f32| value.try_into().map(AnimatedScalar::Value);
        let aside = Camera::Orthographic {
            id: "aside".into(),
            center_x: Some(still(12.)?),
            center_y: Some(still(6.)?),
            zoom: None,
            roll: None,
        };
        for size in [[8, 4], [4, 2], [20, 10]] {
            let shown = |camera, color: [u8; 4], hits| -> Result<()> {
                let inputs = FrameInputs {
                    graphic: Some(&wide),
                    camera,
                    raster: RasterTarget::for_extent([8, 4], size),
                    ..FrameInputs::only([8, 4], PrimaryPicture::Background([0; 3]))
                };
                let (picture, stats) = gpu.compose(&inputs, &mut PaintCache::default())?;
                let pixels = picture.as_chunks::<4>().0;
                assert!(pixels.iter().all(|pixel| *pixel == color), "{pixels:?}");
                assert_eq!(stats.ncf_hits, hits, "{size:?}");
                Ok(())
            };
            shown(None, GREEN, 0)?;
            shown(None, GREEN, 1)?;
            shown(Some(&aside), RED, 0)?;
            // Now there is all of it.
            shown(None, GREEN, 1)?;
        }
        Ok(())
    }

    #[test]
    fn a_background_has_every_color_that_a_byte_can_say() -> Result<()> {
        let gpu = Gpu::new()?;
        for value in 0..=255 {
            let color = [value, 255 - value, value / 2];
            let inputs = FrameInputs::only([1, 1], PrimaryPicture::Background(color));
            let (picture, _) = gpu.compose(&inputs, &mut PaintCache::default())?;
            assert_eq!(picture, [color[0], color[1], color[2], 255]);
        }
        Ok(())
    }

    #[test]
    fn an_open_shutter_takes_scenes_on_their_own_clocks_over_a_background() -> Result<()> {
        let gpu = Gpu::new()?;
        // A layer that fills the picture between two columns for one frame.
        let flash = |frame: u32, [left, right]: [u32; 2], color: &str| -> Result<SceneLayer> {
            let scene = testing::source(&format!(
                r#"<scene width="31" height="19" frame-rate="24">
<sequence begin="{frame}f" dur="1f" source-start="0s"><shape><path d="M{left} 0H{right}V19H{left}Z"/>
<fill><paint><solid color="{color}"/></paint></fill></shape></sequence></scene>"#
            ))?;
            Ok(Arc::new(scene).layer(FrameRate(24, 1)))
        };
        let shot = Graphic::Scene(flash(1, [0, 20], "#FA035AFF")?);
        let above = flash(8, [10, 25], "#0FBE2DFF")?;
        let draw = |frame: u32, exposure| -> Result<Vec<u8>> {
            let inputs = FrameInputs {
                graphic: Some(&shot),
                clock: frame - 7,
                overlays: vec![(&above, frame)],
                exposure,
                ..FrameInputs::only([31, 19], PrimaryPicture::Background([30, 95, 170]))
            };
            Ok(gpu.compose(&inputs, &mut PaintCache::default())?.0)
        };
        let open = Exposure {
            samples: 4,
            angle_degrees: 180,
        };
        let picture = draw(8, Some(open))?;
        let pixel = |x: usize| &picture[x * 4..x * 4 + 4];
        assert_eq!(pixel(2), [250, 3, 90, 255]);
        assert_eq!(pixel(15), [15, 190, 45, 255]);
        assert_eq!(pixel(28), [30, 95, 170, 255]);
        let before = draw(7, None)?;
        assert!(
            before
                .chunks_exact(4)
                .all(|pixel| pixel == [30, 95, 170, 255])
        );
        Ok(())
    }

    #[test]
    fn a_frame_that_never_started_is_not_waited_for() -> Result<()> {
        let colors = decoded([2, 2], [[0, 0, 0, 255]; 4], Alpha::Opaque);
        let stored = Arc::new(vec![16, 16, 16, 16, 128, 128]);
        let video = Pixels::new([2, 2], Format::Video, stored).unwrap();
        for movie in [colors, video] {
            let gpu = Gpu::new()?;
            let inputs = FrameInputs::only([2, 2], PrimaryPicture::Decoded(&movie));
            gpu.compose(&inputs, &mut PaintCache::default())?;
            gpu.device.destroy();
            let error = gpu.compose(&inputs, &mut PaintCache::default()).err();
            let error = error.context("a frame came out")?.to_string();
            assert!(error.ends_with("it didn't start with its work"), "{error}");
        }
        Ok(())
    }
}
