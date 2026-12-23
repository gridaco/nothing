use super::{
    Element, attach, backdrop,
    bounds::{drawable_bounds, drawable_bounds_for},
    child,
    draw::draw_children,
    elements, geometry, is_drawable,
    moment::{DrawableScope, Moment},
    place::transform,
    view_rect,
};
use crate::MAX_SURFACE_DIMENSION;
use anyhow::{Context, Result, anyhow, ensure};
use nothing_format::ncf::UnqualifiedAttributes;
use nothing_format::ncf::perspective::{self, Camera, Plane, PlanePose, Texture, rotation_axes};
use skia_safe::{
    AlphaType, Canvas, ClipOp, ColorSpace, ColorType, Data, FilterMode, ImageInfo, M44, Matrix,
    OwnedCanvas, Paint, Rect, images,
};
use std::{collections::HashSet, rc::Rc};

type Point = [f64; 3];

pub(super) fn draw(canvas: &Canvas, ctx: &Moment<'_>, root: Element<'_, '_>) -> Result<()> {
    let camera = ctx
        .sample
        .perspective_camera(root, ctx.viewport)
        .with_context(|| ctx.error(root, "sample perspective camera"))?
        .ok_or_else(|| ctx.error(root, "native spatial scenes require a perspective camera"))?;
    let transform = canvas.local_to_device_as_3x3();
    let device_scale =
        [(1., 0.), (0., 1.)].map(|axis| f64::from(transform.map_vector(axis).length()));
    ensure!(
        device_scale.iter().all(|&scale| scale.is_finite()),
        "{}",
        ctx.error(root, "nonfinite spatial output scale")
    );
    let size = std::array::from_fn(|axis| {
        (ctx.viewport[axis] * device_scale[axis])
            .ceil()
            .clamp(1., f64::from(MAX_SURFACE_DIMENSION)) as usize
    });
    let output_scale = (size[0] as f64 / ctx.viewport[0]).max(size[1] as f64 / ctx.viewport[1]);
    let lens_scale = ctx.viewport[0] * camera.focal_length_mm / camera.sensor_width_mm;
    let density_at = |depth: f64| output_scale * lens_scale / depth.max(camera.clip_near);
    let volume = ViewVolume::new(&camera, ctx.viewport, lens_scale)
        .with_context(|| ctx.error(root, "bound perspective rays"))?;
    let host = attach::Host::plane();
    let plane_ctx = ctx.with_host(&host);
    let mut artwork = Vec::new();
    for node in elements(root).filter(|node| node.has_tag_name("plane")) {
        if let Some(plane) = prepare_plane(&plane_ctx, node, &volume, density_at)? {
            artwork.push(plane);
        }
    }
    let bg = ctx.color(root, "background")?;
    let background = [bg.red, bg.green, bg.blue, 1.]
        .map(|part| part * bg.alpha)
        .map(|component| (component * 255.).round() as u8);
    #[cfg(feature = "skia-gpu")]
    if let [plane] = artwork.as_slice()
        && let Some(image) = plane.graphite_image(canvas, &plane_ctx)?
        && super::spatial_gpu::draw_image(
            canvas,
            &camera,
            ctx.viewport,
            super::spatial_gpu::PlaneImage {
                pose: plane.pose,
                origin: plane.origin,
                pixels_per_unit: plane.pixels_per_unit,
                image: &image,
            },
            background,
        )?
    {
        return Ok(());
    }
    // Keep CPU path antialiasing, blending and ray resolution for multiple
    // planes. Only large stretch masks need the GPU, on a separate budget.
    #[cfg(feature = "skia-gpu")]
    let raster_batch = plane_ctx
        .brushes
        .filter(|_| artwork.len() > 1 && canvas.recorder().is_some())
        .map(super::BrushBatch::for_raster_planes);
    #[cfg(feature = "skia-gpu")]
    let plane_ctx = Moment {
        brushes: raster_batch.as_ref().or(plane_ctx.brushes),
        ..plane_ctx
    };
    let planes = artwork
        .iter()
        .map(|plane| plane.raster(&plane_ctx))
        .collect::<Result<Vec<_>>>()?;
    let rgba = perspective::render(&camera, ctx.viewport, size, &planes, background)
        .map_err(|error| anyhow!(error))
        .with_context(|| ctx.error(root, "render perspective scene"))?;
    let info = ImageInfo::new(
        (size[0] as i32, size[1] as i32),
        ColorType::RGBA8888,
        AlphaType::Premul,
        ColorSpace::new_srgb(),
    );
    let image = images::raster_from_data(&info, Data::new_copy(&rgba), info.min_row_bytes())
        .context("create spatial scene image")?;
    canvas.draw_image_rect_with_sampling_options(
        image,
        None,
        view_rect(ctx.viewport)?,
        FilterMode::Linear,
        &Paint::default(),
    );
    Ok(())
}

struct PlaneBounds {
    min: [f64; 2],
    max: [f64; 2],
    nearest: f64,
}

