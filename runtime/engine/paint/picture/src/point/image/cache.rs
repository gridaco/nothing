//! A blur can visit most of its source, even for a single pick. Allocate
//! the parts of each grid it reaches in blocks of 8 × 8. Keep whole steps
//! in bytes and retain the exact sums between the axes of a pass.
use super::{Input, Shade};
use std::collections::HashMap;

type Key = (usize, Input, [i32; 2]);

pub(super) struct Cache {
    index: HashMap<Key, usize>,
    blocks: Vec<Block>,
    /// Neighboring taps revisit the same few blocks in successive layers.
    recent: [Option<(Key, usize)>; 16],
    remaining: Option<usize>,
}

#[derive(Clone, Copy)]
pub(super) enum Store {
    Solid,
    Pixel,
    Fraction,
}

struct Block {
    ready: u64,
    values: Values,
}

pub(super) const SIDE: i32 = 8;

pub(super) fn origin(at: [i32; 2]) -> [i32; 2] {
    at.map(|x| x & !(SIDE - 1))
}

enum Values {
    Solid([u8; 4]),
    Bytes(Box<[[u8; 4]; 64]>),
    Sums(Box<[Shade; 64]>),
}

fn address((picture, step, [x, y]): Key) -> (Key, usize) {
    let slot = (y.rem_euclid(SIDE) * SIDE + x.rem_euclid(SIDE)) as usize;
    ((picture, step, origin([x, y])), slot)
}

// Different strides across, down and between steps separate nearby
// blocks. Only a match of the complete key can satisfy a lookup.
fn recent((_, input, [x, y]): Key) -> usize {
    ((x / SIDE + 3 * (y / SIDE)) as usize).wrapping_add(5 * input.index()) & 15
}

impl Cache {
    pub(super) fn new(bytes: usize) -> Self {
        Self {
            index: HashMap::new(),
            blocks: Vec::new(),
            recent: [None; 16],
            remaining: Some(bytes),
        }
    }

    pub(super) fn exceeded(&self) -> bool {
        self.remaining.is_none()
    }

    fn entry(&mut self, key: Key) -> Option<usize> {
        let slot = &mut self.recent[recent(key)];
        if let Some((stored, index)) = *slot
            && stored == key
        {
            return Some(index);
        }
        let index = *self.index.get(&key)?;
        *slot = Some((key, index));
        Some(index)
    }

    pub(super) fn get(&mut self, key: Key) -> Option<Shade> {
        let (key, slot) = address(key);
        let index = self.entry(key)?;
        let block = &self.blocks[index];
        if block.ready & (1 << slot) == 0 {
            return None;
        }
        Some(match &block.values {
            Values::Solid(color) => color.map(|v| f64::from(v) / 255.),
            Values::Bytes(data) => data[slot].map(|v| f64::from(v) / 255.),
            Values::Sums(data) => data[slot],
        })
    }

    pub(super) fn solid(&mut self, key: Key) -> bool {
        self.entry(address(key).0)
            .is_some_and(|i| matches!(self.blocks[i].values, Values::Solid(_)))
    }

    pub(super) fn fresh(&self, key: Key) -> bool {
        !self.index.contains_key(&address(key).0)
    }

    pub(super) fn insert(&mut self, key: Key, color: Shade, store: Store) {
        let (key, slot) = address(key);
        let number = match self.entry(key) {
            Some(index) => index,
            None => {
                let payload = match store {
                    Store::Solid => 0,
                    Store::Pixel => size_of::<[[u8; 4]; 64]>(),
                    Store::Fraction => size_of::<[Shade; 64]>(),
                };
                // Account for the block index as well as the sample arrays.
                let bytes = 2 * size_of::<(Key, Block)>() + payload;
                self.remaining = self.remaining.and_then(|v| v.checked_sub(bytes));
                if self.remaining.is_none() {
                    return;
                }
                let values = match store {
                    Store::Solid => Values::Solid([0; 4]),
                    Store::Pixel => Values::Bytes(Box::new([[0; 4]; 64])),
                    Store::Fraction => Values::Sums(Box::new([[0.; 4]; 64])),
                };
                let index = self.blocks.len();
                self.blocks.push(Block { ready: 0, values });
                self.index.insert(key, index);
                self.recent[recent(key)] = Some((key, index));
                index
            }
        };
        let block = &mut self.blocks[number];
        let bytes = || color.map(|v| (v * 255.).round() as u8);
        match &mut block.values {
            Values::Solid(value) => {
                *value = bytes();
                block.ready = u64::MAX;
            }
            Values::Bytes(data) => data[slot] = bytes(),
            Values::Sums(data) => data[slot] = color,
        }
        block.ready |= 1 << slot;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collisions_never_reuse_another_picture_or_block() {
        let mut cache = Cache::new(4096);
        let keys = [
            (1, Input::SOURCE, [0, 0]),
            (2, Input::SOURCE, [0, 0]),
            (1, Input::SOURCE, [16 * SIDE, 0]),
        ];
        let colors = [[1.; 4], [0.; 4], [0., 1., 0., 1.]];
        for (key, color) in keys.into_iter().zip(colors) {
            assert_eq!(recent(key), recent(keys[0]));
            assert!(cache.fresh(key));
            assert_eq!(cache.get(key), None);
            cache.insert(key, color, Store::Solid);
        }
        for (key, color) in keys.into_iter().zip(colors) {
            assert!(cache.solid(key));
            assert_eq!(cache.get(key), Some(color));
        }
    }

    #[test]
    fn negative_cells_and_partial_sums_stay_separate_until_the_budget_is_spent() {
        let mut cache = Cache::new(4096);
        let key = |x| (1, Input::SOURCE, [x, -1]);
        let half = [0.5; 4];
        cache.insert(key(-1), half, Store::Fraction);
        assert_eq!(cache.get(key(-1)), Some(half));
        assert_eq!(cache.get(key(-2)), None);
        assert_eq!(cache.get(key(7)), None);
        cache.insert(key(7), half, Store::Pixel);
        assert_eq!(cache.get(key(7)), Some([128. / 255.; 4]));
        assert_eq!(cache.get(key(-1)), Some(half));
        assert!(!cache.exceeded());
        cache.insert(key(-9), half, Store::Fraction);
        assert!(cache.exceeded());
        assert_eq!(cache.get(key(-9)), None);
    }
}
