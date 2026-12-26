//! The way of a picture from the graphics card into memory.
use super::Card;
use anyhow::{Context, Result, ensure};
use std::{sync::mpsc, time::Duration};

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
        mut commands: wgpu::CommandEncoder,
        (card, device, queue): (&Card, &wgpu::Device, &wgpu::Queue),
        painted: impl FnOnce() -> Result<()>,
    ) -> Result<Self> {
        let extent = target.size();
        let row = extent.width * 4;
        let stride = row.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let size = u64::from(stride) * u64::from(target.height());
        ensure!(
            size <= device.limits().max_buffer_size,
            "frame readback requires {size} bytes, which exceeds the device limit"
        );
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("padded frame readback"),
            size,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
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
            extent,
        );
        #[cfg(all(test, target_os = "macos"))]
        if let Some(pass) = crate::RENDER_TEST_STALLS.with_borrow_mut(Vec::pop) {
            card.stall(&pass);
        }
        let submission = queue.submit([commands.finish()]);
        let submission = card.started(submission)?;
        let (tx, rx) = mpsc::sync_channel(1);
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                let _ = tx.send(result);
            });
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
        rx.recv_timeout(Duration::from_secs(1))
            .context("wait for frame mapping")?
            .context("map finished frame")?;
        let mapped = buffer
            .slice(..)
            .get_mapped_range()
            .context("access finished frame")?;
        let mut rgba = Vec::with_capacity(row as usize * target.height() as usize);
        for padded in mapped.chunks_exact(stride as usize) {
            rgba.extend_from_slice(&padded[..row as usize]);
        }
        drop(mapped);
        buffer.unmap();
        Ok(Self {
            pixels: rgba,
            size: [extent.width, extent.height],
            stride,
            longest_pass,
        })
    }
}