const TEXTURE_EXTENT_LIMIT: f64 = (MAX_SURFACE_DIMENSION - 3) as f64;

impl PlaneBounds {
    fn max_extent(&self) -> f64 {
        (self.max[0] - self.min[0]).max(self.max[1] - self.min[1])
    }

    fn restrict_to_ink(&mut self, ink: skia_safe::Rect, pose: PlanePose, volume: &ViewVolume) {
        let low = [f64::from(ink.left), f64::from(ink.top)];
        let high = [f64::from(ink.right), f64::from(ink.bottom)];
        let min = std::array::from_fn(|axis| self.min[axis].max(low[axis]));
        let max = std::array::from_fn(|axis| self.max[axis].min(high[axis]));
        if (0..2).any(|axis| min[axis] >= max[axis]) {
            return;
        }
        self.min = min;
        self.max = max;
        let [u, v, _] = rotation_axes(pose.rotation);
        let slopes = [u, v].map(|axis| -dot(axis, volume.back));
        let depth = -dot(subtract(pose.translation, volume.eye), volume.back);
        let nearest = depth
            + (0..2)
                .map(|axis| (slopes[axis] * min[axis]).min(slopes[axis] * max[axis]))
                .sum::<f64>();
        self.nearest = self.nearest.max(nearest);
    }
}

fn prepare_plane<'a, 'input>(
    ctx: &Moment<'_>,
    node: Element<'a, 'input>,
    volume: &ViewVolume,
    density_at: impl Fn(f64) -> f64,
) -> Result<Option<PlaneArtwork<'a, 'input>>> {
    let pose = ctx
        .sample
        .plane_pose(node)
        .with_context(|| ctx.error(node, "sample plane pose"))?;
    let Some(mut bounds) = volume
        .plane_bounds(pose)
        .with_context(|| ctx.error(node, "bound plane artwork"))?
    else {
        return Ok(None);
    };

    let mut has_text = false;
    let mut has_mask = false;
    let finite = !node
        .descendants()
        .any(|child| match child.tag_name().name() {
            "filter" | "backdrop-filter" | "box-shadow" => true,
            "sequence" => child.has_unqualified_attribute("href"),
            "text" => {
                has_text = true;
                false
            }
            "mask" => {
                has_mask = true;
                false
            }
            _ => false,
        });
    // Out to the horizon, a capped texture would go to empty ground. Spend it on the ink.
    if finite && bounds.max_extent() * density_at(bounds.nearest) * 1.25 > TEXTURE_EXTENT_LIMIT {
        let ink = if has_text {
            // Glyphs can overhang their line's box, so measure what they paint.
            // The paint walk reports any error.
            crate::render_policy::without_recording(|| {
                drawable_bounds_for(ctx, node, Some(M44::new_identity()))
            })
            .unwrap_or_default()
        } else {
            drawable_bounds(ctx, node).with_context(|| ctx.error(node, "measure plane artwork"))?
        };
        if let Some(ink) = ink {
            bounds.restrict_to_ink(ink, pose, volume);
        }
    }
    let density = density_at(bounds.nearest);
    let mut plane = PlaneArtwork::new(ctx, node, pose, bounds, density)
        .with_context(|| ctx.error(node, "prepare plane artwork"))?;
    if finite && !has_mask {
        // The paint walk owns diagnostics and reports errors if bounds are unavailable.
        let ink = crate::render_policy::without_recording(|| {
            drawable_bounds_for(ctx, node, Some(M44::from(&plane.to_device)))
        });
        if let Ok(ink) = ink {
            plane.trim_to_ink(ink);
        }
    }
    // Keep empty ink planes in the list so culling cannot select another painter.
    Ok(Some(plane))
}

struct PlaneArtwork<'a, 'input> {
    node: Element<'a, 'input>,
    pose: PlanePose,
    origin: [f64; 2],
    pixels_per_unit: f64,
    size: [u32; 2],
    to_device: Matrix,
}

impl<'a, 'input> PlaneArtwork<'a, 'input> {
    fn new(
        ctx: &Moment<'_>,
        node: Element<'a, 'input>,
        pose: PlanePose,
        mut bounds: PlaneBounds,
        density: f64,
    ) -> Result<Self> {
        // Backdrop blur on a plane reads earlier plane paint beyond the viewport.
        if has_backdrop(node) {
            let padding = backdrop_padding(ctx, node, &Matrix::new_identity())?;
            bounds.min = std::array::from_fn(|axis| bounds.min[axis] - padding[axis]);
            bounds.max = std::array::from_fn(|axis| bounds.max[axis] + padding[axis]);
        }
        // Leave one texel at each side for interpolation at the frustum edges.
        let pixels_per_unit = (density * 1.25).min(TEXTURE_EXTENT_LIMIT / bounds.max_extent());
        let scale = super::finite_scalar(pixels_per_unit)?;
        ensure!(scale > 0., "invalid local plane scale");
        // Keep a stable texel lattice as the camera pans over this plane.
        let origin = bounds
            .min
            .map(|n| ((n * pixels_per_unit).floor() - 1.) / pixels_per_unit);
        let size = std::array::from_fn(|axis| {
            (((bounds.max[axis] - origin[axis]) * pixels_per_unit).ceil() as u32 + 1)
                .min(MAX_SURFACE_DIMENSION)
        });
        let offset = origin.map(|n| (-n * pixels_per_unit) as f32);
        ensure!(
            offset.iter().all(|n| n.is_finite()),
            "invalid local plane transform"
        );
        Ok(Self {
            node,
            pose,
            origin,
            pixels_per_unit,
            size,
            to_device: Matrix::scale_translate((scale, scale), (offset[0], offset[1])),
        })
    }

