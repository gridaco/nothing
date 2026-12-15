//! One compute batch per Graphite drawing. Each mark produces an immutable
//! Alpha8 texture, consumed by the existing paint stack on the same queue.
use super::{BrushLayouts, Mesh, ToneMark, TonePass, edges};
use skia_safe::{
    AlphaType, Color, ColorType, IRect, Image, Matrix, Paint, Point, RoundOut, gpu::graphite,
    surfaces,
};
use std::{
    cell::{Cell, OnceCell, RefCell},
    collections::HashMap,
};
use wgpu::util::DeviceExt;

const TILE: u32 = 8;
const HEADER: usize = 6;
// Bound transient buffers per drawing and candidate checks per workgroup.
// Excess work takes the existing CPU path, without changing stroke limits.
const BATCH_BYTES: usize = 128 << 20;
const MAX_TILE_REFERENCES: usize = 1 << 21;
const MAX_PER_TILE: u32 = 4096;

struct Dispatch {
    group: wgpu::BindGroup,
    mask: wgpu::Buffer,
    texture: wgpu::Texture,
    stride: u32,
}

pub(crate) struct BrushBatch<'a> {
    pub(in crate::render::ncf) layouts: &'a BrushLayouts,
    device: &'a wgpu::Device,
    recorder: &'a RefCell<graphite::Recorder>,
    pipeline: &'a OnceCell<Option<wgpu::ComputePipeline>>,
    pending: RefCell<Vec<Dispatch>>,
    remaining: Cell<usize>,
    // Multiple strokes in the same drawing can sample one immutable tone.
    sources: RefCell<HashMap<u32, wgpu::Buffer>>,
}

impl<'a> BrushBatch<'a> {
    pub(crate) fn new(
        device: &'a wgpu::Device,
        recorder: &'a RefCell<graphite::Recorder>,
        pipeline: &'a OnceCell<Option<wgpu::ComputePipeline>>,
        layouts: &'a BrushLayouts,
    ) -> Self {
        Self {
            device,
            recorder,
            pipeline,
            layouts,
            pending: RefCell::default(),
            remaining: Cell::new(BATCH_BYTES),
            sources: RefCell::default(),
        }
    }

    pub(crate) fn submit(self, queue: &wgpu::Queue) {
        let pending = self.pending.into_inner();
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
                    buffer: &draw.mask,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(draw.stride),
                        rows_per_image: None,
                    },
                },
                draw.texture.as_image_copy(),
                draw.texture.size(),
            );
        }
        queue.submit([encoder.finish()]);
    }

    fn pipeline(&self) -> Option<&wgpu::ComputePipeline> {
        self.pipeline
            .get_or_init(|| {
                let errors = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
                let shader = self
                    .device
                    .create_shader_module(wgpu::ShaderModuleDescriptor {
                        label: Some("NCF tonal coverage"),
                        source: wgpu::ShaderSource::Wgsl(include_str!("tone.wgsl").into()),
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

    fn source(&self, image: &Image) -> Option<wgpu::Buffer> {
        let mut sources = self.sources.borrow_mut();
        let id = image.unique_id();
        if let Some(buffer) = sources.get(&id) {
            return Some(buffer.clone());
        }
        let pixels = image.peek_pixels()?;
        if pixels.row_bytes() != image.width() as usize || pixels.color_type() != ColorType::Gray8 {
            return None;
        }
        let bytes = pixels.bytes()?;
        if bytes.len().next_multiple_of(4)
            > self.device.limits().max_storage_buffer_binding_size as usize
        {
            return None;
        }
        self.reserve(bytes.len().next_multiple_of(4))?;
        let buffer = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("NCF brush tone"),
                usage: wgpu::BufferUsages::STORAGE,
                contents: bytes,
            });
        sources.insert(id, buffer.clone());
        Some(buffer)
    }

    /// None leaves the complete mark to the raster painter. Never split a
    /// crossing between painters or composite a partially computed mark.
    pub(super) fn cover(
        &self,
        mark: &ToneMark<'_>,
        passes: &[TonePass],
        area: IRect,
        matrix: &Matrix,
    ) -> Option<Image> {
        // The rounding and edge conventions match Skia's ARM64 raster pipeline.
        if !cfg!(all(target_os = "macos", target_arch = "aarch64"))
            || matrix.has_perspective()
            || !(1..=2).contains(&passes.len())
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
        let mut surface = surfaces::raster_n32_premul(area.size())?;
        let canvas = surface.canvas();
        canvas.translate((-area.left as f32, -area.top as f32));
        canvas.concat(matrix);
        let ctm = canvas.local_to_device_as_3x3();
        // The CPU painter uses a bounded saveLayer. Its 0.001 inset
        // before rounding can drop a row or change the local origin.
        // Preserve that path when the full scratch would differ.
        let layer: IRect = ctm
            .map_rect(mark.bounds)
            .0
            .with_inset((0.001, 0.001))
            .round_out();
        if layer.left > 0
            || layer.top > 0
            || layer.right < area.width()
            || layer.bottom < area.height()
        {
            return None;
        }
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
        let first = &passes[0].image;
        let art = [first.width() as u32, first.height() as u32];
        let (triangles, tiles) = bins.finish(art, stride)?;
        let bytes = triangles.len() * 64 + tiles.len() * 4 + (stride * height) as usize;
        if bytes > self.remaining.get() {
            return None;
        }
        let original = self.source(first)?;
        let reveal = if let Some(limited) = passes.get(1) {
            self.source(&limited.image)?
        } else {
            original.clone()
        };
        self.reserve(bytes)?;
        let mask = footprint(self.device, &mut surface, mark, stride as usize)?;
        drop(surface);
        self.record(size, stride, &triangles, &tiles, mask, [&original, &reveal])
    }

    fn record(
        &self,
        [width, height]: [u32; 2],
        stride: u32,
        triangles: &[[u32; 16]],
        tiles: &[u32],
        mask: wgpu::Buffer,
        sources: [&wgpu::Buffer; 2],
    ) -> Option<Image> {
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
            &mut self.recorder.borrow_mut(),
            &texture,
            ColorType::Alpha8,
            AlphaType::Premul,
            None,
        )?;
        let pipeline = self.pipeline()?;
        let buffer = |label, contents| {
            self.device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some(label),
                    contents,
                    usage: wgpu::BufferUsages::STORAGE,
                })
        };
        let triangles = buffer("brush triangles", bytemuck::cast_slice(triangles));
        let tiles = buffer("brush tiles", bytemuck::cast_slice(tiles));
        let resources = [&triangles, &tiles, &mask, sources[0], sources[1]];
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("NCF tonal coverage"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[0, 1, 2, 3, 4].map(|binding| wgpu::BindGroupEntry {
                binding,
                resource: resources[binding as usize].as_entire_binding(),
            }),
        });
        self.pending.borrow_mut().push(Dispatch {
            group,
            mask,
            texture,
            stride,
        });
        Some(image)
    }
}

