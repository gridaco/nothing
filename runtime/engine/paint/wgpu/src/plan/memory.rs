//! When each texture of a window can go, and how much memory all of them take.
//!
//! One that nothing reads any more stands in for the next one of its size. For
//! any other size that doesn't help, because the device keeps what it was told
//! to paint with until it is through. So before too much comes together, it has
//! to get through with all that it has. That takes time, but changes no pixel.
use super::layout::{Layout, Stage};
use crate::{pool::Taken, works::Tool};

pub(crate) struct Memory {
    /// Which textures nothing reads any more, by stage.
    pub(crate) done: Vec<Vec<usize>>,
    /// Before which stages the device gets through with what it has, and lets go
    /// of all that is done.
    pub(crate) waits: Vec<bool>,
    /// How many bytes all textures take, to compare with the room for a window.
    pub(crate) bytes: u64,
}

/// If an author's shader paints in a window, the device already lets go of some
/// above this. So a floor with stripes takes about as much memory, whether they
/// are drawn or a shader paints them.
const LOOKED: u64 = 400_000_000;

impl Memory {
    /// One pass on the picture itself. Its destination is already accounted
    /// for, and the transient depth attachment leaves no color texture.
    pub(crate) fn direct() -> Self {
        Self {
            done: vec![Vec::new()],
            waits: vec![false],
            bytes: 0,
        }
    }

    /// For textures that shouldn't take more than so many bytes. `drawn` are the
    /// ones that the draws of each stage read.
    pub(crate) fn new(layout: &Layout, drawn: &[Vec<usize>], room: u64) -> Self {
        let done = done(layout, drawn);
        let mut works = layout.works.list.iter();
        let (bytes, waits) = if works.any(|work| matches!(work.tool, Tool::Look(_))) {
            // Half a window would need nearly all again that a shader reads. So
            // it is only divided if waiting doesn't help.
            taken(layout, &done, room.min(LOOKED))
        } else {
            let (all, _) = taken(layout, &done, u64::MAX);
            let (_, waits) = taken(layout, &done, room);
            (all, waits)
        };
        Self { done, waits, bytes }
    }
}

/// The picture itself is never among them.
fn done(layout: &Layout, drawn: &[Vec<usize>]) -> Vec<Vec<usize>> {
    let mut last = vec![None; layout.stages.len()];
    for (number, stage) in layout.stages.iter().enumerate() {
        let mut reads = |texture: usize| last[texture] = Some(number);
        drawn[number].iter().copied().for_each(&mut reads);
        let shelves = match stage {
            Stage::Album(album) => &album.shelves[..],
            Stage::Works(shelf) => std::slice::from_ref(shelf),
            Stage::Tones(_) | Stage::Images(_) => &[],
        };
        for &(work, _) in shelves.iter().flat_map(|shelf| &shelf.boxes) {
            let work = &layout.works.list[work];
            let places = [Some(work.from), work.other].into_iter().flatten();
            let places = places.filter_map(|from| layout.place(from));
            places.for_each(|place| reads(place.texture));
        }
    }
    last[layout.stills[0].texture] = None;
    let mut done = vec![Vec::new(); layout.stages.len()];
    for (texture, last) in last.into_iter().enumerate() {
        if let Some(last) = last {
            done[last].push(texture);
        }
    }
    done
}

/// How many bytes that takes at most with so much room, and where somebody has to
/// wait for the device.
fn taken(layout: &Layout, done: &[Vec<usize>], room: u64) -> (u64, Vec<bool>) {
    let mut taken = Taken::new(room);
    let stages = layout.stages.iter().zip(done).map(|(stage, done)| {
        let these = stage.takes();
        let waits = taken.take(&these);
        // Only what it finishes is there for others.
        these[1..].iter().for_each(|one| taken.give_back(*one));
        for &texture in done {
            taken.give_back(layout.stages[texture].texture());
        }
        waits
    });
    let waits = stages.collect();
    (taken.most, waits)
}
