use super::{
    Element, PictureContext, attach, backdrop, child, draw_children, elements, geometry,
    is_drawable, transform, view_rect,
};
use crate::MAX_SURFACE_DIMENSION;
use anyhow::{Context, Result, anyhow, ensure};
use n4_format::ncf::perspective::{self, Camera, Plane, PlanePose, Texture, rotation_axes};
use skia_safe::{
    AlphaType, Canvas, ColorSpace, ColorType, Data, FilterMode, ImageInfo, Matrix, Paint, images,
};

type Point = [f64; 3];

pub(super) fn draw(canvas: &Canvas, ctx: &PictureContext<'_>, root: Element<'_, '_>) -> Result<()> {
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
        let pose = ctx
            .sample
            .plane_pose(node)
            .with_context(|| ctx.error(node, "sample plane pose"))?;
        let Some(mut bounds) = volume
            .plane_bounds(pose)
            .with_context(|| ctx.error(node, "bound plane artwork"))?
        else {
            continue;
        };
        if bounds.max_extent() * density_at(bounds.nearest) * 1.25 > TEXTURE_EXTENT_LIMIT
            && let Some(ink) = finite_artwork_bounds(&plane_ctx, node)
                .with_context(|| ctx.error(node, "measure plane artwork"))?
        {
            bounds.restrict_to_ink(ink, pose, &volume);
        }
        let density = density_at(bounds.nearest);
        artwork.push(
            PlaneArtwork::new(&plane_ctx, node, pose, bounds, density)
                .with_context(|| ctx.error(node, "prepare plane artwork"))?,
        );
    }
    let bg = ctx.color(root, "background")?;
    let background = [bg.r * bg.a, bg.g * bg.a, bg.b * bg.a, bg.a]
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

fn finite_artwork_bounds(
    ctx: &PictureContext<'_>,
    plane: Element<'_, '_>,
) -> Result<Option<skia_safe::Rect>> {
    // The editor's geometry bounds include strokes and attached shapes. Effects
    // can paint beyond them, and linked pictures and text need paint-specific bounds.
    if plane.descendants().any(|node| {
        matches!(
            node.tag_name().name(),
            "filter" | "backdrop-filter" | "box-shadow" | "text"
        ) || (node.has_tag_name("sequence") && node.has_attribute("href"))
    }) {
        return Ok(None);
    }
    super::drawable_bounds(ctx, plane)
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
        ctx: &PictureContext<'_>,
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

    fn paint(&self, canvas: &Canvas, ctx: &PictureContext<'_>) -> Result<()> {
        canvas.concat(&self.to_device);
        draw_children(canvas, ctx, self.node).with_context(|| ctx.error(self.node, "paint plane"))
    }

    fn raster(&self, ctx: &PictureContext<'_>) -> Result<Plane> {
        let raster = super::super::path::rasterize_in(
            self.size,
            [0; 2],
            Some(ColorSpace::new_srgb()),
            |canvas| self.paint(canvas, ctx),
        )?;
        Ok(Plane {
            pose: self.pose,
            texture: Texture {
                origin: self.origin,
                pixels_per_unit: self.pixels_per_unit,
                width: self.size[0] as usize,
                height: self.size[1] as usize,
                rgba: raster.rgba,
            },
        })
    }

    #[cfg(feature = "skia-gpu")]
    fn graphite_image(
        &self,
        destination: &Canvas,
        ctx: &PictureContext<'_>,
    ) -> Result<Option<skia_safe::Image>> {
        if destination.recorder().is_none() {
            return Ok(None);
        }
        let info = ImageInfo::new(
            (self.size[0] as i32, self.size[1] as i32),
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
    ctx: &PictureContext<'_>,
    parent: Element<'_, '_>,
    matrix: &Matrix,
) -> Result<[f64; 2]> {
    let mut padding = [0.; 2];
    for node in elements(parent).filter(|&node| is_drawable(node) && has_backdrop(node)) {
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
        let world = Matrix::concat(matrix, &local);
        if let Some(adjustment) = child(node, "backdrop-filter") {
            let support = f64::from(backdrop::SUPPORT_SIGMAS * backdrop::sigma(ctx, adjustment)?);
            let [x, y] = [(1., 0.), (0., 1.)].map(|axis| world.map_vector(axis));
            // Earlier backdrop passes can contribute to each later pass.
            padding[0] += support * (f64::from(x.x.abs()) + f64::from(y.x.abs()));
            padding[1] += support * (f64::from(x.y.abs()) + f64::from(y.y.abs()));
        }
        if !elements(node).any(|node| is_drawable(node) && has_backdrop(node)) {
            continue;
        }
        let shape = if node.has_tag_name("shape") {
            Some(geometry::resolve(ctx, geometry::element(node)?, true)?)
        } else {
            None
        };
        let host = shape.as_ref().map(attach::Host::shape);
        let attached = host.as_ref().map(|host| ctx.with_host(host));
        let ctx = attached.as_ref().unwrap_or(ctx);
        let sampled = time.as_ref().map(|time| ctx.mapped(time));
        let children = backdrop_padding(sampled.as_ref().unwrap_or(ctx), node, &world)?;
        for axis in 0..2 {
            padding[axis] += children[axis];
        }
    }
    Ok(padding)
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
