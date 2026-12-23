//! Graphite consumes batched Alpha8 textures on the same queue. Raster
//! planes can read back large masks without flushing the enclosing batch.
use super::{Kept, Laid, mesh::Mesh};
use nothing_picture::{Pixels, Tone};
use skia_safe::{
    AlphaType, Canvas, Color, ColorType, Data, IRect, Image, ImageInfo, M44, Matrix, Paint, Point,
    RoundOut, gpu::graphite, images, surfaces,
};
use std::{
    cell::{Cell, OnceCell, RefCell},
    collections::HashMap,
    sync::{Arc, Weak, mpsc},
    time::Duration,
};

const TILE: u32 = 8;
const HEADER: usize = 6;
// Bound transient buffers per drawing and candidate checks per workgroup.
// Excess work takes the existing CPU path, without changing stroke limits.
const BATCH_BYTES: usize = 128 << 20;
// Let the queue start on dense drawings while the CPU prepares later
// marks. Keep small drawings in a single submission.
const SUBMIT_MASKS: usize = 128;
const MAX_TILE_REFERENCES: usize = 1 << 21;
const MAX_PER_TILE: u32 = 4096;
// A raster consumer must wait for the result. Keep small masks on the
// CPU, where drawing the mesh costs less than a submit and map.
const MIN_PLANE_MASK_PIXELS: i64 = 512 * 1024;

pub(super) fn compute_plane_mask(area: IRect) -> bool {
    i64::from(area.width()) * i64::from(area.height()) >= MIN_PLANE_MASK_PIXELS
}

#[cfg(test)]
thread_local! {
    static PLANE_MASKS: Cell<usize> = const { Cell::new(0) };
}

mod affine;
mod edges;
mod masks;
mod solid;
mod uploads;
use masks::Key;
pub(in crate::render::skia) use masks::Masks;
use uploads::{Region, Uploads};

struct Dispatch {
    group: wgpu::BindGroup,
    mask: Region,
    texture: wgpu::Texture,
    stride: u32,
}

/// Successful binning can prove a mark is transparent, even when its
/// bounding box covers the entire device. A rejected dispatch cannot.
enum Coverage {
    Empty,
    Mask(Image),
}

/// The bytes of a tone on the device. While the weak reference lives, their
/// address is not given to another tone.
type Source = (Weak<Vec<u8>>, wgpu::Buffer);

pub(crate) struct BrushBatch<'a> {
    #[cfg(test)]
    layered_solids: Cell<bool>,
    pub(in crate::render) kept: &'a Kept,
    device: &'a wgpu::Device,
    queue: &'a wgpu::Queue,
    recorder: Option<&'a RefCell<graphite::Recorder>>,
    pipeline: &'a OnceCell<Option<wgpu::ComputePipeline>>,
    pending: RefCell<Vec<Dispatch>>,
    uploads: Uploads,
    remaining: Cell<usize>,
    /// Strokes in the same drawing can sample one immutable tone.
    sources: RefCell<HashMap<*const Vec<u8>, Source>>,
}

impl<'a> BrushBatch<'a> {
    pub(crate) fn new(
        device: &'a wgpu::Device,
        queue: &'a wgpu::Queue,
        recorder: Option<&'a RefCell<graphite::Recorder>>,
        pipeline: &'a OnceCell<Option<wgpu::ComputePipeline>>,
        kept: &'a Kept,
    ) -> Self {
        Self {
            #[cfg(test)]
            layered_solids: Cell::new(false),
            device,
            queue,
            recorder,
            pipeline,
            kept,
            pending: RefCell::default(),
            uploads: Uploads::default(),
            remaining: Cell::new(BATCH_BYTES),
            sources: RefCell::default(),
        }
    }

    /// The enclosing canvas can have pending masks. Give the plane pass
    /// its own upload budget and never snap or submit that recorder here.
    pub(in crate::render) fn for_raster_planes(&self) -> Self {
        Self::new(self.device, self.queue, None, self.pipeline, self.kept)
    }

    /// Check before saveLayer. Skia subtracts each raster layer's origin
    /// from the previous device matrix. Subtracting their sum from the
    /// global matrix in one step can round a sample differently.
    pub(super) fn supports_parent(&self, canvas: &Canvas) -> bool {
        self.recorder.is_some()
            || canvas
                .access_top_layer_pixels()
                .is_some_and(|layer| layer.origin.x == 0 && layer.origin.y == 0)
    }

    /// Use the actual isolated paint layer. Its origin can differ from the
    /// rounded mark bounds after clipping and Skia's saveLayer inset.
    pub(super) fn plane_area(&self, canvas: &Canvas) -> Option<IRect> {
        if self.recorder.is_some() {
            return None;
        }
        let clip = canvas.device_clip_bounds()?;
        let layer = canvas.access_top_layer_pixels()?;
        (layer.info.color_type() == ColorType::RGBA8888
            && layer.info.alpha_type() == AlphaType::Premul
            && layer.info.dimensions() == clip.size()
            && layer.origin.x == clip.left
            && layer.origin.y == clip.top)
            .then_some(clip)
    }

    pub(crate) fn submit(self) {
        self.flush();
    }

