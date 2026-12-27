//! Triangles and lines for the device, in buffers of a set size.
//!
//! A drawing can have any number of them, and a single buffer has no room for
//! that on any device.
use crate::carrier::{Load, Part};
use std::ops::Range;

/// Things that are drawn, one after another.
pub(crate) struct Portions {
    parts: Vec<Part>,
    /// How many of them each part holds.
    each: u32,
}

impl Portions {
    /// No buffer gets more than `most` of them. If all of them are triangles,
    /// none lies in two.
    pub(crate) fn new<T: bytemuck::Pod>(load: &mut Load<'_>, all: &[T], most: usize) -> Self {
        let room = load.most() as usize / size_of::<T>();
        let each = (most.min(room) / 3).max(1) * 3;
        Self {
            parts: all.chunks(each).map(|these| load.add(these)).collect(),
            each: each as u32,
        }
    }

    /// Draw some that follow each other. `set` is the part that the pass has
    /// already, and `draw` gets those in one part after another.
    pub(crate) fn draw<'p>(
        &self,
        pass: &mut wgpu::RenderPass<'p>,
        these: &Range<u32>,
        set: &mut Option<u32>,
        draw: impl Fn(&mut wgpu::RenderPass<'p>, Range<u32>),
    ) {
        for (number, part) in parts(these, self.each) {
            if set.replace(number) != Some(number) {
                pass.set_vertex_buffer(0, self.parts[number as usize].slice());
            }
            draw(pass, part);
        }
    }
}

/// The parts that hold some things, and which of its things they are in each.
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

/// Triangles with the same corners where they meet.
pub(crate) enum Triangles {
    /// Each corner is there once.
    Shared { corners: Part, numbers: Part },
    /// A single buffer has no room for them, so each has its own three.
    Apart(Portions),
}

impl Triangles {
    /// `numbers` are those of the corners of each triangle. No buffer gets more
    /// than `most` of them.
    pub(crate) fn new<T: bytemuck::Pod>(
        load: &mut Load<'_>,
        corners: &[T],
        numbers: &[[u32; 3]],
        most: usize,
    ) -> Self {
        let most = most.min(load.most() as usize / size_of::<T>());
        if corners.len() > most || numbers.len() > most / 3 {
            let numbers = numbers.as_flattened().iter();
            let own: Vec<T> = numbers.map(|&corner| corners[corner as usize]).collect();
            return Self::Apart(Portions::new(load, &own, most));
        }
        Self::Shared {
            corners: load.add(corners),
            numbers: load.add(numbers),
        }
    }

    /// Draw some that follow each other so many times. `set` says which corners
    /// the pass has already.
    pub(crate) fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        these: &Range<u32>,
        set: &mut Option<u32>,
        times: &Range<u32>,
    ) {
        let these = these.start * 3..these.end * 3;
        match self {
            Self::Shared { corners, numbers } => {
                if set.replace(0).is_none() {
                    pass.set_vertex_buffer(0, corners.slice());
                    pass.set_index_buffer(numbers.slice(), wgpu::IndexFormat::Uint32);
                }
                pass.draw_indexed(these, 0, times.clone());
            }
            Self::Apart(portions) => {
                portions.draw(pass, &these, set, |pass, these| {
                    pass.draw(these, times.clone())
                });
            }
        }
    }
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
