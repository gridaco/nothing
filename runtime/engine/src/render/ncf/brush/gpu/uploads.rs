//! Group small storage writes for a single dispatch list. A reused mask
//! reserves the same scratch as a miss but needs no new storage for it.
//! Spend only those unused bytes on alignment and page tails.
use super::BrushBatch;
use std::cell::RefCell;

// Start only after enough actual dispatches to amortize two open pages.
const START: usize = 16;
const PAGE: usize = 512 << 10;

pub(super) struct Region {
    pub(super) buffer: wgpu::Buffer,
    pub(super) offset: u64,
    size: u64,
}

impl Region {
    fn whole(buffer: wgpu::Buffer) -> Self {
        Self {
            size: buffer.size(),
            buffer,
            offset: 0,
        }
    }

    pub(super) fn binding(&self) -> wgpu::BindingResource<'_> {
        wgpu::BindingResource::Buffer(wgpu::BufferBinding {
            buffer: &self.buffer,
            offset: self.offset,
            size: wgpu::BufferSize::new(self.size),
        })
    }
}

struct Page {
    buffer: wgpu::Buffer,
    view: wgpu::QueueWriteBufferView,
    end: usize,
}

impl Drop for Page {
    fn drop(&mut self) {
        self.view.slice(self.end..).fill(0);
    }
}

#[derive(Default)]
pub(super) struct Uploads {
    // The shader writes coverage. Never alias a writable and a read-only binding.
    inputs: RefCell<Option<Page>>,
    coverage: RefCell<Option<Page>>,
    spare: std::cell::Cell<usize>,
}

impl Uploads {
    pub(super) fn skip(&self, bytes: usize) {
        self.spare.set(self.spare.get() + bytes);
    }

    pub(super) fn finish(&self) {
        // Dropping the views schedules the writes before the next submit.
        self.inputs.take();
        self.coverage.take();
    }
}

impl BrushBatch<'_> {
    pub(super) fn input(&self, label: &str, bytes: &[u8]) -> Option<Region> {
        self.stage(false, bytes.len(), |mut dst| dst.copy_from_slice(bytes))
            .or_else(|| self.upload(label, bytes).map(Region::whole))
    }

    pub(super) fn upload_coverage(
        &self,
        size: usize,
        pack: impl Fn(wgpu::WriteOnly<'_, [u8]>),
    ) -> Option<Region> {
        if let Some(region) = self.stage(true, size, &pack) {
            return Some(region);
        }
        let mask = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("NCF brush coverage"),
            size: size as u64,
            usage: wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::COPY_SRC
                | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        {
            let mut data =
                self.queue
                    .write_buffer_with(&mask, 0, wgpu::BufferSize::new(mask.size())?)?;
            pack(data.slice(..));
        }
        Some(Region::whole(mask))
    }

    fn stage(
        &self,
        coverage: bool,
        n: usize,
        write: impl FnOnce(wgpu::WriteOnly<'_, [u8]>),
    ) -> Option<Region> {
        // Raster plane masks submit and map individually. A large region
        // would consume most of a page by itself.
        if self.recorder.is_none() || n > PAGE / 3 || self.pending.borrow().len() < START {
            return None;
        }
        let limits = self.device.limits();
        let alignment = limits
            .min_storage_buffer_offset_alignment
            .max(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) as usize;
        let slots = &self.uploads;
        let mut slot = if coverage {
            &slots.coverage
        } else {
            &slots.inputs
        }
        .borrow_mut();
        let mut spare = slots.spare.get() + n;
        if slot
            .as_ref()
            .is_none_or(|p| p.end.next_multiple_of(alignment) + n > PAGE)
        {
            spare = spare.checked_sub(PAGE)?;
            let mut usage = wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST;
            if coverage {
                usage |= wgpu::BufferUsages::COPY_SRC;
            }
            let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("NCF brush upload page"),
                size: PAGE as u64,
                usage,
                mapped_at_creation: false,
            });
            let view =
                self.queue
                    .write_buffer_with(&buffer, 0, wgpu::BufferSize::new(PAGE as u64)?)?;
            *slot = Some(Page {
                buffer,
                view,
                end: 0,
            });
        }
        let page = slot.as_mut()?;
        let start = page.end.next_multiple_of(alignment);
        page.view.slice(page.end..start).fill(0);
        write(page.view.slice(start..start + n));
        page.end = start + n;
        // The original reservation paid for n. Credit that amount back
        // against the page, which was charged in full when it was opened.
        slots.spare.set(spare);
        Some(Region {
            buffer: page.buffer.clone(),
            offset: start as u64,
            size: n as u64,
        })
    }
}

