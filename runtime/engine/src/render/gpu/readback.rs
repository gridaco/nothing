//! The way of a picture from the graphics card into memory.
use super::Card;
use anyhow::{Context, Result, ensure};
use std::{slice, sync::mpsc, time::Duration};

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
        let pictures = targets.iter().zip(buffers).map(|(target, buffer)| {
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
        pictures.collect()
    }
}

/// How many bytes a row takes on its way.
fn stride(target: &wgpu::Texture) -> u32 {
    (target.width() * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
}