    // Only the dispatch list drains. All groups in a drawing share the
    // original source bindings, byte limit and Graphite recording.
    fn flush(&self) {
        self.uploads.finish();
        let pending = self.pending.take();
        if pending.is_empty() {
            return;
        }
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("NCF brush masks"),
            });
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
            pass.set_pipeline(
                self.pipeline
                    .get()
                    .and_then(Option::as_ref)
                    .expect("a queued mask has a pipeline"),
            );
            for draw in &pending {
                pass.set_bind_group(0, &draw.group, &[]);
                pass.dispatch_workgroups(
                    draw.texture.width().div_ceil(TILE),
                    draw.texture.height().div_ceil(TILE),
                    1,
                );
            }
        }
        // R8Unorm is sampleable but not a portable storage texture. Copy
        // the packed results on the queue before Graphite uses them.
        for draw in pending {
            encoder.copy_buffer_to_texture(
                wgpu::TexelCopyBufferInfo {
                    buffer: &draw.mask.buffer,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: draw.mask.offset,
                        bytes_per_row: Some(draw.stride),
                        rows_per_image: None,
                    },
                },
                draw.texture.as_image_copy(),
                draw.texture.size(),
            );
        }
        self.queue.submit([encoder.finish()]);
    }

    fn pipeline(&self) -> Option<&wgpu::ComputePipeline> {
        self.pipeline
            .get_or_init(|| {
                let errors = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
                let shader = self
                    .device
                    .create_shader_module(wgpu::ShaderModuleDescriptor {
                        label: Some("NCF tonal coverage"),
                        source: wgpu::ShaderSource::Wgsl(include_str!("gpu/tone.wgsl").into()),
                    });
                let pipeline =
                    self.device
                        .create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                            label: Some("NCF tonal coverage"),
                            layout: None,
                            module: &shader,
                            entry_point: Some("cover"),
                            compilation_options: Default::default(),
                            cache: None,
                        });
                pollster::block_on(errors.pop())
                    .is_none()
                    .then_some(pipeline)
            })
            .as_ref()
    }

    fn reserve(&self, bytes: usize) -> Option<()> {
        self.remaining.set(self.remaining.get().checked_sub(bytes)?);
        Some(())
    }

    // A mapped-at-creation storage buffer clears the entire staging
    // allocation before the first write. These uploads supply every byte
    // and are ordered before the batch on its own queue.
    fn upload(&self, label: &str, bytes: &[u8]) -> Option<wgpu::Buffer> {
        let size = bytes.len().next_multiple_of(4);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: size as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        if size == bytes.len() {
            self.queue.write_buffer(&buffer, 0, bytes);
        } else {
            // A tone can end partway through the shader's final u32.
            let mut view =
                self.queue
                    .write_buffer_with(&buffer, 0, wgpu::BufferSize::new(size as u64)?)?;
            view.slice(..bytes.len()).copy_from_slice(bytes);
            view.slice(bytes.len()..).fill(0);
        }
        Some(buffer)
    }

    fn source(&self, tone: &Pixels) -> Option<wgpu::Buffer> {
        let mut sources = self.sources.borrow_mut();
        let bytes = tone.bytes();
        if let Some((_, buffer)) = sources.get(&Arc::as_ptr(bytes)) {
            return Some(buffer.clone());
        }
        if bytes.len().next_multiple_of(4)
            > self.device.limits().max_storage_buffer_binding_size as usize
        {
            return None;
        }
        self.reserve(bytes.len().next_multiple_of(4))?;
        let buffer = self.upload("NCF brush tone", bytes)?;
        let source = (Arc::downgrade(bytes), buffer.clone());
        sources.insert(Arc::as_ptr(bytes), source);
        Some(buffer)
    }

    /// None leaves the complete mark to the raster painter. Never split a
    /// crossing between painters or composite a partially computed mark.
    pub(super) fn cover(&self, mark: &Laid<'_>, area: IRect, matrix: &Matrix) -> Option<Image> {
        // Callers applying DstIn need an actual image to clear existing
        // paint. Keep their raster fallback when there is no texture.
        match self.resolve(mark, area, matrix)? {
            Coverage::Empty => None,
            Coverage::Mask(mask) => Some(mask),
        }
    }

    fn resolve(&self, mark: &Laid<'_>, area: IRect, matrix: &Matrix) -> Option<Coverage> {
        // The rounding and edge conventions match Skia's ARM64 raster pipeline.
        if !cfg!(all(target_os = "macos", target_arch = "aarch64"))
            || matrix.has_perspective()
            || !mark.can_compute()
        {
            return None;
        }
        self.pipeline()?;
        let size = [area.width() as u32, area.height() as u32];
        let [width, height] = size;
        let stride = width.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let limit = self
            .remaining
            .get()
            .min(self.device.limits().max_storage_buffer_binding_size as usize);
        if stride as usize * height as usize > limit {
            return None;
        }
        // Compose in SkCanvas order and precision. Defer allocating the
        // raster scratch until we know the whole mark can use compute.
        let transform = mask_transform(area, matrix);
        let ctm = transform.to_m33();
        if !covers_layer(mark, &ctm, area) {
            return None;
        }
        let key = Key::new(mark, &ctm, size, self.recorder.is_none());
        if let Some((image, charge)) = key
            .as_ref()
            .and_then(|key| self.kept.masks.borrow_mut().find(key))
        {
            // Keep the same source and scratch reservations as a fresh
            // dispatch. A hit must not change a later mark's fallback.
            if charge > self.remaining.get() {
                return None;
            }
            // A mask with a key shows a single artwork.
            let Tone::Bent(ribbons) = &mark.mark.tone else {
                return None;
            };
            self.source(&ribbons.first()?.artwork)?;
            self.reserve(charge)?;
            self.uploads.skip(charge);
            return Some(Coverage::Mask(image));
        }
        let passes = mark.passes();
        let first = passes.first()?.artwork;
        let inverse = ctm.invert()?;
        let mut bins = Bins::new(size, limit);
        // The fringe can supply a sample only if *every* body missed.
        for fringe in [false, true] {
            for (index, pass) in passes.iter().enumerate() {
                let mesh = if fringe {
                    let Some(mesh) = &pass.fringe else { continue };
                    mesh
                } else {
                    &pass.body
                };
                bins.add(mesh, &ctm, &inverse, index as u32 | ((fringe as u32) << 1))?;
            }
        }
        let Some((triangles, tiles)) = bins.finish(first.size(), stride) else {
            return Some(Coverage::Empty);
        };
        let copies = if self.recorder.is_some() { 1 } else { 2 };
        let bytes = triangles.len() * 64 + tiles.len() * 4 + copies * (stride * height) as usize;
        if bytes > self.remaining.get() {
            return None;
        }
        let original = self.source(first)?;
        let reveal = if let Some(limited) = passes.get(1) {
            self.source(limited.artwork)?
        } else {
            original.clone()
        };
        self.reserve(bytes)?;
        let mask = self.footprint(mark, area, &transform, &tiles)?;
        let image = self.record(size, stride, &triangles, &tiles, mask, [&original, &reveal])?;
        if let Some(key) = key {
            self.kept.masks.borrow_mut().insert(
                key,
                image.clone(),
                bytes,
                (stride * height) as usize,
            );
        }
        Some(Coverage::Mask(image))
    }

    fn record(
        &self,
        [width, height]: [u32; 2],
        stride: u32,
        triangles: &[[u32; 16]],
        tiles: &[u32],
        mask: Region,
        sources: [&wgpu::Buffer; 2],
    ) -> Option<Image> {
        let pipeline = self.pipeline()?;
        let triangles = self.input("brush triangles", bytemuck::cast_slice(triangles))?;
        let tiles = self.input("brush tiles", bytemuck::cast_slice(tiles))?;
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("NCF tonal coverage"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[0, 1, 2, 3, 4].map(|binding| wgpu::BindGroupEntry {
                binding,
                resource: match binding {
                    0 => triangles.binding(),
                    1 => tiles.binding(),
                    2 => mask.binding(),
                    _ => sources[binding as usize - 3].as_entire_binding(),
                },
            }),
        });
        let Some(recorder) = self.recorder else {
            return self.read_plane_mask([width, height], stride, &group, &mask.buffer);
        };
        let extent = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("NCF tonal mask"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let image = graphite::wgpu::images::wrap_texture(
            &mut recorder.borrow_mut(),
            &texture,
            ColorType::Alpha8,
            AlphaType::Premul,
            None,
        )?;
        self.pending.borrow_mut().push(Dispatch {
            group,
            mask,
            texture,
            stride,
        });
        if self.pending.borrow().len() >= SUBMIT_MASKS {
            self.flush();
        }
        Some(image)
    }

    /// Only the packed coverage crosses back to the CPU. Leave the paint
    /// layer untouched until the entire mask is available for DstIn.
    fn read_plane_mask(
        &self,
        [width, height]: [u32; 2],
        stride: u32,
        group: &wgpu::BindGroup,
        mask: &wgpu::Buffer,
    ) -> Option<Image> {
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("NCF plane coverage readback"),
            size: mask.size(),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(self.pipeline()?);
            pass.set_bind_group(0, group, &[]);
            pass.dispatch_workgroups(width.div_ceil(TILE), height.div_ceil(TILE), 1);
        }
        encoder.copy_buffer_to_buffer(mask, 0, &buffer, 0, mask.size());
        let submission = self.queue.submit([encoder.finish()]);
        let (tx, rx) = mpsc::sync_channel(1);
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                let _ = tx.send(result);
            });
        if self
            .device
            .poll(wgpu::PollType::Wait {
                submission_index: Some(submission),
                timeout: Some(Duration::from_secs(30)),
            })
            .is_err()
            || !matches!(rx.recv_timeout(Duration::from_secs(1)), Ok(Ok(())))
        {
            // Avoid repeated waits on a failed device for the remaining planes.
            self.remaining.set(0);
            return None;
        }
        let data = Data::new_copy(&buffer.slice(..).get_mapped_range().ok()?);
        buffer.unmap();
        let info = ImageInfo::new(
            (width as i32, height as i32),
            ColorType::Alpha8,
            AlphaType::Premul,
            None,
        );
        let image = images::raster_from_data(&info, data, stride as usize)?;
        #[cfg(test)]
        PLANE_MASKS.set(PLANE_MASKS.get() + 1);
        Some(image)
    }

    fn footprint(
        &self,
        mark: &Laid<'_>,
        area: IRect,
        transform: &M44,
        tiles: &[u32],
    ) -> Option<Region> {
        let stride = tiles[2] as usize * 4;
        let mut surface = surfaces::raster_n32_premul(area.size())?;
        let canvas = surface.canvas();
        canvas.set_matrix(transform);
        // Keep Skia's exact antialiasing. The shader combines this one
        // white footprint with the resolved tone just once, like DstIn.
        canvas.draw_path(
            &mark.footprint,
            Paint::default()
                .set_color(Color::WHITE)
                .set_anti_alias(true),
        );
        let pixels = surface.peek_pixels()?;
        let bytes = pixels.bytes()?;
        self.upload_coverage(stride * area.height() as usize, |dst| {
            pack_coverage(dst, bytes, pixels.row_bytes(), tiles)
        })
    }
}