    fn trim_to_ink(&mut self, ink: Option<Rect>) {
        let texture = Rect::from_wh(self.size[0] as f32, self.size[1] as f32);
        // Leave room for antialiasing and adjacent bilinear taps. Keep the original
        // top-left texel so rebasing cannot change how nested float transforms cancel.
        self.size = ink
            .map(|ink| ink.with_outset((2., 2.)))
            .filter(|ink| ink.intersects(texture))
            .map_or([0; 2], |ink| {
                [
                    (ink.right.ceil() as u32).min(self.size[0]),
                    (ink.bottom.ceil() as u32).min(self.size[1]),
                ]
            });
    }

    fn paint(&self, canvas: &Canvas, ctx: &Moment<'_>) -> Result<()> {
        if self.size == [0; 2] {
            // Still evaluate sampled paints and text diagnostics for offscreen ink.
            canvas.clip_rect(Rect::default(), ClipOp::Intersect, false);
        }
        canvas.concat(&self.to_device);
        draw_children(canvas, ctx, self.node).with_context(|| ctx.error(self.node, "paint plane"))
    }

    fn raster(&self, ctx: &Moment<'_>) -> Result<Plane> {
        let rgba = if self.size == [0; 2] {
            self.paint(&OwnedCanvas::default(), ctx)?;
            Vec::new()
        } else {
            super::super::path::rasterize_in(
                self.size,
                [0; 2],
                Some(ColorSpace::new_srgb()),
                |canvas| self.paint(canvas, ctx),
            )?
            .rgba
        };
        Ok(Plane {
            pose: self.pose,
            texture: Texture {
                origin: self.origin,
                pixels_per_unit: self.pixels_per_unit,
                width: self.size[0] as usize,
                height: self.size[1] as usize,
                rgba,
            },
        })
    }

    #[cfg(feature = "skia-gpu")]
    fn graphite_image(
        &self,
        destination: &Canvas,
        ctx: &Moment<'_>,
    ) -> Result<Option<skia_safe::Image>> {
        if destination.recorder().is_none() {
            return Ok(None);
        }
        // A culled single plane keeps using the aperture shader with transparent input.
        let size = self.size.map(|side| side.max(1) as i32);
        let info = ImageInfo::new(
            (size[0], size[1]),
            ColorType::RGBA8888,
            AlphaType::Premul,
            ColorSpace::new_srgb(),
        );
        let Some(mut surface) = destination.new_surface(&info, None) else {
            return Ok(None);
        };
        let canvas = surface.canvas();
        canvas.clear(skia_safe::Color::TRANSPARENT);
        self.paint(canvas, ctx)?;
        // Freeze the plane on the same recorder before the aperture draw samples it.
        Ok(skia_safe::gpu::graphite::surfaces::as_image(&surface))
    }
}

fn has_backdrop(node: Element<'_, '_>) -> bool {
    node.descendants()
        .any(|descendant| descendant.has_tag_name("backdrop-filter"))
}

