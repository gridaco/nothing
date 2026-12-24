//! Corners and lines for the device, in buffers of a set size.
//!
//! A drawing can have any number of them, and a single buffer has no room for
//! that on any device.
use std::ops::Range;
use wgpu::util::DeviceExt;

/// Things that are drawn, one after another.
pub(crate) struct Portions {
    buffers: Vec<wgpu::Buffer>,
    /// How many of them each buffer holds.
    each: u32,
}

impl Portions {
    /// No buffer gets more than `most` of them. If all of them are triangles,
    /// none lies in two.
    pub(crate) fn new<T: bytemuck::Pod>(
        device: &wgpu::Device,
        label: &str,
        all: &[T],
        most: usize,
    ) -> Self {
        let room = device.limits().max_buffer_size as usize / size_of::<T>();
        let each = (most.min(room) / 3).max(1) * 3;
        let buffer = |these: &[T]| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents: bytemuck::cast_slice(these),
                usage: wgpu::BufferUsages::VERTEX,
            })
        };
        Self {
            buffers: all.chunks(each).map(buffer).collect(),
            each: each as u32,
        }
    }

    /// Draw some that follow each other. `set` is the buffer that the pass has
    /// already, and `draw` gets those in one buffer after another.
    pub(crate) fn draw<'p>(
        &self,
        pass: &mut wgpu::RenderPass<'p>,
        these: &Range<u32>,
        set: &mut Option<u32>,
        draw: impl Fn(&mut wgpu::RenderPass<'p>, Range<u32>),
    ) {
        for (number, part) in parts(these, self.each) {
            if set.replace(number) != Some(number) {
                pass.set_vertex_buffer(0, self.buffers[number as usize].slice(..));
            }
            draw(pass, part);
        }
    }
}

/// The buffers that hold some things, and which of its things they are in each.
fn parts(these: &Range<u32>, each: u32) -> impl Iterator<Item = (u32, Range<u32>)> {
    let Range { start, end } = *these;
    let numbers = if start < end {
        start / each..end.div_ceil(each)
    } else {
        0..0
    };
    numbers.map(move |number| {
        let first = number * each;
        let last = first.saturating_add(each).min(end);
        (number, start.max(first) - first..last - first)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_thing_is_drawn_once() {
        let drawn = |these: Range<u32>| parts(&these, 30).collect::<Vec<_>>();
        assert_eq!(drawn(3..9), [(0, 3..9)]);
        assert_eq!(drawn(0..30), [(0, 0..30)]);
        assert_eq!(drawn(30..33), [(1, 0..3)]);
        assert_eq!(
            drawn(27..93),
            [(0, 27..30), (1, 0..30), (2, 0..30), (3, 0..3)]
        );
        assert_eq!(drawn(0..0), []);
        assert_eq!(drawn(60..60), []);
        let last = u32::MAX - 15..u32::MAX;
        let count: u32 = parts(&last, 30).map(|(_, part)| part.len() as u32).sum();
        assert_eq!(count, 15);
    }
}
