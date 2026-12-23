//! Textures that are painted on. They are kept for the next picture.
use crate::{
    fill::brush::{DEPTH, Layouts, SAMPLES, SHEET},
    mark::TAKEN,
    textures::Textures,
};
use std::sync::Arc;

/// The format of finished stills. Bytes would leave steps in a soft shadow.
pub(crate) const STILL: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// How many pictures a texture waits for before it goes.
const PATIENCE: u32 = 30;

/// A texture with all samples of each pixel.
pub(crate) struct Sheet {
    pub(crate) size: [u32; 2],
    pub(crate) color: wgpu::TextureView,
    pub(crate) depth: wgpu::TextureView,
    /// How a shader reads its samples.
    pub(crate) samples: wgpu::BindGroup,
}

/// A texture with finished pixels.
pub(crate) struct Finished {
    kind: Kind,
    pub(crate) size: [u32; 2],
    pub(crate) view: wgpu::TextureView,
    /// How a shader reads it as the color of something, together with its
    /// copies.
    pub(crate) pixels: wgpu::BindGroup,
    /// How a shader reads it as a tone.
    pub(crate) tone: wgpu::BindGroup,
    /// Each is half as large as the one before.
    pub(crate) copies: Vec<Copy>,
}

/// A smaller copy of a texture.
pub(crate) struct Copy {
    pub(crate) view: wgpu::TextureView,
    /// How a shader reads what it is a copy of.
    pub(crate) source: wgpu::BindGroup,
}

/// What a texture for finished pixels is made for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Kind {
    pub(crate) format: wgpu::TextureFormat,
    /// How many smaller copies it has.
    pub(crate) copies: u32,
}

pub(crate) struct Pool {
    device: wgpu::Device,
    sheets: Vec<(Arc<Sheet>, u32)>,
    stills: Vec<(Arc<Finished>, u32)>,
}

impl Pool {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        Self {
            device: device.clone(),
            sheets: Vec::new(),
            stills: Vec::new(),
        }
    }

    /// A sheet that nobody holds.
    pub(crate) fn sheet(&mut self, layouts: &Layouts, size: [u32; 2]) -> Arc<Sheet> {
        take(
            &mut self.sheets,
            size,
            STEP,
            |sheet| Some(sheet.size),
            |size| {
                let color = view(&texture(&self.device, SHEET, size, (SAMPLES, 1), USED));
                let depth = texture(&self.device, DEPTH, size, (SAMPLES, 1), ONCE);
                let depth = view(&depth);
                let samples = group(&self.device, &layouts.sheet, &color);
                Sheet {
                    size,
                    color,
                    depth,
                    samples,
                }
            },
        )
    }

    /// A texture for finished pixels that nobody holds.
    pub(crate) fn still(
        &mut self,
        layouts: &Layouts,
        textures: &Textures,
        kind: Kind,
        size: [u32; 2],
    ) -> Arc<Finished> {
        let Kind { format, copies } = kind;
        take(
            &mut self.stills,
            size,
            // The smallest copy has whole pixels, too.
            STEP.max(1 << copies),
            |still| (still.kind == kind).then_some(still.size),
            |size| {
                let texture = texture(&self.device, format, size, (1, copies + 1), USED);
                let one = |copy: u32| {
                    texture.create_view(&wgpu::TextureViewDescriptor {
                        base_mip_level: copy,
                        mip_level_count: Some(1),
                        ..Default::default()
                    })
                };
                let copies = (1..=copies).map(|copy| Copy {
                    view: one(copy),
                    source: textures.group(layouts, &one(copy - 1)),
                });
                Finished {
                    kind,
                    size,
                    pixels: textures.group(layouts, &view(&texture)),
                    tone: group(&self.device, &layouts.tone, &one(0)),
                    view: one(0),
                    copies: copies.collect(),
                }
            },
        )
    }

    /// Tells which triangles of a mark come before others. It is only used
    /// within one pass.
    pub(crate) fn taken(&self, size: [u32; 2]) -> wgpu::TextureView {
        view(&texture(&self.device, TAKEN, size, (1, 1), ONCE))
    }

    /// A picture is done. Let go of textures that none has used for long.
    pub(crate) fn rest(&mut self) {
        fn rest<T>(kept: &mut Vec<(T, u32)>) {
            for (_, waits) in kept.iter_mut() {
                *waits += 1;
            }
            kept.retain(|(_, waits)| *waits <= PATIENCE);
        }
        rest(&mut self.sheets);
        rest(&mut self.stills);
    }
}

/// Painted on, and read later.
const USED: wgpu::TextureUsages =
    wgpu::TextureUsages::RENDER_ATTACHMENT.union(wgpu::TextureUsages::TEXTURE_BINDING);
/// Only of use while it is painted on.
const ONCE: wgpu::TextureUsages =
    wgpu::TextureUsages::RENDER_ATTACHMENT.union(wgpu::TextureUsages::TRANSIENT_ATTACHMENT);

/// Sides grow in steps of so many pixels, so that what grows or shrinks a
/// little finds its texture again.
const STEP: u32 = 32;

/// Take a texture that is free and only a little too large, or make one. Those
/// without a size are for something else.
fn take<T>(
    kept: &mut Vec<(Arc<T>, u32)>,
    size: [u32; 2],
    step: u32,
    size_of: impl Fn(&T) -> Option<[u32; 2]>,
    make: impl FnOnce([u32; 2]) -> T,
) -> Arc<T> {
    let pixels = |[width, height]: [u32; 2]| u64::from(width) * u64::from(height);
    let size = size.map(|side| side.max(1).next_multiple_of(step));
    let fits = |(texture, _): &&mut (Arc<T>, u32)| {
        size_of(texture).is_some_and(|other| {
            Arc::strong_count(texture) == 1
                && (0..2).all(|axis| other[axis] >= size[axis])
                && pixels(other) * 4 <= pixels(size) * 5
        })
    };
    let free = kept.iter_mut().filter(fits);
    if let Some((texture, waits)) = free.min_by_key(|(texture, _)| size_of(texture).map(pixels)) {
        *waits = 0;
        return Arc::clone(texture);
    }
    let texture = Arc::new(make(size));
    kept.push((Arc::clone(&texture), 0));
    texture
}

fn texture(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    [width, height]: [u32; 2],
    (sample_count, mip_level_count): (u32, u32),
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("painted on"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count,
        sample_count,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    })
}

fn view(texture: &wgpu::Texture) -> wgpu::TextureView {
    texture.create_view(&Default::default())
}

fn group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    view: &wgpu::TextureView,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("painted on"),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::TextureView(view),
        }],
    })
}
