//! Planes in space, resolved through the lens.
#[cfg(feature = "skia-gpu")]
use super::{BrushBatch, aperture};
use super::{
    outline::color,
    scene::{Tools, edges, own_size, things, units},
};
use crate::render::path::rasterize_in;
use anyhow::{Context, Result, anyhow};
use nothing_format::ncf::perspective::{self, Camera, PlanePose, Texture};
use nothing_picture::{Lens, Plane, Pose, Scene, Space};
use skia_safe::{
    AlphaType, Canvas, ColorSpace, ColorType, Data, FilterMode, ImageInfo, Matrix, Paint, images,
};

pub(super) fn paint(canvas: &Canvas, tools: Tools<'_>, scene: &Scene, space: &Space) -> Result<()> {
    let camera = camera(&space.lens, scene.extent);
    // What a ray meets is mixed as premultiplied bytes.
    let background = scene.background.as_ref().map_or([0; 4], |background| {
        let color = color(background);
        [color.r, color.g, color.b, 1.].map(|part| (part * color.a * 255.).round() as u8)
    });
    #[cfg(feature = "skia-gpu")]
    if let [plane] = space.planes.as_slice()
        && let Some(image) = on_the_device(canvas, tools, plane)?
        && aperture::draw_image(
            canvas,
            &camera,
            scene.extent,
            aperture::PlaneImage {
                pose: held(&plane.pose),
                origin: plane.sheet.origin,
                pixels_per_unit: plane.sheet.pixels_per_unit,
                image: &image,
            },
            background,
        )?
    {
        return Ok(());
    }
    // Several planes keep the antialiasing, blending and ray resolution of
    // the processor. Only large stretched marks need the device, on a budget
    // of their own.
    #[cfg(feature = "skia-gpu")]
    let batch = tools
        .brushes
        .filter(|_| space.planes.len() > 1 && canvas.recorder().is_some())
        .map(BrushBatch::for_raster_planes);
    #[cfg(feature = "skia-gpu")]
    let tools = Tools {
        brushes: batch.as_ref().or(tools.brushes),
        ..tools
    };
    let planes = space
        .planes
        .iter()
        .map(|plane| raster(tools, plane))
        .collect::<Result<Vec<_>>>()?;
    let size = own_size(scene.extent, units(canvas));
    let sides = size.map(|side| side as usize);
    let rgba = perspective::render(&camera, scene.extent, sides, &planes, background)
        .map_err(|error| anyhow!(error))
        .context("resolve planes through a lens")?;
    let [width, height] = size.map(|side| side as i32);
    let info = ImageInfo::new(
        (width, height),
        ColorType::RGBA8888,
        AlphaType::Premul,
        ColorSpace::new_srgb(),
    );
    let image = images::raster_from_data(&info, Data::new_copy(&rgba), info.min_row_bytes())
        .context("create spatial scene image")?;
    canvas.draw_image_rect_with_sampling_options(
        image,
        None,
        edges(scene),
        FilterMode::Linear,
        &Paint::default(),
    );
    Ok(())
}

/// The shared lens takes a camera as an author writes it.
fn camera(lens: &Lens, extent: [f64; 2]) -> Camera {
    let PlanePose {
        translation,
        rotation,
    } = held(&lens.pose);
    let focal_length_mm = lens.projection / extent[0];
    Camera {
        position: translation,
        rotation,
        focal_length_mm,
        sensor_width_mm: 1.,
        f_stop: if lens.radius == 0. { 0. } else { 1. },
        focus_distance: lens.focus,
        meters_per_unit: if lens.radius == 0. {
            1.
        } else {
            focal_length_mm / (2000. * lens.radius)
        },
        clip_near: lens.near,
        clip_far: lens.far,
    }
}

fn held(pose: &Pose) -> PlanePose {
    let [right, lower, front] = pose.axes;
    let rotation = [
        lower[2].atan2(front[2]),
        (-right[2]).atan2(right[0].hypot(right[1])),
        right[1].atan2(right[0]),
    ];
    PlanePose {
        translation: pose.position,
        rotation: rotation.map(f64::to_degrees),
    }
}

/// Paint what stands on a plane onto its sheet.
fn sheet(canvas: &Canvas, tools: Tools<'_>, plane: &Plane) -> Result<()> {
    let pixels_per_unit = plane.sheet.pixels_per_unit;
    let scale = pixels_per_unit as f32;
    let [x, y] = plane.sheet.origin.map(|n| (-n * pixels_per_unit) as f32);
    canvas.concat(&Matrix::scale_translate((scale, scale), (x, y)));
    things(canvas, tools, plane.items.iter())
}

fn raster(tools: Tools<'_>, plane: &Plane) -> Result<perspective::Plane> {
    let size = plane.sheet.size;
    let rgba = if size == [0; 2] {
        Vec::new()
    } else {
        rasterize_in(size, [0; 2], Some(ColorSpace::new_srgb()), |canvas| {
            sheet(canvas, tools, plane)
        })?
        .rgba
    };
    Ok(perspective::Plane {
        pose: held(&plane.pose),
        texture: Texture {
            origin: plane.sheet.origin,
            pixels_per_unit: plane.sheet.pixels_per_unit,
            width: size[0] as usize,
            height: size[1] as usize,
            rgba,
        },
    })
}

#[cfg(feature = "skia-gpu")]
fn on_the_device(
    canvas: &Canvas,
    tools: Tools<'_>,
    plane: &Plane,
) -> Result<Option<skia_safe::Image>> {
    if canvas.recorder().is_none() {
        return Ok(None);
    }
    // A plane without a visible sheet still goes through the lens, so that
    // it cannot select another way to paint.
    let [width, height] = plane.sheet.size.map(|side| side.max(1) as i32);
    let info = ImageInfo::new(
        (width, height),
        ColorType::RGBA8888,
        AlphaType::Premul,
        ColorSpace::new_srgb(),
    );
    let Some(mut surface) = canvas.new_surface(&info, None) else {
        return Ok(None);
    };
    let target = surface.canvas();
    target.clear(skia_safe::Color::TRANSPARENT);
    sheet(target, tools, plane)?;
    // Freeze the sheet on the same recorder before the lens samples it.
    Ok(skia_safe::gpu::graphite::surfaces::as_image(&surface))
}
