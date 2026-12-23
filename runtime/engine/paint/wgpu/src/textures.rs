//! The pixels of images and videos, on the device.
use crate::fill::brush::Layouts;
use nothing_picture::{Alpha, Format, Pixels};
use std::{
    collections::HashMap,
    sync::{Arc, Weak},
};

/// Pixels that were uploaded stay as long as somebody else holds them.
pub(crate) struct Textures {
    device: wgpu::Device,
    queue: wgpu::Queue,
    evenly: wgpu::Sampler,
    known: HashMap<Key, usize>,
    kept: Vec<Option<Kept>>,
    waiting: Vec<(usize, Pixels)>,
}

/// While the bytes live, their address tells them apart. How they are read
/// goes with it.
type Key = (usize, [u32; 2], Format);

struct Kept {
    key: Key,
    bytes: Weak<Vec<u8>>,
    group: Option<wgpu::BindGroup>,
}

impl Textures {
    pub(crate) fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        Self {
            evenly: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("evenly between pixels"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            }),
            device: device.clone(),
            queue: queue.clone(),
            known: HashMap::new(),
            kept: Vec::new(),
            waiting: Vec::new(),
        }
    }

    /// Ask for pixels. The number stands for them until the next
    /// [`Self::sweep`].
    pub(crate) fn want(&mut self, pixels: &Pixels) -> usize {
        let address = Arc::as_ptr(pixels.bytes()).addr();
        let key = (address, pixels.size(), pixels.format());
        if let Some(&number) = self.known.get(&key) {
            return number;
        }
        let kept = Kept {
            key,
            bytes: Arc::downgrade(pixels.bytes()),
            group: None,
        };
        let number = match self.kept.iter().position(Option::is_none) {
            Some(free) => {
                self.kept[free] = Some(kept);
                free
            }
            None => {
                self.kept.push(Some(kept));
                self.kept.len() - 1
            }
        };
        self.known.insert(key, number);
        self.waiting.push((number, pixels.clone()));
        number
    }

    /// Upload everything that was asked for.
    pub(crate) fn finish(&mut self, layouts: &Layouts) {
        for (number, pixels) in std::mem::take(&mut self.waiting) {
            let view = self.upload(&pixels);
            let group = self.group(layouts, &view);
            if let Some(kept) = &mut self.kept[number] {
                kept.group = Some(group);
            }
        }
    }

    pub(crate) fn pixels(&self, number: usize) -> &wgpu::BindGroup {
        (self.kept[number].as_ref())
            .and_then(|kept| kept.group.as_ref())
            .expect("everything that a picture shows is uploaded")
    }

    /// How a shader reads a texture between its pixels.
    pub(crate) fn group(&self, layouts: &Layouts, view: &wgpu::TextureView) -> wgpu::BindGroup {
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("pixels"),
            layout: &layouts.pixels,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.evenly),
                },
            ],
        })
    }

    /// Let go of pixels that nobody can ask for again.
    pub(crate) fn sweep(&mut self) {
        for kept in &mut self.kept {
            if let Some(gone) = kept.take_if(|kept| kept.bytes.strong_count() == 0) {
                self.known.remove(&gone.key);
            }
        }
    }

    fn upload(&self, pixels: &Pixels) -> wgpu::TextureView {
        let [width, height] = pixels.size();
        let size = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let (format, each) = match pixels.format() {
            Format::Color(_) => (wgpu::TextureFormat::Rgba8Unorm, 4),
            Format::Coverage => (wgpu::TextureFormat::R8Unorm, 1),
        };
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("pixels"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let weighed;
        let bytes = match pixels.format() {
            Format::Color(Alpha::Straight) => {
                weighed = premultiplied(pixels.bytes());
                &weighed
            }
            _ => &**pixels.bytes(),
        };
        self.queue.write_texture(
            texture.as_image_copy(),
            bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * each),
                rows_per_image: None,
            },
            size,
        );
        texture.create_view(&Default::default())
    }
}

/// Multiply colors by their alpha. A color that hides in a see-through pixel
/// must not tint the edge beside it.
fn premultiplied(straight: &[u8]) -> Vec<u8> {
    let mut bytes = straight.to_vec();
    for pixel in bytes.as_chunks_mut::<4>().0 {
        let alpha = u16::from(pixel[3]);
        for color in &mut pixel[..3] {
            *color = ((u16::from(*color) * alpha + 127) / 255) as u8;
        }
    }
    bytes
}