// The CPU painter uses a bounded saveLayer. Its 0.001 inset before
// rounding can drop a row or change the local origin. Keep that path
// when drawing in the full scratch would change the mask's grid.
fn covers_layer(mark: &Laid<'_>, ctm: &Matrix, area: IRect) -> bool {
    let layer: IRect = ctm
        .map_rect(mark.bounds)
        .0
        .with_inset((0.001, 0.001))
        .round_out();
    layer.left <= 0
        && layer.top <= 0
        && layer.right >= area.width()
        && layer.bottom >= area.height()
}

fn mask_transform(area: IRect, matrix: &Matrix) -> M44 {
    let mut transform = M44::default();
    if area.left != 0 || area.top != 0 {
        transform.pre_translate(-area.left as f32, -area.top as f32, None);
    }
    if !matrix.is_identity() {
        transform.pre_concat(&M44::from(matrix));
    }
    transform
}

/// Adjacent equal offsets mean this tile has neither body nor fringe.
/// The shader resolves those pixels to zero regardless of the footprint.
/// Copy only runs of occupied tiles, initializing gaps and stride padding once.
fn pack_coverage(
    mut out: wgpu::WriteOnly<'_, [u8]>,
    pixels: &[u8],
    row_bytes: usize,
    tiles: &[u32],
) {
    let [width, height, words, columns] =
        [tiles[0], tiles[1], tiles[2], tiles[3]].map(|n| n as usize);
    let stride = words * 4;
    let tile = TILE as usize;
    for (band, top) in (0..height).step_by(tile).enumerate() {
        let offsets = &tiles[HEADER + band * columns..][..=columns];
        let bottom = (top + tile).min(height);
        let mut col = 0;
        while col < columns {
            let start = col * tile;
            let empty = offsets[col] == offsets[col + 1];
            col += 1;
            while col < columns && (offsets[col] == offsets[col + 1]) == empty {
                col += 1;
            }
            let end = (col * tile).min(width);
            for y in top..bottom {
                let at = y * stride;
                let mut dst = out.slice(at + start..at + end);
                if empty {
                    dst.fill(0);
                } else {
                    let row = &pixels[y * row_bytes + 4 * start..y * row_bytes + 4 * end];
                    dst.write_iter(row.chunks_exact(4).map(|rgba| rgba[3]));
                }
            }
        }
        for y in top..bottom {
            out.slice(y * stride + width..(y + 1) * stride).fill(0);
        }
    }
}

// Triangle words are the nine fixed-point scan parameters, flags, then
// the six affine coefficients of the device-to-texture transformation.
struct Bins {
    size: [u32; 2],
    limit: usize,
    triangles: Vec<[u32; 16]>,
    counts: Vec<u32>,
    entries: Vec<(u32, u32)>,
}

impl Bins {
    fn new(size: [u32; 2], limit: usize) -> Self {
        let [cols, rows] = size.map(|n| n.div_ceil(TILE));
        Self {
            size,
            limit,
            triangles: Vec::new(),
            counts: vec![0; (cols * rows) as usize],
            entries: Vec::new(),
        }
    }

    fn add(&mut self, mesh: &Mesh, ctm: &Matrix, inverse: &Matrix, flags: u32) -> Option<()> {
        // Bound the transformed copy even for a dense offscreen mesh.
        // Keep triangles together and preserve Skia's four-point batches.
        const GROUP: usize = 3 * 128;
        let mut device = [Point::default(); GROUP];
        for (pos, uv) in mesh.positions.chunks(GROUP).zip(mesh.texs.chunks(GROUP)) {
            let mapped = &mut device[..pos.len()];
            ctm.map_points(mapped, pos);
            self.add_mapped(mapped, pos, uv, inverse, flags)?;
        }
        Some(())
    }

