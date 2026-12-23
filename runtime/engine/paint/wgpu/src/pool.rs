//! Textures that are painted on. They are kept for the next picture.
use crate::{
    fill::brush::{DEPTH, Layouts, SAMPLES, SHEET},
    mark::TAKEN,
    textures::Textures,
};
use std::rc::Rc;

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
    pub(crate) size: [u32; 2],
    format: wgpu::TextureFormat,
    pub(crate) view: wgpu::TextureView,
    /// How a shader reads it as the color of something.
    pub(crate) pixels: wgpu::BindGroup,
    /// How a shader reads it as a tone.
    pub(crate) tone: wgpu::BindGroup,
}

pub(crate) struct Pool {
    device: wgpu::Device,
    sheets: Vec<(Rc<Sheet>, u32)>,
    stills: Vec<(Rc<Finished>, u32)>,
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
    pub(crate) fn sheet(&mut self, layouts: &Layouts, size: [u32; 2]) -> Rc<Sheet> {
        take(
            &mut self.sheets,
            size,
            |sheet| sheet.size,
            |size| {
                let color = texture(&self.device, SHEET, size, SAMPLES, USED);
                let depth = wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TRANSIENT_ATTACHMENT;
                let depth = texture(&self.device, DEPTH, size, SAMPLES, depth);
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
        format: wgpu::TextureFormat,
        size: [u32; 2],
    ) -> Rc<Finished> {
        take(
            &mut self.stills,
            size,
            |still| {
                if still.format == format {
                    still.size
                } else {
                    [0; 2]
                }
            },
            |size| {
                let view = texture(&self.device, format, size, 1, USED);
                Finished {
                    size,
                    format,
                    pixels: textures.group(layouts, &view),
                    tone: group(&self.device, &layouts.tone, &view),
                    view,
                }
            },
        )
    }

    /// Tells which triangles of a mark come before others. It is only used
    /// within one pass.
    pub(crate) fn taken(&self, size: [u32; 2]) -> wgpu::TextureView {
        let once =
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TRANSIENT_ATTACHMENT;
        texture(&self.device, TAKEN, size, 1, once)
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

const USED: wgpu::TextureUsages =
    wgpu::TextureUsages::RENDER_ATTACHMENT.union(wgpu::TextureUsages::TEXTURE_BINDING);

/// Take a texture that is free and only a little too large, or make one.
fn take<T>(
    kept: &mut Vec<(Rc<T>, u32)>,
    size: [u32; 2],
    size_of: impl Fn(&T) -> [u32; 2],
    make: impl FnOnce([u32; 2]) -> T,
) -> Rc<T> {
    let pixels = |[width, height]: [u32; 2]| u64::from(width) * u64::from(height);
    // Sizes in steps, so that what grows or shrinks a little finds its
    // texture again.
    let size = size.map(|side| side.max(1).next_multiple_of(32));
    let fits = |(texture, _): &&mut (Rc<T>, u32)| {
        let other = size_of(texture);
        Rc::strong_count(texture) == 1
            && (0..2).all(|axis| other[axis] >= size[axis])
            && pixels(other) * 4 <= pixels(size) * 5
    };
    let free = kept.iter_mut().filter(fits);
    if let Some((texture, waits)) = free.min_by_key(|(texture, _)| pixels(size_of(texture))) {
        *waits = 0;
        return Rc::clone(texture);
    }
    let texture = Rc::new(make(size));
    kept.push((Rc::clone(&texture), 0));
    texture
}

fn texture(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    [width, height]: [u32; 2],
    sample_count: u32,
    usage: wgpu::TextureUsages,
) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("painted on"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    });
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