#[cfg(all(test, target_os = "macos", target_arch = "aarch64"))]
#[test]
fn upload_pages_keep_bindings_separate_and_within_the_drawing_limit() -> anyhow::Result<()> {
    use super::super::{Brush, Kind, MeshUse, ToneMap, tests::test_tone, tone};
    use super::BATCH_BYTES;
    use crate::{RenderBackend, RenderPainter};
    use skia_safe::{IRect, Matrix, Path};

    let mut gpu =
        crate::render::gpu::Gpu::new_for_backend(RenderBackend::Metal, RenderPainter::Gpu)?;
    let art = test_tone(|x, y| (x * 37 + y * 23) as u8);
    let brush = Brush {
        art: &art,
        kind: Kind::Stretch,
        profile: None,
        ends: [0., 0.],
    };
    let path = Path::from_svg("M-10 48H160").unwrap();
    let area = IRect::from_wh(128, 96);
    let shift = |i: usize| Matrix::translate((i as f32 / 64., 0.));
    let (texture, _) =
        gpu.skia_for_test()
            .paint_srgb([128, 96 * 48], [0; 2], |canvas, batch| {
                let mark = tone(
                    &brush,
                    &path,
                    128.,
                    1.,
                    None,
                    Some((batch.layouts(), MeshUse::Required)),
                )?
                .unwrap();
                for i in 0..48 {
                    let mask = batch.cover(&mark, area, &shift(i)).unwrap();
                    canvas.draw_image(&mask, (0., (i * 96) as f32), None);
                    if i == START {
                        // No reusable mask yet. Even many misses must allocate
                        // exactly their own payload and leave no spare bytes.
                        assert_eq!(batch.uploads.spare.get(), 0);
                        assert!(batch.uploads.coverage.borrow().is_none());
                        assert!(batch.uploads.inputs.borrow().is_none());
                        let before = batch.remaining.get();
                        for _ in 0..48 {
                            batch.cover(&mark, area, &shift(0)).unwrap();
                        }
                        assert_eq!(batch.uploads.spare.get(), before - batch.remaining.get());
                        assert_eq!(batch.pending.borrow().len(), START + 1);
                        // Large bindings keep their own allocation even with ample spare.
                        assert!(batch.stage(true, PAGE, |_| unreachable!()).is_none());
                    }
                }
                let inputs = batch.uploads.inputs.borrow();
                let coverage = batch.uploads.coverage.borrow();
                assert_ne!(
                    inputs.as_ref().unwrap().buffer,
                    coverage.as_ref().unwrap().buffer
                );
                let pending = batch.pending.borrow();
                assert_eq!(pending.len(), 48);
                let aligned = batch.device.limits().min_storage_buffer_offset_alignment as u64;
                let mut shared = false;
                let mut rolled_over = false;
                for pair in pending.windows(2) {
                    let a = &pair[0].mask;
                    let b = &pair[1].mask;
                    if a.buffer == b.buffer {
                        shared = true;
                        assert!(a.offset + a.size <= b.offset);
                        assert_eq!(b.offset % aligned, 0);
                        assert!(b.offset + b.size <= b.buffer.size());
                    } else if a.offset > 0 && b.buffer.size() == PAGE as u64 {
                        rolled_over = true;
                        assert_eq!(b.offset, 0);
                    }
                }
                assert!(shared && rolled_over);
                assert!(batch.uploads.spare.get() <= BATCH_BYTES - batch.remaining.get());
                batch.remaining.set(0);
                assert!(batch.cover(&mark, area, &shift(33)).is_none());
                Ok(())
            })?;
    let fresh = tone(&brush, &path, 128., 1., None, None)?.unwrap();
    let ToneMap::Stretch(passes) = &fresh.map else {
        unreachable!()
    };
    for (i, rows) in gpu
        .read_texture(&texture)?
        .chunks_exact(128 * 96 * 4)
        .enumerate()
    {
        let cpu = fresh.cpu_mask(passes, area, &shift(i))?;
        let expected = cpu.peek_pixels().unwrap();
        assert!(
            rows.chunks_exact(4)
                .map(|p| p[3])
                .eq(expected.bytes().unwrap().iter().copied()),
            "mask {i}"
        );
    }
    Ok(())
}