fn backdrop_padding(
    ctx: &Moment<'_>,
    parent: Element<'_, '_>,
    matrix: &Matrix,
) -> Result<[f64; 2]> {
    // Mark the relevant branches once. Scanning every nested group's
    // descendants again would turn a long chain into quadratic work.
    let mut affected = HashSet::new();
    for filter in parent
        .descendants()
        .filter(|n| n.has_tag_name("backdrop-filter"))
    {
        for ancestor in filter.ancestors().skip(1) {
            if ancestor == parent || !affected.insert(ancestor.id()) {
                break;
            }
        }
    }
    let relevant = |n: &Element<'_, '_>| is_drawable(*n) && affected.contains(&n.id());
    let mut parents: Vec<(_, _, _, [f64; 2])> = Vec::new();
    let mut children = elements(parent).filter(relevant).peekable();
    let mut scope = DrawableScope::default();
    let mut matrix = *matrix;
    let mut padding = [0.; 2];
    loop {
        let Some(node) = children.next() else {
            let Some((siblings, outer, transform, mut sum)) = parents.pop() else {
                return Ok(padding);
            };
            for axis in 0..2 {
                sum[axis] += padding[axis];
            }
            (children, scope, matrix, padding) = (siblings, outer, transform, sum);
            continue;
        };
        let ctx = &scope.context(ctx);
        let time = if node.has_tag_name("sequence") {
            let Some(time) = ctx.placement_time(node)? else {
                continue;
            };
            Some(time)
        } else {
            None
        };
        let Some(local) = transform(ctx, node)? else {
            continue;
        };
        if ctx.scalar(node, "opacity", 1.)? == 0. {
            continue;
        }
        let world = Matrix::concat(&matrix, &local);
        if let Some(adjustment) = child(node, "backdrop-filter") {
            let support = f64::from(backdrop::SUPPORT_SIGMAS * backdrop::sigma(ctx, adjustment)?);
            let [x, y] = [(1., 0.), (0., 1.)].map(|axis| world.map_vector(axis));
            // Earlier backdrop passes can contribute to each later pass.
            padding[0] += support * (f64::from(x.x.abs()) + f64::from(y.x.abs()));
            padding[1] += support * (f64::from(x.y.abs()) + f64::from(y.y.abs()));
        }
        let mut nested = elements(node).filter(relevant).peekable();
        if nested.peek().is_none() {
            continue;
        }
        let mut inner = scope.clone();
        if node.has_tag_name("shape") {
            let shape = geometry::resolve(ctx, geometry::element(node)?, true)?;
            inner.host = Some(Rc::new(attach::Host::shape(&shape)));
        }
        if let Some(time) = time {
            inner.time = Some(Rc::new(time));
        }
        parents.push((children, scope, matrix, padding));
        (children, scope, matrix, padding) = (nested, inner, world, [0.; 2]);
    }
}

struct ViewVolume {
    // Vertices are camera-relative world coordinates to retain local precision.
    corners: [Point; 8],
    eye: Point,
    back: Point,
}

impl ViewVolume {
    fn new(camera: &Camera, viewport: [f64; 2], lens_scale: f64) -> Result<Self> {
        let axes = rotation_axes(camera.rotation);
        let radius = camera.aperture_radius();
        let corners = std::array::from_fn(|i| {
            let depth = if i & 4 == 0 {
                camera.clip_near
            } else {
                camera.clip_far
            };
            // The disk fits inside a square. Joining expanded near and far
            // corners also encloses the narrower section at the focus depth.
            let shift = if radius == 0. {
                0.
            } else {
                radius * (1. - depth / camera.focus_distance).abs()
            };
            let x = depth * viewport[0] / (2. * lens_scale) + shift;
            let y = depth * viewport[1] / (2. * lens_scale) + shift;
            let x = if i & 1 == 0 { -x } else { x };
            let y = if i & 2 == 0 { -y } else { y };
            std::array::from_fn(|axis| {
                x * axes[0][axis] + y * axes[1][axis] - depth * axes[2][axis]
            })
        });
        ensure!(
            corners
                .iter()
                .flatten()
                .all(|coordinate| coordinate.is_finite()),
            "view volume exceeds native coordinates"
        );
        Ok(Self {
            corners,
            eye: camera.position,
            back: axes[2],
        })
    }

    fn plane_bounds(&self, pose: PlanePose) -> Result<Option<PlaneBounds>> {
        let axes = rotation_axes(pose.rotation);
        let center = subtract(pose.translation, self.eye);
        let distances = self
            .corners
            .map(|corner| dot(subtract(corner, center), axes[2]));
        ensure!(
            distances.iter().all(|distance| distance.is_finite()),
            "plane exceeds native coordinates"
        );
        let mut bounds = PlaneBounds {
            min: [f64::INFINITY; 2],
            max: [f64::NEG_INFINITY; 2],
            nearest: f64::INFINITY,
        };
        for (i, start) in self.corners.into_iter().enumerate() {
            for mask in [1, 2, 4] {
                let j = i | mask;
                let [a, b] = [distances[i], distances[j]];
                if i == j || (a != 0. && a.is_sign_positive() == b.is_sign_positive() && b != 0.) {
                    continue;
                }
                let t = if a == 0. { 0. } else { a / (a - b) };
                let end = self.corners[j];
                let hit = std::array::from_fn(|axis| start[axis] + t * (end[axis] - start[axis]));
                let offset = subtract(hit, center);
                bounds.nearest = bounds.nearest.min(-dot(hit, self.back));
                for (axis, basis) in axes[..2].iter().enumerate() {
                    let coordinate = dot(offset, *basis);
                    bounds.min[axis] = bounds.min[axis].min(coordinate);
                    bounds.max[axis] = bounds.max[axis].max(coordinate);
                }
                // If the whole edge is on the plane, its other endpoint is
                // also encountered by one of the other two edges.
            }
        }
        Ok((0..2)
            .all(|axis| bounds.min[axis] < bounds.max[axis])
            .then_some(bounds))
    }
}

fn subtract(a: Point, b: Point) -> Point {
    std::array::from_fn(|axis| a[axis] - b[axis])
}

