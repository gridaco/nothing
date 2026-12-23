//! Painted meshes arrive in the enclosing canvas's coordinates. Their rest
//! points stay in texture pixels, even when the first key has moved them.
use super::paint::StillImage;
use anyhow::{Result, ensure};
use skia_safe::{BlendMode, Canvas, Color, Paint, Point, Rect, canvas::SaveLayerRec, vertices};

type Pair = [f64; 2];
const BATCH_TRIANGLES: usize = u16::MAX as usize / 3;

fn point([x, y]: Pair) -> Point {
    Point::new(x as f32, y as f32)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Surface {
    Composite,
    // The owner already supplied a transparent layer for opacity, blend or clip.
    Isolated,
    Coverage,
}

pub(super) fn draw(
    canvas: &Canvas,
    image: &StillImage,
    positions: &[Pair],
    uv: &[Pair],
    triangles: &[[usize; 3]],
    surface: Surface,
) -> Result<()> {
    let geometry_mask = surface == Surface::Coverage;
    ensure!(positions.len() == uv.len(), "mesh point count changed");
    ensure!(
        positions
            .as_flattened()
            .iter()
            .chain(uv.as_flattened())
            .all(|&v| (v as f32).is_finite()),
        "mesh exceeds native coordinates"
    );
    let mut bounds = Rect::from_ltrb(f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for &i in triangles.as_flattened() {
        ensure!(i < positions.len(), "mesh index {i} out of range");
        let p = point(positions[i]);
        bounds.left = bounds.left.min(p.x);
        bounds.top = bounds.top.min(p.y);
        bounds.right = bounds.right.max(p.x);
        bounds.bottom = bounds.bottom.max(p.y);
    }
    if bounds.is_empty()
        || canvas
            .local_clip_bounds()
            .is_none_or(|clip| !clip.intersects(bounds))
    {
        return Ok(());
    }

    // Graphite may reduce a pixel-aligned image shader to nearest sampling
    // based on the canvas alone. Mesh UVs can still interpolate subpixels.
    // Reflect the U axis both here and in the shader. The two exact sign
    // changes cancel while keeping the shader from being treated as a blit.
    let reflect = !geometry_mask && canvas.local_to_device_as_3x3().is_translate();
    let mut paint = Paint::default();
    if geometry_mask {
        paint.set_color(Color::WHITE);
    } else {
        let matrix = reflect.then(|| skia_safe::Matrix::scale((-1., 1.)));
        paint.set_shader(image.shader(matrix.as_ref())?);
    }
    // A fold replaces even a fully opaque earlier triangle with the final
    // sample, which may be transparent. Replace within a tight, transparent
    // layer and composite the whole mesh once. White coverage is idempotent.
    let layer = if !geometry_mask && triangles.len() > 1 {
        paint.set_blend_mode(BlendMode::Src);
        (surface == Surface::Composite)
            .then(|| canvas.save_layer(&SaveLayerRec::default().bounds(&bounds)))
    } else {
        None
    };
    // Skia uses u16 indices. Keep even an expanded batch within that range
    // and maintain triple order and the same isolated layer across batches.
    for batch in triangles.chunks(BATCH_TRIANGLES) {
        let vertices = batch_vertices(positions, uv, batch, geometry_mask, reflect);
        canvas.draw_vertices(&vertices, BlendMode::Modulate, &paint);
    }
    if let Some(state) = layer {
        canvas.restore_to_count(state);
    }
    Ok(())
}

fn batch_vertices(
    positions: &[Pair],
    uv: &[Pair],
    triangles: &[[usize; 3]],
    geometry_mask: bool,
    reflect: bool,
) -> vertices::Vertices {
    let count = triangles.len() * 3;
    let indexed = positions.len() <= count;
    let flags = if geometry_mask {
        vertices::BuilderFlags::empty()
    } else {
        vertices::BuilderFlags::HAS_TEX_COORDS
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
        fill(tex, uv);
        if reflect {
            for p in tex {
                p.x = -p.x;
            }
        }
    }
    builder.detach()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::skia_gpu::{Cpu, Painter};

    fn texture() -> Result<StillImage> {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("texture.png");
        let mut encoder = png::Encoder::new(std::fs::File::create(&file)?, 3, 1);
        encoder.set_color(png::ColorType::Rgba);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(&[255, 0, 0, 255, 0, 0, 255, 128, 0, 255, 0, 0])?;
        writer.finish()?;
        StillImage::open(&file)
    }

    #[test]
    fn rest_uvs_interpolate_premultiplied_pixels_under_the_canvas_transform() -> Result<()> {
        let picture = texture()?;
        let raster = Cpu.paint([6, 4], [0; 2], |canvas| {
            canvas.translate((1., 0.)).scale((2., 2.));
            draw(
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

    fn folded(canvas: &Canvas, picture: &StillImage) -> Result<()> {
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
        draw(
            canvas,
            picture,
            &positions,
            &uv,
            &triangles,
            Surface::Isolated,
        )?;
        canvas.restore_to_count(state);
        canvas.translate((8., 0.));
        draw(
            canvas,
            picture,
            &positions,
            &uv,
            &triangles,
            Surface::Coverage,
        )?;
        canvas.translate((-8., 0.));
        // With an identity canvas, sample halfway between the first two
        // texels. Either nearest neighbour is a visibly different colour.
        draw(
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
        let picture = texture()?;
        let raster = Cpu.paint([16, 8], [0; 2], |canvas| folded(canvas, &picture))?;
        check_fold(&raster.rgba);
        Ok(())
    }

    #[cfg(feature = "skia-gpu")]
    #[test]
    fn graphite_replaces_translucent_overlaps_within_one_vertex_draw() -> Result<()> {
        use crate::render::skia_gpu::SkiaGpu;
        let picture = texture()?;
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
        let picture = texture()?;
        let raster = Cpu.paint([16, 16], [0; 2], |canvas| {
            let mut uv = [[1.5, 0.5]; 6];
            uv[5] = [0.5, 0.5];
            draw(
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
        let picture = texture()?;
        let positions = [[0., 0.], [4., 0.], [0., 4.]].repeat(2);
        let mut uv = [[0.5, 0.5]; 6];
        uv[3..].fill([1.5, 0.5]);
        let mut triangles = vec![[0; 3]; BATCH_TRIANGLES - 1];
        triangles.extend([[0, 1, 2], [3, 4, 5]]);
        let raster = Cpu.paint([1, 1], [0; 2], |canvas| {
            draw(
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
    fn sparse_indices_beyond_u16_and_invalid_coordinates() -> Result<()> {
        let picture = texture()?;
        let last = u16::MAX as usize + 1;
        let mut points = vec![[0., 0.]; last + 1];
        points[1] = [4., 0.];
        points[last] = [0., 4.];
        let raster = Cpu.paint([1, 1], [0; 2], |canvas| {
            assert!(
                draw(
                    canvas,
                    &picture,
                    &points,
                    &points,
                    &[[0, 1, last + 1]],
                    Surface::Composite
                )
                .is_err()
            );
            draw(
                canvas,
                &picture,
                &points,
                &points,
                &[[0, 1, last]],
                Surface::Composite,
            )?;
            points[1][0] = f64::MAX;
            assert!(
                draw(
                    canvas,
                    &picture,
                    &points,
                    &points,
                    &[[0, 1, last]],
                    Surface::Composite
                )
                .is_err()
            );
            Ok(())
        })?;
        assert_eq!(raster.rgba, [255, 0, 0, 255]);
        Ok(())
    }
}
