//! Bent images.
use super::{Kept, outline::rect, pixels::Images};
use anyhow::{Context, Result};
use nothing_picture::{Bent, Clip, Mesh};
use skia_safe::{
    BlendMode, Canvas, Color, FilterMode, Matrix, Paint, Point, Rect, SamplingOptions, TileMode,
    canvas::SaveLayerRec, vertices,
};

type Pair = [f64; 2];
const BATCH_TRIANGLES: usize = u16::MAX as usize / 3;

fn point([x, y]: Pair) -> Point {
    Point::new(x as f32, y as f32)
}

/// The box around every triangle.
fn covered(mesh: &Mesh) -> Rect {
    let mut bounds = Rect::from_ltrb(f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for &index in mesh.grid().triangles().as_flattened() {
        let p = point(mesh.points()[index]);
        bounds.left = bounds.left.min(p.x);
        bounds.top = bounds.top.min(p.y);
        bounds.right = bounds.right.max(p.x);
        bounds.bottom = bounds.bottom.max(p.y);
    }
    bounds
}

/// The same, unless none of it can show.
fn visible(canvas: &Canvas, mesh: &Mesh) -> Option<Rect> {
    let bounds = covered(mesh);
    let clip = canvas.local_clip_bounds()?;
    (!bounds.is_empty() && clip.intersects(bounds)).then_some(bounds)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Surface {
    Composite,
    // The group already supplied a transparent layer for opacity, blend or clip.
    Isolated,
}

pub(super) fn draw(canvas: &Canvas, images: &Images, bent: &Bent, surface: Surface) -> Result<()> {
    let Some(bounds) = visible(canvas, &bent.mesh) else {
        return Ok(());
    };

    // Graphite may reduce a pixel-aligned image shader to nearest sampling
    // based on the canvas alone. Mesh UVs can still interpolate subpixels.
    // Reflect the U axis both here and in the shader. The two exact sign
    // changes cancel while keeping the shader from being treated as a blit.
    let reflect = canvas.local_to_device_as_3x3().is_translate();
    let matrix = reflect.then(|| Matrix::scale((-1., 1.)));
    let shader = images
        .image(&bent.image)?
        .to_shader(
            (TileMode::Clamp, TileMode::Clamp),
            SamplingOptions::from(FilterMode::Linear),
            matrix.as_ref(),
        )
        .context("create the shader of a bent image")?;
    let mut paint = Paint::default();
    paint.set_shader(shader);
    // A fold replaces even a fully opaque earlier triangle with the final
    // sample, which may be transparent. Replace within a tight, transparent
    // layer and composite the whole mesh once.
    let layer = if bent.mesh.grid().triangles().len() > 1 {
        paint.set_blend_mode(BlendMode::Src);
        (surface == Surface::Composite)
            .then(|| canvas.save_layer(&SaveLayerRec::default().bounds(&bounds)))
    } else {
        None
    };
    draw_triangles(canvas, &bent.mesh, Some(reflect), &paint);
    if let Some(state) = layer {
        canvas.restore_to_count(state);
    }
    Ok(())
}

/// Paint the triangles white. Where they lie on each other, white stays white.
pub(super) fn cover(canvas: &Canvas, mesh: &Mesh) {
    if visible(canvas, mesh).is_some() {
        let mut white = Paint::default();
        white.set_color(Color::WHITE);
        draw_triangles(canvas, mesh, None, &white);
    }
}

/// `texture` says whether to reflect where an image is read, if one is.
fn draw_triangles(canvas: &Canvas, mesh: &Mesh, texture: Option<bool>, paint: &Paint) {
    // Skia uses u16 indices. Keep even an expanded batch within that range
    // and maintain triple order and the same isolated layer across batches.
    for batch in mesh.grid().triangles().chunks(BATCH_TRIANGLES) {
        let vertices = batch_vertices(mesh, batch, texture);
        canvas.draw_vertices(&vertices, BlendMode::Modulate, paint);
    }
}

fn batch_vertices(
    mesh: &Mesh,
    triangles: &[[usize; 3]],
    texture: Option<bool>,
) -> vertices::Vertices {
    let positions = mesh.points();
    let count = triangles.len() * 3;
    let indexed = positions.len() <= count;
    let flags = if texture.is_some() {
        vertices::BuilderFlags::HAS_TEX_COORDS
    } else {
        vertices::BuilderFlags::empty()
    };
    let mut builder = vertices::Builder::new(
        vertices::VertexMode::Triangles,
        if indexed { positions.len() } else { count },
        if indexed { count } else { 0 },
        flags,
    );
    // Collapse a zero-area face before rounding its corners independently
    // to native precision. Either winding of a nonzero face is valid.
    let indices = || {
        triangles.iter().flat_map(|&t| {
            let [[x, y], [bx, by], [cx, cy]] = t.map(|i| positions[i]);
            if (bx - x) * (cy - y) == (by - y) * (cx - x) {
                [t[0]; 3]
            } else {
                t
            }
        })
    };
    if let Some(out) = builder.indices() {
        for (index, i) in out.iter_mut().zip(indices()) {
            *index = i as u16;
        }
    }
    let fill = |out: &mut [Point], points: &[Pair]| {
        if indexed {
            for (dst, &src) in out.iter_mut().zip(points) {
                *dst = point(src);
            }
        } else {
            for (dst, i) in out.iter_mut().zip(indices()) {
                *dst = point(points[i]);
            }
        }
    };
    fill(builder.positions(), positions);
    if let Some(tex) = builder.tex_coords() {
        fill(tex, mesh.grid().rest());
        if texture == Some(true) {
            for p in tex {
                p.x = -p.x;
            }
        }
    }
    builder.detach()
}

/// Lay a group down that holds nothing but this image. Rigs fade and clip many
/// of them, and one layer as large as the image is enough for that.
pub(super) fn draw_faded(
    canvas: &Canvas,
    kept: &Kept,
    bent: &Bent,
    composite: &Paint,
    clip: Option<&Clip>,
) -> Result<()> {
    let bounds = rect(&bent.mesh.bounds());
    let state = canvas.save_layer(&SaveLayerRec::default().bounds(&bounds).paint(composite));
    draw(canvas, &kept.images, bent, Surface::Isolated)?;
    if let Some(clip) = clip {
        self::clip(canvas, kept, clip)?;
    }
    canvas.restore_to_count(state);
    Ok(())
}

/// Keep what is painted so far only where a clip shows it.
pub(super) fn clip(canvas: &Canvas, kept: &Kept, clip: &Clip) -> Result<()> {
    let mut paint = Paint::default();
    paint.set_blend_mode(if clip.inverted {
        BlendMode::DstOut
    } else {
        BlendMode::DstIn
    });
    let state = canvas.save_layer(&SaveLayerRec::default().paint(&paint));
    for image in &clip.by {
        draw(canvas, &kept.images, image, Surface::Composite)?;
    }
    canvas.restore_to_count(state);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::skia_gpu::{Cpu, Painter};
    use nothing_picture::{Alpha, Format, Grid, Pixels, Shared};
    use std::sync::Arc;

    /// Red, half-transparent blue and nothing, side by side.
    fn texture() -> Pixels {
        let bytes = vec![255, 0, 0, 255, 0, 0, 128, 128, 0, 0, 0, 0];
        Pixels::new([3, 1], Format::Color(Alpha::Premultiplied), Arc::new(bytes)).unwrap()
    }

    fn mesh(points: &[Pair], rest: &[Pair], triangles: &[[usize; 3]]) -> Mesh {
        let grid = Grid::new(rest.to_vec(), triangles.to_vec()).unwrap();
        Mesh::new(Shared::new(grid), points.to_vec()).unwrap()
    }

    fn paint(
        canvas: &Canvas,
        image: &Pixels,
        points: &[Pair],
        rest: &[Pair],
        triangles: &[[usize; 3]],
        surface: Surface,
    ) -> Result<()> {
        let bent = Bent {
            image: image.clone(),
            mesh: mesh(points, rest, triangles),
        };
        draw(canvas, &Images::default(), &bent, surface)
    }

    #[test]
    fn rest_uvs_interpolate_premultiplied_pixels_under_the_canvas_transform() -> Result<()> {
        let picture = texture();
        let raster = Cpu.paint([6, 4], [0; 2], |canvas| {
            canvas.translate((1., 0.)).scale((2., 2.));
            paint(
                canvas,
                &picture,
                &[[0., 0.], [2., 0.], [2., 2.], [0., 2.]],
                &[[-0.5, 0.], [3.5, 0.], [3.5, 4.], [-0.5, 4.]],
                &[[0, 1, 2], [0, 3, 2]],
                Surface::Composite,
            )
        })?;
        for row in raster.rgba.chunks_exact(6 * 4) {
            let expected = [
                [0; 4],
                [255, 0, 0, 255],
                [128, 0, 64, 192],
                [0, 0, 64, 64],
                [0; 4],
                [0; 4],
            ];
            for (actual, expected) in row.iter().zip(expected.as_flattened()) {
                assert!(actual.abs_diff(*expected) <= 1, "{row:?}");
            }
        }
        Ok(())
    }

    fn folded(canvas: &Canvas, picture: &Pixels) -> Result<()> {
        canvas.clear(Color::GREEN);
        let positions = [
            [0., 0.],
            [7., 0.],
            [0., 8.],
            [0., 0.],
            [7., 0.],
            [0., 8.],
            [0., 0.],
            [2., 0.],
            [0., 2.],
        ];
        let uv = [
            [0.5, 0.5],
            [0.5, 0.5],
            [0.5, 0.5],
            [1.5, 0.5],
            [1.5, 0.5],
            [1.5, 0.5],
            [2.5, 0.5],
            [2.5, 0.5],
            [2.5, 0.5],
        ];
        let triangles = [[0, 1, 2], [5, 4, 3], [6, 7, 8]];
        let state = canvas.save_layer(&SaveLayerRec::default());
        paint(
            canvas,
            picture,
            &positions,
            &uv,
            &triangles,
            Surface::Isolated,
        )?;
        canvas.restore_to_count(state);
        canvas.translate((8., 0.));
        cover(canvas, &mesh(&positions, &uv, &triangles));
        canvas.translate((-8., 0.));
        // With an identity canvas, sample halfway between the first two
        // texels. Either nearest neighbour is a visibly different colour.
        paint(
            canvas,
            picture,
            &[[6., 0.], [8., 0.], [8., 2.]],
            &[[1., 0.5]; 3],
            &[[0, 1, 2]],
            Surface::Composite,
        )
    }

    fn check_fold(pixels: &[u8]) {
        // The transparent last face reveals the original green backdrop.
        assert_eq!(pixels[..4], [0, 255, 0, 255]);
        // Translucent blue covers the backdrop without any of the earlier red.
        assert_eq!(pixels[12..16], [0, 127, 128, 255]);
        for (actual, expected) in pixels[28..32].iter().zip([128, 63, 64, 255]) {
            assert!(
                actual.abs_diff(expected) <= 1,
                "subpixel UV: {:?}",
                &pixels[28..32]
            );
        }
        // Geometry includes both transparent and translucent paint.
        assert_eq!(pixels[32..36], [255; 4]);
        assert_eq!(pixels[44..48], [255; 4]);
        assert_eq!(pixels[pixels.len() - 4..], [0, 255, 0, 255]);
    }

    #[test]
    fn the_last_covering_triple_wins() -> Result<()> {
        let picture = texture();
        let raster = Cpu.paint([16, 8], [0; 2], |canvas| folded(canvas, &picture))?;
        check_fold(&raster.rgba);
        Ok(())
    }

    #[cfg(feature = "skia-gpu")]
    #[test]
    fn graphite_replaces_translucent_overlaps_within_one_vertex_draw() -> Result<()> {
        use crate::render::skia_gpu::SkiaGpu;
        let picture = texture();
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))?;
        let mut gpu = SkiaGpu::new(&device, &queue)?;
        let (texture, _) = gpu.paint_srgb([16, 8], [0; 2], |canvas, _| folded(canvas, &picture))?;
        // Only the first row is needed to distinguish all three coverages.
        let row = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 16 * 4,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut commands = device.create_command_encoder(&Default::default());
        commands.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &row,
                layout: Default::default(),
            },
            wgpu::Extent3d {
                width: 16,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
        let submission = queue.submit([commands.finish()]);
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        row.slice(..).map_async(wgpu::MapMode::Read, move |result| {
            let _ = tx.send(result);
        });
        device.poll(wgpu::PollType::Wait {
            submission_index: Some(submission),
            timeout: Some(std::time::Duration::from_secs(30)),
        })?;
        rx.recv_timeout(std::time::Duration::from_secs(1))??;
        check_fold(&row.slice(..).get_mapped_range()?);
        Ok(())
    }

    #[test]
    fn shared_edges_are_seamless_and_collapsed_faces_cover_nothing() -> Result<()> {
        let picture = texture();
        let raster = Cpu.paint([16, 16], [0; 2], |canvas| {
            let mut uv = [[1.5, 0.5]; 6];
            uv[5] = [0.5, 0.5];
            paint(
                canvas,
                &picture,
                &[
                    [0., 0.],
                    [16., 0.],
                    [16., 16.],
                    [0., 16.],
                    [5.2, 8.6],
                    [8., 8.],
                ],
                &uv,
                &[[0, 1, 4], [1, 4, 2], [2, 3, 4], [3, 0, 4], [0, 2, 5]],
                Surface::Composite,
            )
        })?;
        for pixel in raster.rgba.chunks_exact(4) {
            assert_eq!(pixel, [0, 0, 128, 128]);
        }
        Ok(())
    }

    #[test]
    fn last_face_still_replaces_a_face_in_an_earlier_batch() -> Result<()> {
        let picture = texture();
        let positions = [[0., 0.], [4., 0.], [0., 4.]].repeat(2);
        let mut uv = [[0.5, 0.5]; 6];
        uv[3..].fill([1.5, 0.5]);
        let mut triangles = vec![[0; 3]; BATCH_TRIANGLES - 1];
        triangles.extend([[0, 1, 2], [3, 4, 5]]);
        let raster = Cpu.paint([1, 1], [0; 2], |canvas| {
            paint(
                canvas,
                &picture,
                &positions,
                &uv,
                &triangles,
                Surface::Composite,
            )
        })?;
        assert_eq!(raster.rgba, [0, 0, 128, 128]);
        Ok(())
    }

    #[test]
    fn sparse_indices_beyond_u16() -> Result<()> {
        let picture = texture();
        let last = u16::MAX as usize + 1;
        let mut points = vec![[0., 0.]; last + 1];
        points[1] = [4., 0.];
        points[last] = [0., 4.];
        let raster = Cpu.paint([1, 1], [0; 2], |canvas| {
            paint(
                canvas,
                &picture,
                &points,
                &points,
                &[[0, 1, last]],
                Surface::Composite,
            )
        })?;
        assert_eq!(raster.rgba, [255, 0, 0, 255]);
        Ok(())
    }
}
