//! A blur can visit most of its source, even for a single pick. Allocate
//! the parts of each grid it reaches in blocks of 8 × 8. Keep whole steps
//! in bytes and retain the exact sums between the axes of a pass.
use super::{Input, Shade};
use std::collections::{HashMap, hash_map::Entry};

type Key = (usize, Input, [i32; 2]);

pub(super) struct Cache {
    blocks: HashMap<Key, Block>,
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

impl Cache {
    pub(super) fn new(bytes: usize) -> Self {
        Self {
            blocks: HashMap::new(),
            remaining: Some(bytes),
        }
    }

    pub(super) fn exceeded(&self) -> bool {
        self.remaining.is_none()
    }

    pub(super) fn get(&self, key: Key) -> Option<Shade> {
        let (key, slot) = address(key);
        let block = self.blocks.get(&key)?;
        if block.ready & (1 << slot) == 0 {
            return None;
        }
        Some(match &block.values {
            Values::Solid(color) => color.map(|v| f64::from(v) / 255.),
            Values::Bytes(data) => data[slot].map(|v| f64::from(v) / 255.),
            Values::Sums(data) => data[slot],
        })
    }

    pub(super) fn fresh(&self, key: Key) -> bool {
        !self.blocks.contains_key(&address(key).0)
    }

    pub(super) fn insert(&mut self, key: Key, color: Shade, store: Store) {
        let (key, slot) = address(key);
        let block = match self.blocks.entry(key) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => {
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
                entry.insert(Block { ready: 0, values })
            }
        };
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
