//! The way of a picture from the graphics card into memory.
use super::Card;
use anyhow::{Context, Result, ensure};
use std::{cell::RefCell, slice, sync::mpsc, time::Duration};

/// A picture that left the graphics card.
pub(crate) struct Readback {
    /// Rows without space between them.
    pub(crate) pixels: Vec<u8>,
    pub(crate) size: [u32; 2],
    /// Bytes per row as they came from the card.
    pub(crate) stride: u32,
    pub(crate) longest_pass: Option<Duration>,
}

impl Readback {
    /// Hand in the last work for a picture and wait until its pixels are here.
    /// They are handed out only if all of that work was done, and if `painted`
    /// agrees.
    pub(crate) fn of(
        target: &wgpu::Texture,
        commands: wgpu::CommandEncoder,
        on: (&Card, &wgpu::Device, &wgpu::Queue),
        painted: impl FnOnce() -> Result<()>,
    ) -> Result<Self> {
        let mut pictures = Self::all(slice::from_ref(target), commands, on, painted)?;
        Ok(pictures.remove(0))
    }

    /// The same for several pictures, with one wait for all of them.
    pub(crate) fn all(
        targets: &[wgpu::Texture],
        mut commands: wgpu::CommandEncoder,
        (card, device, queue): (&Card, &wgpu::Device, &wgpu::Queue),
        painted: impl FnOnce() -> Result<()>,
    ) -> Result<Vec<Self>> {
        let mut buffers = Vec::with_capacity(targets.len());
        for target in targets {
            let stride = stride(target);
            let size = u64::from(stride) * u64::from(target.height());
            ensure!(
                size <= device.limits().max_buffer_size,
                "frame readback requires {size} bytes, which exceeds the device limit"
            );
            let buffer = card.returned.buffer(device, size);
            commands.copy_texture_to_buffer(
                target.as_image_copy(),
                wgpu::TexelCopyBufferInfo {
                    buffer: &buffer,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(stride),
                        rows_per_image: None,
                    },
                },
                target.size(),
            );
            buffers.push(buffer);
        }
        #[cfg(all(test, target_os = "macos"))]
        if let Some(pass) = crate::RENDER_TEST_STALLS.with_borrow_mut(Vec::pop) {
            card.stall(&pass);
        }
        let submission = queue.submit([commands.finish()]);
        let submission = card.started(submission)?;
        let (tx, rx) = mpsc::sync_channel(targets.len());
        for buffer in &buffers {
            let tx = tx.clone();
            buffer
                .slice(..)
                .map_async(wgpu::MapMode::Read, move |result| {
                    let _ = tx.send(result);
                });
        }
        #[cfg(test)]
        if let Some(left) = crate::RENDER_TEST_READBACK_LOSSES.get().checked_sub(1) {
            crate::RENDER_TEST_READBACK_LOSSES.set(left);
            card.lose("injected readback failure".into());
        }
        device
            .poll(wgpu::PollType::Wait {
                submission_index: Some(submission),
                timeout: Some(card.patience),
            })
            .context("wait for offscreen composition")?;
        let longest_pass = card.finished()?;
        painted()?;
        for _ in targets {
            rx.recv_timeout(Duration::from_secs(1))
                .context("wait for frame mapping")?
                .context("map finished frame")?;
        }
        let pictures = targets.iter().zip(&buffers).map(|(target, buffer)| {
            let row = target.width() as usize * 4;
            let stride = stride(target);
            let mapped = buffer
                .slice(..)
                .get_mapped_range()
                .context("access finished frame")?;
            let mut pixels = Vec::with_capacity(row * target.height() as usize);
            for padded in mapped.chunks_exact(stride as usize) {
                pixels.extend_from_slice(&padded[..row]);
            }
            drop(mapped);
            buffer.unmap();
            Ok(Self {
                pixels,
                size: [target.width(), target.height()],
                stride,
                longest_pass,
            })
        });
        let pictures = pictures.collect::<Result<_>>()?;
        card.returned.keep(buffers);
        Ok(pictures)
    }
}

/// The buffers that the last pictures came back in. To get a new one takes
/// longer than to copy a picture, so the next ones of the same size use them.
#[derive(Default)]
pub(super) struct Returned(RefCell<Vec<wgpu::Buffer>>);

/// Only so many bytes stay.
const ROOM: u64 = 64 << 20;

impl Returned {
    fn buffer(&self, device: &wgpu::Device, size: u64) -> wgpu::Buffer {
        let mut kept = self.0.borrow_mut();
        if let Some(found) = kept.iter().position(|buffer| buffer.size() == size) {
            return kept.swap_remove(found);
        }
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("padded frame readback"),
            size,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        })
    }

    /// Whatever the last pictures didn't need goes.
    fn keep(&self, mut buffers: Vec<wgpu::Buffer>) {
        let mut left = ROOM;
        buffers.retain(|buffer| {
            let fits = buffer.size() <= left;
            if fits {
                left -= buffer.size();
            }
            fits
        });
        *self.0.borrow_mut() = buffers;
    }
}

/// How many bytes a row takes on its way.
fn stride(target: &wgpu::Texture) -> u32 {
    (target.width() * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::bail;

    fn target(device: &wgpu::Device, height: u32) -> wgpu::Texture {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some("a picture"),
            size: wgpu::Extent3d {
                width: 3,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    }

    #[test]
    fn pictures_of_one_size_come_back_in_the_same_buffers() -> Result<()> {
        let (card, device, queue) = Card::open(wgpu::Backends::all())?;
        let read = |heights: &[u32], painted: fn() -> Result<()>| {
            let targets: Vec<_> = (heights.iter().map(|&height| target(&device, height))).collect();
            let commands = device.create_command_encoder(&Default::default());
            let read = Readback::all(&targets, commands, (&card, &device, &queue), painted);
            (read.map(drop), card.returned.0.borrow().clone())
        };
        let (_, first) = read(&[2], || Ok(()));
        assert_eq!(first.len(), 1);
        assert_eq!(read(&[2], || Ok(())).1, first);
        let (_, two) = read(&[2, 2], || Ok(()));
        assert_eq!((two.len(), &two[..1]), (2, &first[..]));
        // The ones that the last pictures didn't need are gone.
        let (_, other) = read(&[5], || Ok(()));
        assert_eq!(other.len(), 1);
        assert!(!two.contains(&other[0]));
        // Nobody knows what is in a buffer after a mistake.
        let (read, left) = read(&[5], || bail!("a mistake"));
        assert!(read.is_err() && left.is_empty());
        Ok(())
    }

    #[test]
    fn large_buffers_do_not_wait() -> Result<()> {
        let (_, device, _) = Card::open(wgpu::Backends::all())?;
        let returned = Returned::default();
        let sizes = [ROOM / 2 + 4, ROOM / 2 + 4, ROOM / 4, ROOM + 4];
        returned.keep(sizes.map(|size| returned.buffer(&device, size)).into());
        let kept = returned.0.borrow();
        let kept: Vec<_> = kept.iter().map(wgpu::Buffer::size).collect();
        assert_eq!(kept, [sizes[0], sizes[2]]);
        Ok(())
    }
}
