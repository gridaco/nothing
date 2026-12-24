//! Finds the looks that a device couldn't finish.
//!
//! A look is tried at a few points before a device gets it, but whether it ends
//! can depend on the point. A pixel that has taken all that it may is given up,
//! see `stop.rs`. The device writes that down, and then nobody may show the
//! picture.
use super::{Looks, Program};
use crate::{
    recorder::Recorder,
    works::{Tool, Work},
};
use anyhow::{Result, bail};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

/// The looks of a window, and where the device writes down which of them it
/// can't finish.
pub(crate) struct Watched {
    /// One number for each work of the window, see `give_up` in `look.wgsl`.
    written: wgpu::Buffer,
    /// The same, once it can be read.
    copy: wgpu::Buffer,
    pub(crate) group: wgpu::BindGroup,
    looks: Vec<One>,
}

/// One of them.
struct One {
    /// The number of its work.
    work: usize,
    program: Arc<Program>,
    /// From the pixels of its block to the units of its points.
    units: [[f32; 2]; 3],
}

/// What the device says about them.
pub(crate) struct Answer {
    copy: wgpu::Buffer,
    is_there: Arc<AtomicBool>,
    looks: Vec<One>,
}

/// How a device is told where to write.
pub(super) fn layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("unfinished"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: false },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    })
}

impl Looks {
    /// Watch the looks among the works of a window, if there are any.
    pub(crate) fn watch(&self, works: &[Work]) -> Option<Watched> {
        let looks = works.iter().enumerate().filter_map(|(number, work)| {
            let Tool::Look(look) = work.tool else {
                return None;
            };
            let [a, b, c, d, e, f, ..] = work.about.map(f32::from_bits);
            Some(One {
                work: number,
                program: Arc::clone(self.program(look)),
                units: [[a, b], [c, d], [e, f]],
            })
        });
        let looks: Vec<_> = looks.collect();
        if looks.is_empty() {
            return None;
        }
        // They begin as zeros.
        let buffer = |usage| {
            self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("unfinished"),
                size: size_of::<u32>() as u64 * works.len() as u64,
                usage,
                mapped_at_creation: false,
            })
        };
        let written = buffer(wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC);
        Some(Watched {
            copy: buffer(wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ),
            group: self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("unfinished"),
                layout: &self.unfinished,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: written.as_entire_binding(),
                }],
            }),
            written,
            looks,
        })
    }
}

impl Watched {
    /// Let the device answer once it is through with all that was recorded.
    pub(crate) fn ask(self, recorder: &mut Recorder<'_>) -> Answer {
        let is_there = Arc::new(AtomicBool::new(false));
        let there = Arc::clone(&is_there);
        recorder.read(&self.written, &self.copy, move || {
            there.store(true, Ordering::Release);
        });
        Answer {
            copy: self.copy,
            is_there,
            looks: self.looks,
        }
    }
}

impl Answer {
    /// Fail with the first look that isn't finished, or if nobody knows.
    pub(crate) fn hear(&self) -> Result<()> {
        let range = self.is_there.load(Ordering::Acquire).then(|| {
            let range = self.copy.slice(..).get_mapped_range();
            range.expect("it stays mapped once it is")
        });
        let Some(range) = range else {
            bail!("the graphics card hasn't said whether it could finish every shader");
        };
        let numbers = range.as_chunks::<4>().0;
        for One {
            work,
            program,
            units,
        } in &self.looks
        {
            let number = u32::from_le_bytes(numbers[*work]);
            if number != 0 {
                let (pixel, [across, down, corner]) = (!number, units);
                let [x, y] = [pixel & 0xffff, pixel >> 16].map(|side| side as f32 + 0.5);
                let at = |axis: usize| across[axis] * x + down[axis] * y + corner[axis];
                return Err(program.endless([at(0), at(1)]).into());
            }
        }
        Ok(())
    }
}