fn footprint(
    device: &wgpu::Device,
    surface: &mut skia_safe::Surface,
    mark: &ToneMark<'_>,
    stride: usize,
) -> Option<wgpu::Buffer> {
    let width = surface.width() as usize;
    let height = surface.height() as usize;
    let canvas = surface.canvas();
    // Keep Skia's exact antialiasing. The shader combines this one
    // white footprint with the resolved tone just once, like DstIn.
    canvas.draw_path(
        &mark.footprint,
        Paint::default()
            .set_color(Color::WHITE)
            .set_anti_alias(true),
    );
    let pixels = surface.peek_pixels()?;
    let mask = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("NCF brush coverage"),
        size: (stride * height) as u64,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: true,
    });
    {
        let mut data = mask.get_mapped_range_mut(..).ok()?;
        for (y, row) in pixels.bytes()?.chunks(pixels.row_bytes()).enumerate() {
            let x = y * stride;
            data.slice(x..x + width)
                .write_iter(row[..width * 4].chunks_exact(4).map(|rgba| rgba[3]));
        }
    }
    mask.unmap();
    Some(mask)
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
        let mut device = vec![Point::default(); mesh.positions.len()];
        ctm.map_points(&mut device, &mesh.positions);
        let cols = self.size[0].div_ceil(TILE);
        for ((points, pos), uv) in device
            .chunks_exact(3)
            .zip(mesh.positions.chunks_exact(3))
            .zip(mesh.texs.chunks_exact(3))
        {
            let edges = edges::setup([points[0], points[1], points[2]])?;
            let Some([x0, y0, x1, y1]) = edges::bounds(&edges, self.size) else {
                continue;
            };
            // Preserve Skia's order of matrix construction and rounding.
            let Some(local) = Matrix::poly_to_poly(pos, uv) else {
                continue;
            };
            let map = Matrix::concat(&local, inverse);
            if !map.is_finite() {
                return None;
            }
            let index = self.triangles.len();
            let mut triangle = [0; 16];
            triangle[..9].copy_from_slice(bytemuck::cast_slice(&edges));
            triangle[9] = flags;
            for i in 0..6 {
                triangle[10 + i] = map[i].to_bits();
            }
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