    fn add_mapped(
        &mut self,
        device: &[Point],
        local: &[Point],
        texs: &[Point],
        inverse: &Matrix,
        flags: u32,
    ) -> Option<()> {
        let cols = self.size[0].div_ceil(TILE);
        for ((points, pos), uv) in device
            .chunks_exact(3)
            .zip(local.chunks_exact(3))
            .zip(texs.chunks_exact(3))
        {
            let edges = edges::setup([points[0], points[1], points[2]])?;
            let Some([x0, y0, x1, y1]) = edges::bounds(&edges, self.size) else {
                continue;
            };
            let Some(map) = affine::texture_map(pos, uv, inverse) else {
                continue;
            };
            if !map.iter().all(|v| v.is_finite()) {
                return None;
            }
            let index = self.triangles.len();
            let mut triangle = [0; 16];
            triangle[..9].copy_from_slice(bytemuck::cast_slice(&edges));
            triangle[9] = flags;
            triangle[10..].copy_from_slice(&map.map(f32::to_bits));
            if (index + 1) * 64 > self.limit {
                return None;
            }
            self.triangles.push(triangle);
            let right = x1.div_ceil(TILE);
            let bottom = y1.div_ceil(TILE);
            for y in y0 / TILE..bottom {
                // Long diagonal slivers need only the touched columns of each band.
                let columns = if right - x0 / TILE > 2 && bottom - y0 / TILE > 1 {
                    let Some([start, _, end, _]) =
                        edges::band(&edges, self.size, y * TILE, (y + 1) * TILE)
                    else {
                        continue;
                    };
                    start / TILE..end.div_ceil(TILE)
                } else {
                    x0 / TILE..right
                };
                let total = self.entries.len() + columns.len();
                if total > MAX_TILE_REFERENCES
                    || (HEADER + self.counts.len() + 1 + total) * 4 > self.limit
                {
                    return None;
                }
                for x in columns {
                    let tile = y * cols + x;
                    let count = &mut self.counts[tile as usize];
                    if *count >= MAX_PER_TILE {
                        return None;
                    }
                    self.entries.push((tile, index as u32));
                    *count += 1;
                }
            }
        }
        Some(())
    }