#[cfg(all(test, target_os = "macos", target_arch = "aarch64"))]
#[test]
#[ignore = "samples Metal allocations, run in isolation"]
fn aborted_upload_pages_release_without_a_later_drawing() -> anyhow::Result<()> {
    use super::super::{Brush, Kind, MeshUse, ToneMap, tests::test_tone, tone};
    use super::SUBMIT_MASKS;
    use crate::{RenderBackend, RenderPainter};
    use skia_safe::{IRect, Matrix, Path};

    let art = test_tone(|x, y| (x * 37 + y * 23) as u8);
    let brush = Brush {
        art: &art,
        kind: Kind::Stretch,
        profile: None,
        ends: [0., 0.],
    };
    let path = Path::from_svg("M-10 48H160").unwrap();
    let area = IRect::from_wh(128, 96);
    let shift = |i: usize| Matrix::translate((i as f32 / 256., 0.));
    for dispatched in [0, SUBMIT_MASKS] {
        let mut gpu =
            crate::render::gpu::Gpu::new_for_backend(RenderBackend::Metal, RenderPainter::Gpu)?;
        let allocated = gpu.allocation_probe();
        let mut samples = Vec::new();
        for _ in 0..10 {
            let mut device = None;
            let result = gpu
                .skia_for_test()
                .paint_srgb([128, 96], [0; 2], |canvas, batch| {
                    device = Some(batch.device.clone());
                    let mark = tone(
                        &brush,
                        &path,
                        128.,
                        1.,
                        None,
                        Some((batch.layouts(), MeshUse::Required)),
                    )?
                    .unwrap();
                    for i in 0..dispatched + START + 2 {
                        let mask = batch.cover(&mark, area, &shift(i)).unwrap();
                        canvas.draw_image(&mask, (0., 0.), None);
                        if i == dispatched + START {
                            for _ in 0..48 {
                                batch.cover(&mark, area, &shift(dispatched)).unwrap();
                            }
                        }
                    }
                    assert_eq!(batch.pending.borrow().len(), START + 2);
                    assert!(batch.uploads.inputs.borrow().is_some());
                    assert!(batch.uploads.coverage.borrow().is_some());
                    anyhow::bail!("abort with open upload pages")
                });
            assert_eq!(
                result.err().unwrap().to_string(),
                "abort with open upload pages"
            );
            // Wait for submitted work only. Do not submit a sentinel that
            // would accidentally flush forgotten queue writes.
            device.unwrap().poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: Some(std::time::Duration::from_secs(30)),
            })?;
            samples.push(allocated().expect("Metal allocation counter"));
        }
        eprintln!("after {dispatched} early dispatches: {samples:?}");
        // Each abort leaves two distinct pages open. After warm-up, retaining
        // even one page per abort would grow by at least this much.
        let leaked_page_per_abort = (samples.len() - 2) * PAGE;
        assert!(
            samples.last().unwrap().saturating_sub(samples[1]) < leaked_page_per_abort as u64,
            "upload pages accumulated across aborted drawings: {samples:?}",
        );

        let (texture, _) = gpu
            .skia_for_test()
            .paint_srgb([128, 96], [0; 2], |canvas, batch| {
                let mark = tone(
                    &brush,
                    &path,
                    128.,
                    1.,
                    None,
                    Some((batch.layouts(), MeshUse::Required)),
                )?
                .unwrap();
                let mask = batch.cover(&mark, area, &shift(0)).unwrap();
                assert_eq!(batch.pending.borrow().len(), 1);
                canvas.draw_image(&mask, (0., 0.), None);
                Ok(())
            })?;
        let fresh = tone(&brush, &path, 128., 1., None, None)?.unwrap();
        let ToneMap::Stretch(passes) = &fresh.map else {
            unreachable!()
        };
        let expected = fresh.cpu_mask(passes, area, &shift(0))?;
        let actual: Vec<_> = gpu
            .read_texture(&texture)?
            .chunks_exact(4)
            .map(|p| p[3])
            .collect();
        assert_eq!(actual, expected.peek_pixels().unwrap().bytes().unwrap());
    }
    Ok(())
}