fn dot(a: Point, b: Point) -> f64 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::media::VideoReader;
    use crate::render::ncf::testing::*;
    use crate::render::ncf::{ArtworkPatch, Scene};
    use crate::{graphics::SampleTime, project::FrameRate};
    use nothing_format::{
        fonts::FontBindings,
        ncf::{NcfDocument, Sample, frame_time},
    };
    use std::{cell::RefCell, sync::Arc};

    #[cfg(all(target_os = "macos", target_arch = "aarch64", feature = "skia-gpu"))]
    #[test]
    fn large_plane_mask_preserves_every_projected_pixel() -> Result<()> {
        use crate::render::skia::mark::PLANE_MASKS;
        use crate::{RenderBackend, RenderPainter};

        // The transformed stripe crosses the plane edges. The small foreground
        // stroke overlaps it but stays below the compute threshold.
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../ncf/conformance/brush-strokes/tonal/planes.nothing");
        let xml = r##"<scene width="832" height="640" camera="view">
            <camera id="view" projection="perspective" position-x="0" position-y="0"
                    position-z="0" focal-length-mm="36" sensor-width-mm="36"/>
            <plane translate-z="-832">
              <shape translate-x="2.25" rotate="6">
                <line x1="-540" y1="-300" x2="540" y2="300"/>
                <stroke stroke-width="112"><brush type="stretch" href="./assets/steps.png"/>
                  <paint><solid color="#FF0000C0"/></paint></stroke>
              </shape>
            </plane>
            <plane translate-z="-416">
              <shape><line x1="-60" y1="0" x2="60" y2="0"/>
                <stroke stroke-width="16"><brush type="stretch" href="./assets/even.png"/>
                  <paint><solid color="#0000FFFF"/></paint></stroke>
              </shape>
            </plane>
        </scene>"##;
        let scene = super::super::Scene::prepare(
            Arc::new(NcfDocument::parse(path, xml.to_owned())?),
            Arc::default(),
            &mut |_| unreachable!(),
            &mut |_| {},
        )?;
        let mut gpu =
            crate::render::gpu::Gpu::new_for_backend(RenderBackend::Metal, RenderPainter::Gpu)?;
        let mut render = |compute: bool| -> Result<Vec<u8>> {
            let reader = RefCell::default();
            let (size, draw) = scene.frame_drawing(
                [832, 640].into(),
                SampleTime::at(0, None, 0),
                FrameRate(24, 1),
                true,
                &reader,
                0..usize::MAX,
                None,
            )?;
            PLANE_MASKS.set(0);
            let (texture, _) = gpu
                .skia_for_test()
                .paint_srgb(size, [0; 2], |canvas, batch| {
                    draw(canvas, compute.then_some(batch))
                })?;
            assert_eq!(PLANE_MASKS.get(), usize::from(compute));
            gpu.read_texture(&texture)
        };
        let reference = render(false)?;
        let actual = render(true)?;
        let center = (320 * 832 + 416) * 4;
        assert!(reference[center] > 0 && reference[center + 2] > 0);
        assert_eq!(actual.len(), reference.len());
        assert_eq!(
            actual.iter().zip(&reference).position(|(a, b)| a != b),
            None
        );
        Ok(())
    }

    #[test]
    fn perspective_plane_rasters_follow_finite_ink() -> Result<()> {
        let folder = tempfile::tempdir()?;
        std::fs::write(
            folder.path().join("arithmetic.ttf"),
            include_bytes!("../../../../../ncf/conformance/attached-drawables/arithmetic.ttf"),
        )?;
        std::fs::write(
            folder.path().join("ncf-fonts.json"),
            r#"[{"family":"NCF Arithmetic","weight":400,"path":"arithmetic.ttf"}]"#,
        )?;
        let document = NcfDocument::parse(
            folder.path().join("bounds.nothing"),
            r##"<scene width="256" height="144" frame-rate="24" camera="view" background="#202830FF">
                <camera id="view" projection="perspective" position-x="0" position-y="0"
                        position-z="0" focal-length-mm="36" sensor-width-mm="36" clip-near="4">
                    <animate attributeName="position-x" fill="freeze">
                        <key frame="0" value="0" ease="linear"/>
                        <key frame="1" value="512"/>
                    </animate>
                </camera>
                <plane translate-z="-256" rotate-y="80">
                    <shape translate-y="-15">
                        <rect width="32" height="12"/>
                        <fill><paint><solid color="#FF0000FF"/></paint></fill>
                    </shape>
                    <shape>
                        <text x="0" y="24" font-size="20" line-height="2"
                              font-family="NCF Arithmetic">A</text>
                        <fill><paint><solid color="#00FF00FF"/></paint></fill>
                    </shape>
                </plane>
                <plane translate-z="-128">
                    <shape>
                        <rect width="6" height="6"/>
                        <fill><paint><solid color="#0000FFFF"/></paint></fill>
                    </shape>
                    <shape>
                        <text x="20" y="4" font-size="8" line-height="1"
                              font-family="NCF Arithmetic">A</text>
                        <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
                    </shape>
                </plane>
            </scene>"##
                .into(),
        )?;
        let scene = super::super::Scene::prepare(
            Arc::new(document),
            Arc::new(FontBindings::load(folder.path(), &mut |_| {})?),
            &mut |_| unreachable!(),
            &mut |_| {},
        )?;
        let xml = scene.file.doc.xml();
        let root = xml.root_element();
        let viewport = [256., 144.];
        let host = attach::Host::plane();
        for frame in [0, 1] {
            let time = frame_time(frame, 24, 1);
            let ctx = Moment {
                skia: &crate::render::skia::Kept::default(),
                to_pixels: &M44::new_identity(),
                brushes: None,
                layers: Default::default(),
                file: &scene.file,
                fonts: &scene.fonts,
                sample: Sample {
                    time: Some(&time),
                    rate: scene.file.rate.as_ref(),
                },
                viewport,
                host: &host,
                reader: None,
                rig: None,
                inputs: &[],
                pose: None,
            };
            let camera = ctx
                .sample
                .perspective_camera(root, viewport)?
                .context("fixture camera is missing")?;
            let lens_scale = viewport[0] * camera.focal_length_mm / camera.sensor_width_mm;
            let volume = ViewVolume::new(&camera, viewport, lens_scale)?;
            for output_scale in [1., 0.5] {
                let density_at =
                    |depth: f64| output_scale * lens_scale / depth.max(camera.clip_near);
                for (index, plane) in elements(root)
                    .filter(|node| node.has_tag_name("plane"))
                    .enumerate()
                {
                    let infinite = volume
                        .plane_bounds(ctx.sample.plane_pose(plane)?)?
                        .context("fixture infinite plane misses the view")?;
                    assert_eq!(
                        infinite.max_extent() * density_at(infinite.nearest) * 1.25
                            > TEXTURE_EXTENT_LIMIT,
                        index == 0,
                    );
                    let artwork = prepare_plane(&ctx, plane, &volume, density_at)?
                        .context("fixture plane should retain its render path")?;
                    if frame == 0 {
                        let density = density_at(infinite.nearest);
                        let full = PlaneArtwork::new(&ctx, plane, artwork.pose, infinite, density)?;
                        if index == 0 {
                            // The whole view would leave these marks a few coarse texels.
                            assert!(artwork.pixels_per_unit > 8. * full.pixels_per_unit);
                            let Texture {
                                width,
                                height,
                                rgba,
                                ..
                            } = artwork.raster(&ctx)?.texture;
                            let ink = |x: usize, y: usize| rgba[4 * (y * width + x) + 3] != 0;
                            assert!((0..height).any(|y| (0..width).any(|x| ink(x, y))));
                            // The glyph stands well above and below its two-unit line.
                            assert!((0..width).all(|x| !ink(x, 0) && !ink(x, height - 1)));
                            assert!((0..height).all(|y| !ink(0, y) && !ink(width - 1, y)));
                            continue;
                        }
                        assert_eq!(artwork.pixels_per_unit, full.pixels_per_unit);
                        assert_eq!(artwork.origin, full.origin);
                        assert_eq!(artwork.to_device, full.to_device);
                        assert!(
                            (0..2).all(|i| (1..=full.size[i]).contains(&artwork.size[i]))
                                && artwork.size != full.size,
                            "plane {index} at {output_scale}: {:?} from {:?}",
                            artwork.size,
                            full.size,
                        );
                        let full = full.raster(&ctx)?.texture;
                        let trimmed = artwork.raster(&ctx)?.texture;
                        let mut kept = trimmed.rgba.chunks_exact(trimmed.width * 4);
                        for row in full.rgba.chunks_exact(full.width * 4) {
                            let kept = kept.next().unwrap_or_default();
                            assert_eq!(&row[..kept.len()], kept);
                            assert!(row[kept.len()..].iter().all(|&byte| byte == 0));
                        }
                    } else {
                        assert_eq!(artwork.size, [0, 0], "plane {index} at {output_scale}");
                    }
                }
            }
        }

        let render = |frame| {
            scene.paint_frame(
                [256, 144],
                SampleTime::at(frame, None, 0),
                FrameRate(24, 1),
                true,
                &RefCell::default(),
                None,
            )
        };
        let opening = render(0)?;
        let pixel = |x: usize, y: usize| {
            let start = 4 * (y * 256 + x);
            &opening.rgba[start..start + 4]
        };
        // At 80 degrees both marks still cover whole pixels in their own color.
        assert_eq!(pixel(128, 57), [255, 0, 0, 255]);
        assert_eq!(pixel(128, 90), [0, 255, 0, 255]);
        assert_eq!(pixel(128, 72), [0, 0, 255, 255]);
        assert!(
            render(1)?
                .rgba
                .chunks_exact(4)
                .all(|pixel| pixel == [32, 40, 48, 255])
        );
        Ok(())
    }

    #[test]
    fn cancelling_group_translations_preserve_small_plane_marks() -> Result<()> {
        let render = |content: &str| {
            let document = NcfDocument::parse(
                "plane-bounds.nothing",
                format!(
                    r#"<scene width="88" height="88" camera="view">
                        <camera id="view" projection="perspective" position-x="0" position-y="0"
                                position-z="0" focal-length-mm="36" sensor-width-mm="36"/>
                        <plane translate-z="-88">{content}</plane>
                    </scene>"#
                ),
            )?;
            super::super::Scene::prepare(
                Arc::new(document),
                Arc::default(),
                &mut |_| unreachable!(),
                &mut |_| {},
            )?
            .paint_frame(
                [88, 88],
                SampleTime::at(0, None, 0),
                FrameRate(24, 1),
                true,
                &RefCell::default(),
                None,
            )
        };
        for (name, rect) in [
            ("collapsed", r#"<rect width="2" height="20"/>"#),
            (
                "rounded inward",
                r#"<rect width="8.125" height="20" anchor-u="0" offset-x="2.125"/>"#,
            ),
        ] {
            let mark = format!(
                r##"<shape>{rect}<fill><paint><solid color="#FF0000FF"/></paint></fill></shape>"##
            );
            // The opposing translations preserve the flat control's position,
            // but mapping an intermediate f32 rectangle rounds its edges.
            let nested = format!(
                r#"<group translate-x="67108864">
                    <group translate-x="-67108864">{mark}</group>
                </group>"#
            );
            let control = render(&mark)?;
            let nested = render(&nested)?;
            assert!(
                control
                    .rgba
                    .chunks_exact(4)
                    .any(|p| p[0] >= 128 && p[1] == 0 && p[2] == 0 && p[3] >= 128),
                "{name} control mark should be visible"
            );
            let differences = control
                .rgba
                .chunks_exact(4)
                .zip(nested.rgba.chunks_exact(4))
                .filter(|(expected, actual)| expected != actual)
                .count();
            assert_eq!(differences, 0, "{name} bounds changed mark pixels");
        }
        Ok(())
    }

    #[test]
    fn perspective_focus_tracks_preserve_framing_and_swap_sharp_stripes() -> Result<()> {
        let scene = source(
            r##"<scene width="120" height="60" frame-rate="24" camera="shot"
                       meters-per-unit="0.001" background="#000000FF">
              <camera id="shot" projection="perspective"
                      position-x="0" position-y="0" position-z="0"
                      focal-length-mm="36" sensor-width-mm="36" f-stop="1" focus-distance="100">
                <animate attributeName="focus-distance" fill="freeze">
                  <key frame="0" value="100" ease="linear"/>
                  <key frame="24" value="200"/>
                </animate>
              </camera>
              <plane translate-x="-20" translate-z="-100">
                <shape>
                  <rect width="3" height="30"/>
                  <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
                </shape>
              </plane>
              <plane translate-x="40" translate-z="-200">
                <shape>
                  <rect width="6" height="60"/>
                  <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
                </shape>
              </plane>
            </scene>"##,
        )?;
        let reader = RefCell::new(VideoReader::default());
        let draw = |frame| {
            scene.paint_frame(
                [120, 60],
                SampleTime::at(frame, None, 0),
                FrameRate(24, 1),
                true,
                &reader,
                None,
            )
        };
        let far = draw(24)?;
        let near = draw(0)?;
        let midpoint = draw(12)?;
        assert!(pixel(&near, 36, 30)[0] > 245);
        assert!(pixel(&far, 84, 30)[0] > 245);
        assert!(pixel(&near, 84, 30)[0] < 225);
        assert!(pixel(&far, 36, 30)[0] < 225);
        assert_eq!(pixel(&near, 39, 30), [0, 0, 0, 255]);
        assert_eq!(pixel(&far, 87, 30), [0, 0, 0, 255]);
        assert!(pixel(&midpoint, 39, 30)[0] > 0);
        assert!(pixel(&midpoint, 82, 30)[0] > 0);
        assert_eq!(scene.static_prefix(), 0);
        assert_eq!(scene.held_prefix(&ArtworkPatch::default()), 0);
        assert_eq!(draw(24)?.rgba, far.rgba);
        Ok(())
    }

    #[test]
    fn perspective_planes_clip_and_exchange_visibility_across_the_picture() -> Result<()> {
        let scene = source(
            r##"<scene width="80" height="40" camera="shot" background="#000000FF">
              <camera id="shot" projection="perspective"
                      position-x="0" position-y="0" position-z="0"
                      focal-length-mm="36" sensor-width-mm="36"
                      clip-near="10" clip-far="24"/>
              <plane translate-z="-20">
                <shape>
                  <rect width="200" height="200"/>
                  <fill><paint><solid color="#0000FFFF"/></paint></fill>
                </shape>
              </plane>
              <plane translate-z="-20" rotate-y="45">
                <shape>
                  <rect width="200" height="200"/>
                  <fill><paint><solid color="#FF0000FF"/></paint></fill>
                </shape>
              </plane>
              <plane translate-z="-7">
                <shape>
                  <rect width="200" height="200"/>
                  <fill><paint><solid color="#00FF00FF"/></paint></fill>
                </shape>
              </plane>
            </scene>"##,
        )?;
        let raster = scene.paint_frame(
            [80, 40],
            SampleTime::at(0, None, 0),
            FrameRate(24, 1),
            true,
            &RefCell::default(),
            None,
        )?;
        assert_eq!(pixel(&raster, 12, 20), [255, 0, 0, 255]);
        assert_eq!(pixel(&raster, 62, 20), [0, 0, 255, 255]);
        Ok(())
    }

    #[test]
    fn perspective_finite_artwork_stays_sharp_on_a_plane_extending_to_the_horizon() -> Result<()> {
        let scene = source(
            r##"<scene width="600" height="600" camera="shot">
              <camera id="shot" projection="perspective"
                      position-x="0" position-y="0" position-z="0"
                      focal-length-mm="36" sensor-width-mm="36"
                      focus-distance="1000" f-stop="4"/>
              <plane translate-z="-1000" rotate-y="80">
                <shape>
                  <rect width="240" height="2"/>
                  <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
                </shape>
              </plane>
            </scene>"##,
        )?;
        let raster = scene.paint_frame(
            [600, 600],
            SampleTime::at(0, None, 0),
            FrameRate(24, 1),
            true,
            &RefCell::default(),
            None,
        )?;
        assert!(pixel(&raster, 300, 299)[3] > 100);
        assert_eq!(pixel(&raster, 300, 297)[3], 0);
        Ok(())
    }

    #[test]
    fn perspective_backdrop_preserves_paint_outside_the_camera_viewport() -> Result<()> {
        let render = |camera_x| {
            source(&format!(
                r##"<scene width="64" height="32" camera="shot">
                  <camera id="shot" projection="perspective"
                          position-x="{camera_x}" position-y="0" position-z="0"
                          focal-length-mm="36" sensor-width-mm="36"/>
                  <plane translate-z="-64">
                    <shape>
                      <rect anchor-u="0" anchor-v="0" offset-x="-16" offset-y="-20" width="14" height="40"/>
                      <fill><paint><solid color="#FF0000FF"/></paint></fill>
                    </shape>
                    <group scale-x="2">
                      <shape><rect anchor-u="0" anchor-v="0" offset-y="-15" width="16" height="30"/>
                        <backdrop-filter><blur sigma="2"/></backdrop-filter>
                      </shape>
                    </group>
                  </plane>
                </scene>"##,
            ))?
            .paint_frame(
                [64, 32],
                SampleTime::at(0, None, 0),
                FrameRate(24, 1),
                true,
                &RefCell::default(),
                None,
            )
        };
        let centered = pixel(&render(0)?, 32, 16);
        let edge = pixel(&render(32)?, 0, 16);
        assert!(centered[3] > 16);
        assert_eq!(edge, centered);
        Ok(())
    }

    #[test]
    fn referenced_perspective_scene_resolves_the_cut_at_its_in_point() -> Result<()> {
        let folder = tempfile::tempdir()?;
        std::fs::write(
            folder.path().join("child.nothing"),
            r##"<scene width="16" height="8" frame-rate="24" camera="first" background="#00FF00FF">
              <animate attributeName="camera" fill="freeze">
                <key frame="0" value="first" ease="hold"/>
                <key frame="12" value="second"/>
              </animate>
              <camera id="first" projection="perspective" position-x="0" position-y="0" position-z="0"
                      focal-length-mm="36" sensor-width-mm="36"/>
              <camera id="second" projection="perspective" position-x="4" position-y="0" position-z="0"
                      focal-length-mm="36" sensor-width-mm="36"/>
              <plane translate-z="-16">
                <shape>
                  <rect width="4" height="4"/>
                  <fill><paint><solid color="#FF0000FF"/></paint></fill>
                </shape>
              </plane>
            </scene>"##,
        )?;
        let parent = NcfDocument::parse(
            folder.path().join("parent.nothing"),
            r##"<scene width="24" height="16" frame-rate="24" background="#0000FFFF">
              <sequence href="child.nothing" begin="0f" dur="1f" source-start="0.5s"
                        translate-x="4" translate-y="4"/>
            </scene>"##
                .to_owned(),
        )?;
        let scene = Scene::prepare(
            Arc::new(parent),
            Arc::default(),
            &mut |path| NcfDocument::open(path).map(Arc::new),
            &mut |_| {},
        )?;
        let picture = scene.paint_frame(
            [24, 16],
            SampleTime::at(0, None, 0),
            FrameRate(24, 1),
            true,
            &RefCell::default(),
            None,
        )?;
        assert!(pixel(&picture, 8, 8)[0] > 225);
        assert_eq!(pixel(&picture, 12, 8), [0, 255, 0, 255]);
        assert_eq!(pixel(&picture, 3, 4), [0, 0, 255, 255]);
        assert_eq!(pixel(&picture, 20, 4), [0, 0, 255, 255]);
        Ok(())
    }
}