    /// None means no triangle survived. All rejection checks happen in add.
    fn finish(mut self, [w, h]: [u32; 2], stride: u32) -> Option<(Vec<[u32; 16]>, Vec<u32>)> {
        if self.triangles.is_empty() {
            return None;
        }
        let mut tiles = vec![0; HEADER + self.counts.len() + 1 + self.entries.len()];
        tiles[..HEADER].copy_from_slice(&[
            self.size[0],
            self.size[1],
            stride / 4,
            self.size[0].div_ceil(TILE),
            w,
            h,
        ]);
        // Offsets are relative to the shader's indices array, after the
        // header. Prefix sums preserve insertion order within each tile.
        let mut start = (self.counts.len() + 1) as u32;
        for (idx, count) in self.counts.iter_mut().enumerate() {
            tiles[HEADER + idx] = start;
            let len = *count;
            *count = start;
            start += len;
        }
        tiles[HEADER + self.counts.len()] = start;
        for (tile, index) in self.entries {
            let at = &mut self.counts[tile as usize];
            tiles[HEADER + *at as usize] = index;
            *at += 1;
        }
        Some((self.triangles, tiles))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::{
        ncf::samples::{Stroke, coverage},
        skia::Kept,
    };

    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    #[test]
    fn compute_matches_stretch_mask_at_every_pixel() -> anyhow::Result<()> {
        use crate::{RenderBackend, RenderPainter};
        use skia_safe::Point;

        let mut gpu =
            crate::render::gpu::Gpu::new_for_backend(RenderBackend::Metal, RenderPainter::Gpu)?;
        let art = coverage(|x, y| {
            if y == 0 || y == 19 {
                0
            } else {
                (x * 37 + y * 61) as u8
            }
        });
        for reveal in [None, Some([0., 0.92])] {
            let mark = Stroke {
                ends: [0., 12.],
                reveal,
                ..Stroke::new(&art, "M10 60H110M50 10L70 120Q140 120 115 45", 20.)
            };
            let (mark, kept) = (mark.mark(None), Kept::default());
            let mark = Laid::new(&mark, &kept);
            for (rotation, scale) in [(0., (1., 1.)), (17., (1., 1.)), (-28., (0.85, 1.25))] {
                let mut reference = None;
                let (texture, _) =
                    gpu.skia_for_test()
                        .paint_srgb([151, 143], [0; 2], |canvas, batch| {
                            canvas.translate((-3.25, 1.75));
                            canvas.scale(scale);
                            canvas.rotate(rotation, Some(Point::new(75., 70.)));
                            let matrix = canvas.local_to_device_as_3x3();
                            let area = IRect::intersect(
                                &matrix.map_rect(mark.bounds).0.round_out(),
                                &canvas.device_clip_bounds().unwrap(),
                            )
                            .unwrap();
                            reference = Some(mark.cpu_mask(area, &matrix)?);
                            let mask = batch
                                .cover(&mark, area, &matrix)
                                .expect("this case must run the compute shader");
                            canvas.reset_matrix();
                            canvas.draw_image(&mask, (0., 0.), None);
                            Ok(())
                        })?;
                let pixels = gpu.read_texture(&texture)?;
                let reference = reference.unwrap();
                let alpha = reference.peek_pixels().unwrap();
                for (y, row) in alpha.bytes().unwrap().chunks(alpha.row_bytes()).enumerate() {
                    for (x, &a) in row[..alpha.width() as usize].iter().enumerate() {
                        assert_eq!(
                            pixels[(151 * y + x) * 4 + 3],
                            a,
                            "rotation {rotation} at {x},{y}"
                        );
                    }
                }
            }
        }
        Ok(())
    }

    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    #[test]
    fn a_gap_between_contours_needs_no_solid_or_mask() -> anyhow::Result<()> {
        use crate::{RenderBackend, RenderPainter};

        let mut gpu =
            crate::render::gpu::Gpu::new_for_backend(RenderBackend::Metal, RenderPainter::Gpu)?;
        let art = coverage(|_, _| 255);
        // Both centerlines span the width. Their combined bounds contain
        // the viewport, but neither stroke reaches it, even with the fringe.
        let mark = Stroke::new(&art, "M-24 -20H120 M-24 84H120", 8.).mark(None);
        let kept = Kept::default();
        let mark = Laid::new(&mark, &kept);
        let area = IRect::from_wh(96, 64);
        let matrix = Matrix::new_identity();
        let reference = mark.cpu_mask(area, &matrix)?;
        assert!(
            reference
                .peek_pixels()
                .unwrap()
                .bytes()
                .unwrap()
                .iter()
                .all(|&v| v == 0)
        );
        let (texture, _) = gpu
            .skia_for_test()
            .paint_srgb([96, 64], [0; 2], |canvas, batch| {
                canvas.clear(Color::BLUE);
                assert!(matches!(
                    batch.resolve(&mark, area, &matrix),
                    Some(Coverage::Empty)
                ));
                assert!(mark.draw_solid(canvas, &mut Some(batch), &Paint::default()));
                assert!(batch.pending.borrow().is_empty());
                assert!(batch.sources.borrow().is_empty());
                assert_eq!(batch.remaining.get(), BATCH_BYTES);
                // A rejected attempt still owes the caller the CPU path.
                batch.remaining.set(0);
                assert!(!mark.draw_solid(canvas, &mut Some(batch), &Paint::default()));
                Ok(())
            })?;
        assert!(
            gpu.read_texture(&texture)?
                .chunks_exact(4)
                .all(|p| p == [0, 0, 255, 255])
        );
        Ok(())
    }

    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    #[test]
    fn triangles_are_only_cut_for_a_miss_or_fallback() -> anyhow::Result<()> {
        use crate::{RenderBackend, RenderPainter, render::ncf::BrushLayouts};

        let mut gpu =
            crate::render::gpu::Gpu::new_for_backend(RenderBackend::Metal, RenderPainter::Gpu)?;
        let art = coverage(|x, y| (x * 7 + y * 13) as u8);
        let stroke = Stroke::new(&art, "M-16 8H128", 20.);
        let layouts = BrushLayouts::default();
        let area = IRect::from_wh(80, 16);
        let matrix = Matrix::new_identity();
        let mask = Laid::new(&stroke.mark(None), &Kept::default()).cpu_mask(area, &matrix)?;
        let expected = mask.peek_pixels().unwrap();
        let render =
            |gpu: &mut crate::render::gpu::Gpu, first: bool, limited: bool| -> anyhow::Result<_> {
                let (texture, _) =
                    gpu.skia_for_test()
                        .paint_srgb([80, 16], [0; 2], |canvas, batch| {
                            let mark = stroke.mark(Some(&layouts));
                            let mark = Laid::new(&mark, batch.kept);
                            if limited {
                                batch.remaining.set(0);
                            }
                            mark.draw(canvas, Some(batch))?;
                            assert_eq!(mark.passes.get().is_some(), first || limited);
                            assert_eq!(batch.pending.borrow().len(), usize::from(first));
                            Ok(())
                        })?;
                let pixels = gpu.read_texture(&texture)?;
                assert!(
                    pixels.chunks_exact(4).map(|p| p[3]).eq(expected
                        .bytes()
                        .unwrap()
                        .iter()
                        .copied())
                );
                Ok(())
            };
        render(&mut gpu, true, false)?;
        render(&mut gpu, false, false)?;
        render(&mut gpu, false, true)?;
        render(&mut gpu, false, false)?;
        gpu.clear_ncf_caches();
        render(&mut gpu, true, false)?;
        Ok(())
    }

    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    #[test]
    fn retained_stretch_uses_exact_device_grid_and_original_work_limits() -> anyhow::Result<()> {
        use crate::{RenderBackend, RenderPainter, render::ncf::BrushLayouts};

        let mut gpu =
            crate::render::gpu::Gpu::new_for_backend(RenderBackend::Metal, RenderPainter::Gpu)?;
        let art = coverage(|x, y| (x * 13 + y * 71) as u8);
        let replacement = coverage(|_, _| 91);
        let layouts = BrushLayouts::default();
        let draw = |gpu: &mut crate::render::gpu::Gpu,
                    source: &Pixels,
                    dx: f32,
                    width: i32,
                    pixel: f32,
                    hit: bool|
         -> anyhow::Result<_> {
            let stroke = Stroke {
                pixel,
                ..Stroke::new(source, "M8 22H112", 20.)
            };
            let area = IRect::from_xywh(16 + dx.floor() as i32, 16, width, 12);
            let matrix = Matrix::translate((dx, 0.));
            let mut remaining = 0;
            let (texture, _) =
                gpu.skia_for_test()
                    .paint_srgb([width as u32, 12], [0; 2], |canvas, batch| {
                        let mark = stroke.mark(Some(&layouts));
                        let mark = Laid::new(&mark, batch.kept);
                        let image = batch
                            .cover(&mark, area, &matrix)
                            .expect("eligible coverage");
                        assert_eq!(batch.pending.borrow().len(), usize::from(!hit));
                        remaining = batch.remaining.get();
                        assert!(remaining < BATCH_BYTES);
                        batch.remaining.set(0);
                        assert!(batch.cover(&mark, area, &matrix).is_none());
                        canvas.draw_image(&image, (0., 0.), None);
                        Ok(())
                    })?;
            // Independently regenerate coverage on a fresh CPU surface.
            let reference =
                Laid::new(&stroke.mark(None), &Kept::default()).cpu_mask(area, &matrix)?;
            let rgba = gpu.read_texture(&texture)?;
            let alpha: Vec<_> = rgba.chunks_exact(4).map(|p| p[3]).collect();
            assert_eq!(alpha, reference.peek_pixels().unwrap().bytes().unwrap());
            Ok((alpha, remaining))
        };
        let original = draw(&mut gpu, &art, 0., 80, 1., false)?;
        // Integer motion that shifts the mask and the geometry equally is exact.
        assert_eq!(original, draw(&mut gpu, &art, 5., 80, 1., true)?);
        assert_ne!(original.0, draw(&mut gpu, &art, 5.5, 80, 1., false)?.0);
        draw(&mut gpu, &art, 0., 79, 1., false)?;
        draw(&mut gpu, &art, 0., 80, 2., false)?;
        let changed = draw(&mut gpu, &replacement, 0., 80, 1., false)?;
        assert!(changed.0.iter().all(|&x| x == 91));
        assert_eq!(original, draw(&mut gpu, &art, 0., 80, 1., true)?);
        let failed = gpu
            .skia_for_test()
            .paint_srgb([80, 12], [0; 2], |_, batch| {
                let mark = Stroke::new(&art, "M8 22H112", 20.).mark(Some(&layouts));
                let mark = Laid::new(&mark, batch.kept);
                let area = IRect::from_xywh(16, 16, 80, 12);
                let matrix = Matrix::translate((0.25, 0.));
                assert!(batch.cover(&mark, area, &matrix).is_some());
                assert_eq!(batch.pending.borrow().len(), 1);
                anyhow::bail!("discard an unsubmitted mask")
            });
        assert!(failed.is_err());
        draw(&mut gpu, &art, 0.25, 80, 1., false)?;
        assert_eq!(original, draw(&mut gpu, &art, 0., 80, 1., false)?);
        gpu.clear_ncf_caches();
        assert_eq!(original, draw(&mut gpu, &art, 0., 80, 1., false)?);
        Ok(())
    }

    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    #[test]
    fn early_dispatch_keeps_limits_and_discards_failed_drawings() -> anyhow::Result<()> {
        use crate::{RenderBackend, RenderPainter, render::ncf::BrushLayouts};

        let art = coverage(|x, y| (x * 59 + y * 31) as u8);
        let stroke = Stroke::new(&art, "M8 22H112", 20.);
        let layouts = BrushLayouts::default();
        let area = IRect::from_xywh(16, 16, 24, 8);
        let mut gpu =
            crate::render::gpu::Gpu::new_for_backend(RenderBackend::Metal, RenderPainter::Gpu)?;
        let shift = |i: usize| Matrix::translate((i as f32 / (2 * SUBMIT_MASKS) as f32, 0.));

        // Leave a final, unsubmitted mask behind on the failed attempt.
        // The retry must record both the submitted and pending work anew.
        let size = [24, 8 * (SUBMIT_MASKS as u32 + 1)];
        for abort in [true, false] {
            let result = gpu
                .skia_for_test()
                .paint_srgb(size, [0; 2], |canvas, batch| {
                    let mark = stroke.mark(Some(&layouts));
                    let mark = Laid::new(&mark, batch.kept);
                    let mut before = BATCH_BYTES;
                    for i in 0..=SUBMIT_MASKS {
                        let image = batch.cover(&mark, area, &shift(i)).unwrap();
                        assert_eq!(batch.pending.borrow().len(), (i + 1) % SUBMIT_MASKS);
                        assert_eq!(batch.sources.borrow().len(), 1);
                        assert!(batch.remaining.get() < before);
                        before = batch.remaining.get();
                        canvas.draw_image(&image, (0., (8 * i) as f32), None);
                    }
                    if abort {
                        anyhow::bail!("discard after first submission");
                    }
                    // A hit against the first submission still consumes its reservation.
                    assert!(batch.cover(&mark, area, &shift(0)).is_some());
                    assert!(batch.remaining.get() < before);
                    assert_eq!(batch.pending.borrow().len(), 1);
                    Ok(())
                });
            if abort {
                assert!(result.is_err());
                continue;
            }
            let (texture, _) = result?;
            let rgba = gpu.read_texture(&texture)?;
            let (fresh, kept) = (stroke.mark(None), Kept::default());
            let fresh = Laid::new(&fresh, &kept);
            for (i, rows) in rgba.chunks_exact(24 * 8 * 4).enumerate() {
                let expected = fresh.cpu_mask(area, &shift(i))?;
                let actual: Vec<_> = rows.chunks_exact(4).map(|p| p[3]).collect();
                assert_eq!(
                    actual,
                    expected.peek_pixels().unwrap().bytes().unwrap(),
                    "mask {i}"
                );
            }
        }
        Ok(())
    }

    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    #[test]
    fn small_plane_reuses_the_clear_layer_without_changing_luma() -> anyhow::Result<()> {
        use crate::{RenderBackend, RenderPainter};
        use skia_safe::{BlendMode, Color4f, ColorSpace, canvas::SaveLayerRec};

        let art = coverage(|x, y| (x * 37 + y * 19) as u8);
        let mark = Stroke::new(&art, "M-23 12L77 60H14L62 11 M41 8Q21 32 73 43", 13.).mark(None);
        let kept = Kept::default();
        let mark = Laid::new(&mark, &kept);
        let mut gpu =
            crate::render::gpu::Gpu::new_for_backend(RenderBackend::Metal, RenderPainter::Gpu)?;
        gpu.skia_for_test()
            .paint_srgb([96, 72], [0; 2], |_, outer| {
                let batch = outer.for_raster_planes();
                for offset in [(0., 0.), (18.25, -3.125), (39.5, 12.)] {
                    let draw = |direct| {
                        crate::render::path::rasterize_in(
                            [96, 72],
                            [0; 2],
                            Some(ColorSpace::new_srgb()),
                            |c| {
                                c.clear(Color::from_argb(173, 49, 157, 211));
                                c.translate(offset);
                                let mut bottom = Paint::default();
                                bottom.set_color4f(
                                    Color4f::new(83. / 255., 1., 29. / 255., 171. / 255.),
                                    None,
                                );
                                let mut inside = Paint::default();
                                inside.set_blend_mode(BlendMode::DstIn);
                                let state =
                                    c.save_layer(&SaveLayerRec::default().bounds(&mark.bounds));
                                if direct {
                                    let src = batch.first_solid(c, bottom);
                                    assert!(mark.apply_full_mask(
                                        c,
                                        &mut Some(&batch),
                                        &src,
                                        &inside
                                    ));
                                } else {
                                    c.draw_paint(&bottom);
                                    c.save_layer(
                                        &SaveLayerRec::default()
                                            .bounds(&mark.bounds)
                                            .paint(&inside),
                                    );
                                    mark.draw(c, None)?;
                                }
                                c.restore_to_count(state);
                                Ok(())
                            },
                        )
                    };
                    let reference = draw(false)?;
                    let actual = draw(true)?;
                    assert!(actual.rgba == reference.rgba, "shift {offset:?}");
                }
                assert_eq!(batch.remaining.get(), BATCH_BYTES);
                assert!(batch.pending.borrow().is_empty());
                Ok(())
            })?;
        Ok(())
    }

    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    #[test]
    fn raster_plane_matches_before_projection_and_keeps_outer_batch() -> anyhow::Result<()> {
        use crate::graphics::SampleTime;
        use crate::project::FrameRate;
        use crate::render::ncf::Scene;
        use crate::{RenderBackend, RenderPainter};
        use nothing_format::ncf::NcfDocument;
        use std::{path::Path, sync::Arc};

        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../ncf/conformance/brush-strokes/tonal/plane.nothing");
        let xml = r##"<scene width="1181" height="911" background="#376AB1CE">
          <group translate-x="11.25" translate-y="-3.125">
            <shape><path d="M120 96L1020 811H129L981 104"/>
              <stroke stroke-width="76"><brush type="stretch" href="./assets/bristles.png"/>
                <paint><solid color="#D85F79AB"/></paint></stroke>
            </shape>
          </group>
        </scene>"##;
        let scene = Scene::prepare(
            Arc::new(NcfDocument::parse(path, xml.to_owned())?),
            Arc::default(),
            &mut |_| unreachable!(),
            &mut |_| {},
        )?;
        // A mask is kept only for strips that outlive their picture.
        let described = Default::default();
        let picture = scene.describe(
            [1181, 911].into(),
            true,
            (SampleTime::at(0, None, 0), FrameRate(24, 1)),
            &described,
            None,
        )?;
        let draw = |canvas: &Canvas, batch: Option<&BrushBatch<'_>>| {
            let fresh = Kept::default();
            let kept = batch.map_or(&fresh, |batch| batch.kept);
            crate::render::skia::paint(canvas, kept, batch, &picture)
        };
        let raster = |batch: Option<&BrushBatch<'_>>, nested: bool| {
            crate::render::path::rasterize_in(
                picture.size,
                [0; 2],
                Some(skia_safe::ColorSpace::new_srgb()),
                |c| {
                    if nested {
                        let bounds = skia_safe::Rect::from_xywh(11., 13., 1160., 887.);
                        let state = c.save_layer(
                            &skia_safe::canvas::SaveLayerRec::default().bounds(&bounds),
                        );
                        let result = draw(c, batch);
                        c.restore_to_count(state);
                        result
                    } else {
                        draw(c, batch)
                    }
                },
            )
        };
        let reference = raster(None, false)?;
        let nested = raster(None, true)?;
        let mut gpu =
            crate::render::gpu::Gpu::new_for_backend(RenderBackend::Metal, RenderPainter::Gpu)?;
        gpu.skia_for_test()
            .paint_srgb(reference.size, [0; 2], |canvas, outer| {
                draw(canvas, Some(outer))?;
                let remaining = outer.remaining.get();
                assert_eq!(outer.pending.borrow().len(), 1);
                let planes = outer.for_raster_planes();
                for (offset, exhausted, readbacks, expected) in [
                    (false, false, 1, &reference),
                    (false, false, 0, &reference),
                    (true, false, 0, &nested),
                    (false, true, 0, &reference),
                ] {
                    if exhausted {
                        planes.remaining.set(0);
                    }
                    PLANE_MASKS.set(0);
                    let actual = raster(Some(&planes), offset)?;
                    assert_eq!(PLANE_MASKS.get(), readbacks);
                    assert_eq!(actual.rgba.len(), expected.rgba.len());
                    assert_eq!(
                        actual
                            .rgba
                            .iter()
                            .zip(&expected.rgba)
                            .position(|(a, b)| a != b),
                        None
                    );
                    assert_eq!(outer.remaining.get(), remaining);
                    assert_eq!(outer.pending.borrow().len(), 1);
                }
                Ok(())
            })?;
        Ok(())
    }

    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    #[test]
    fn large_plane_mask_preserves_every_projected_pixel() -> anyhow::Result<()> {
        use crate::graphics::SampleTime;
        use crate::project::FrameRate;
        use crate::render::ncf::Scene;
        use crate::{RenderBackend, RenderPainter};
        use nothing_format::ncf::NcfDocument;
        use std::{path::Path, sync::Arc};

        // The transformed stripe crosses the plane edges. The small foreground
        // stroke overlaps it but stays below the compute threshold.
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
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
        let scene = Scene::prepare(
            Arc::new(NcfDocument::parse(path, xml.to_owned())?),
            Arc::default(),
            &mut |_| unreachable!(),
            &mut |_| {},
        )?;
        let mut gpu =
            crate::render::gpu::Gpu::new_for_backend(RenderBackend::Metal, RenderPainter::Gpu)?;
        let picture = scene.describe(
            [832, 640].into(),
            true,
            (SampleTime::at(0, None, 0), FrameRate(24, 1)),
            &Default::default(),
            None,
        )?;
        let mut render = |compute: bool| -> anyhow::Result<Vec<u8>> {
            PLANE_MASKS.set(0);
            let (texture, _) =
                gpu.skia_for_test()
                    .paint_srgb(picture.size, [0; 2], |canvas, batch| {
                        let compute = compute.then_some(batch);
                        crate::render::skia::paint(canvas, batch.kept, compute, &picture)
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

    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    #[test]
    fn only_a_full_device_mask_can_replace_the_coverage_layer() -> anyhow::Result<()> {
        use crate::graphics::SampleTime;
        use crate::project::FrameRate;
        use crate::render::{ncf::Scene, skia::mark::LAYERS};
        use crate::{RenderBackend, RenderPainter};
        use nothing_format::ncf::NcfDocument;
        use std::{path::Path, sync::Arc};

        let mut gpu =
            crate::render::gpu::Gpu::new_for_backend(RenderBackend::Metal, RenderPainter::Gpu)?;
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../ncf/conformance/brush-strokes/layers.nothing");
        let stroke = r##"<scene width="96" height="64">
            <group translate-x="0.25"><shape>
              <line x1="16" y1="32" x2="80" y2="32"/>
              <stroke stroke-width="12">
                <brush type="stretch" href="./tonal/assets/even.png"/>
                <paint><solid color="#FF000080"/></paint>
              </stroke>
            </shape></group>
        </scene>"##;
        let mut render =
            |xml: &str, exhausted: bool, layers: usize, layered: bool| -> anyhow::Result<Vec<u8>> {
                let scene = Scene::prepare(
                    Arc::new(NcfDocument::parse(&path, xml.to_owned())?),
                    Arc::default(),
                    &mut |path| NcfDocument::parse(path, stroke.to_owned()).map(Arc::new),
                    &mut |_| {},
                )?;
                let picture = scene.describe(
                    [96, 64].into(),
                    true,
                    (SampleTime::at(0, None, 0), FrameRate(24, 1)),
                    &Default::default(),
                    None,
                )?;
                LAYERS.set(0);
                let (texture, _) =
                    gpu.skia_for_test()
                        .paint_srgb(picture.size, [0; 2], |canvas, batch| {
                            batch.layered_solids.set(layered);
                            if exhausted {
                                batch.remaining.set(0);
                            }
                            crate::render::skia::paint(canvas, batch.kept, Some(batch), &picture)?;
                            assert_eq!(batch.pending.borrow().len(), usize::from(!exhausted));
                            Ok(())
                        })?;
                assert_eq!(LAYERS.get(), layers, "{xml}");
                gpu.read_texture(&texture)
            };
        // Keep exercising the original one- and two-layer paths even
        // on devices where the solid shader can avoid both.
        let mut draw = |xml: &str, exhausted, layers| render(xml, exhausted, layers, true);
        // A transparent second paint keeps the original two-layer path.
        let stacked = |xml: &str| {
            xml.replace(
                "</stroke>",
                r##"<paint><solid color="#00000000"/></paint></stroke>"##,
            )
        };
        let direct = draw(stroke, false, 1)?;
        let center = (32 * 96 + 48) * 4;
        assert_eq!(direct[center..center + 4], [64, 0, 0, 64]);
        assert_eq!(direct[..4], [0; 4]);
        assert_eq!(direct, draw(&stacked(stroke), false, 2)?);
        assert_eq!(direct, draw(stroke, true, 2)?);
        for xml in [
            stroke.replace(r#"x1="16""#, r#"x1="-16""#),
            stroke.replace("</group>", r#"<filter><blur sigma="1"/></filter></group>"#),
        ] {
            assert_eq!(draw(&xml, false, 2)?, draw(&stacked(&xml), false, 2)?);
        }
        // An enclosing filter also governs a referenced picture.
        let nested = r#"<scene width="96" height="64" frame-rate="24">
            <group>
              <sequence href="child.nothing" begin="0s" dur="1s" source-start="0s"/>
              <filter><blur sigma="1"/></filter>
            </group>
        </scene>"#;
        assert_eq!(draw(nested, false, 2)?, draw(nested, true, 2)?);
        assert_eq!(direct, render(stroke, false, 0, false)?);
        assert_eq!(direct, render(stroke, true, 2, false)?);
        assert_eq!(direct, render(&stacked(stroke), false, 2, false)?);
        assert_eq!(
            render(nested, false, 2, false)?,
            render(nested, true, 2, false)?
        );
        let overlap = stroke.replace("#FF000080", "#5984FAAD").replace(
            r#"<group translate-x="0.25">"#,
            r##"<group translate-x="0.25" opacity="0.73">
                    <shape><path d="M5 1H65V51H5Z"/>
                    <fill><paint><solid color="#FF661196"/></paint></fill></shape>"##,
        );
        for case in [
            overlap.clone(),
            overlap.replace(r#"x1="16""#, r#"x1="-16""#),
            overlap.replace(r#"translate-x="0.25""#, r#"translate-x="0.25" rotate="12""#),
        ] {
            let original = render(&stacked(&case), false, 2, false)?;
            assert_eq!(original, render(&case, false, 0, false)?);
            assert_eq!(original, render(&case, true, 2, false)?);
        }
        Ok(())
    }

    #[test]
    fn deferred_mask_transform_matches_the_raster_canvas() {
        let mut surface = surfaces::raster_n32_premul((13, 17)).unwrap();
        for (x, y) in [(0, 0), (92, -31), (-4095, 8191)] {
            let area = IRect::from_xywh(x, y, 13, 17);
            for matrix in [
                Matrix::new_identity(),
                Matrix::translate((-1.25, 0.0001)),
                Matrix::new_all(1.5, 0.13, -91.75, 0.7, 0.99, 32.3, 0., 0., 1.),
            ] {
                let canvas = surface.canvas();
                canvas.reset_matrix();
                canvas.translate((-x as f32, -y as f32));
                canvas.concat(&matrix);
                let reference = canvas.local_to_device_as_3x3();
                let transform = mask_transform(area, &matrix);
                canvas.set_matrix(&transform);
                for actual in [transform.to_m33(), canvas.local_to_device_as_3x3()] {
                    for i in 0..9 {
                        assert_eq!(actual[i].to_bits(), reference[i].to_bits());
                    }
                }
            }
        }
    }

    #[test]
    fn footprint_reads_only_occupied_tiles_and_fills_all_padding() {
        // Two bands with a gap, adjacent tiles, a partial last column
        // and a final empty band with no backing source rows.
        let (width, height, stride) = (27usize, 17usize, 32usize);
        let row_bytes = 4 * width + 8;
        let mut pixels = vec![0; 16 * row_bytes];
        for (y, row) in pixels.chunks_exact_mut(row_bytes).enumerate() {
            for x in 0..width {
                row[x * 4 + 3] = (x + 2 * y + 1) as u8;
            }
        }
        let tiles = [
            27, 17, 8, 4, 1, 1, // header
            13, 14, 14, 15, 16, 16, 17, 17, 17, 17, 17, 17, 17, // offsets
            0, 1, 2, 3,
        ];
        let mut out = vec![255; height * stride];
        pack_coverage(out.as_mut_slice().into(), &pixels, row_bytes, &tiles);
        for (y, row) in out.chunks_exact(stride).enumerate() {
            for (x, &alpha) in row.iter().enumerate() {
                let hit = (y < 8 && (x < 8 || (16..width).contains(&x)))
                    || ((8..16).contains(&y) && (8..16).contains(&x));
                assert_eq!(alpha, if hit { (x + 2 * y + 1) as u8 } else { 0 });
            }
        }
    }

    #[test]
    fn an_empty_diagonal_never_enters_the_mesh_or_tile_lists() {
        let positions = [(0.125, 0.), (0.25, 0.), (8.125, 8.)].map(Point::from);
        assert!(Matrix::poly_to_poly(&positions, &positions).is_some());
        let mesh = Mesh {
            positions: positions.to_vec(),
            texs: positions.to_vec(),
        };
        let m = Matrix::new_identity();
        let mut bins = Bins::new([8, 8], BATCH_BYTES);
        bins.add(&mesh, &m, &m, 0).unwrap();
        assert!(bins.triangles.is_empty() && bins.entries.is_empty());
    }

    #[test]
    fn singular_positions_skip_one_triangle_but_map_overflow_rejects_the_mark() {
        let device = [(0., 0.), (8., 0.), (8., 8.)].map(Point::from);
        let singular = [(0., 0.), (1., 1.), (2., 2.)].map(Point::from);
        let uv = [(0., 0.), (0., 16.), (16., 0.)].map(Point::from);
        let mut bins = Bins::new([8, 8], BATCH_BYTES);
        let identity = Matrix::new_identity();
        bins.add_mapped(&device, &singular, &uv, &identity, 0)
            .unwrap();
        assert!(bins.triangles.is_empty());
        bins.add_mapped(&device, &device, &uv, &identity, 0)
            .unwrap();
        assert_eq!(bins.triangles.len(), 1);
        let inverse = Matrix::scale((f32::MAX, 1.));
        assert!(
            bins.add_mapped(&device, &device, &uv, &inverse, 0)
                .is_none()
        );
    }

    #[test]
    fn diagonal_bins_follow_the_stroke_and_keep_pass_order() {
        let positions = [(0., 0.), (512., 512.), (0., 3.)].map(Point::from).to_vec();
        let mesh = Mesh {
            texs: positions.clone(),
            positions,
        };
        let m = Matrix::new_identity();
        let mut bins = Bins::new([512, 512], BATCH_BYTES);
        for flags in 0..4 {
            bins.add(&mesh, &m, &m, flags).unwrap();
        }
        // The bounding box occupies 4096 tiles, the diagonal at most
        // two tiles per row. A pixel sees bodies before either fringe.
        assert!(bins.entries.len() <= 4 * 2 * 64);
        let (_, data) = bins.finish([1, 1], 512).unwrap();
        let ids = &data[HEADER..];
        assert_eq!(&ids[ids[0] as usize..ids[1] as usize], &[0, 1, 2, 3]);
        assert_eq!(ids[1], ids[2]);
    }

    #[test]
    fn concentrated_overlaps_and_small_buffer_limits_use_the_raster_path() {
        let positions = [(0., 0.), (8., 0.), (8., 8.)].map(Point::from).to_vec();
        let mesh = Mesh {
            texs: positions.clone(),
            positions,
        };
        let m = Matrix::new_identity();
        let mut bins = Bins::new([8, 8], 63);
        assert!(bins.add(&mesh, &m, &m, 0).is_none());
        let mut bins = Bins::new([8, 8], BATCH_BYTES);
        bins.counts[0] = MAX_PER_TILE;
        assert!(bins.add(&mesh, &m, &m, 0).is_none());
    }
}
