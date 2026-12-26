//! What describing a picture worked out, so that the next one has it already.
use std::{
    cell::RefCell,
    collections::HashMap,
    hash::{DefaultHasher, Hash, Hasher},
    mem::replace,
};

/// How much memory things of one kind may take, in bytes.
#[derive(Clone, Copy)]
pub(super) struct Limits {
    /// All of them together. If there is no room left, a new one isn't kept.
    pub(super) all: usize,
    /// Those that the last picture didn't use. A jump, an edit or another film
    /// leaves no more than this behind.
    pub(super) unused: usize,
}

/// Things that are found again by what they were made from.
pub(super) struct Recent<K, V> {
    limits: Limits,
    things: RefCell<Things<K, V>>,
}

struct Things<K, V> {
    /// By a hash of what they were made from.
    kept: HashMap<u64, Thing<K, V>>,
    /// What all of them take.
    bytes: usize,
    /// How often something was asked for. It tells what was used last.
    count: u64,
    /// What that was when this picture began.
    began: u64,
}

struct Thing<K, V> {
    key: K,
    value: V,
    bytes: usize,
    used: u64,
}

impl<K, V: Clone> Recent<K, V> {
    pub(super) fn new(limits: Limits) -> Self {
        let things = Things {
            kept: HashMap::new(),
            bytes: 0,
            count: 0,
            began: 0,
        };
        Self {
            limits,
            things: RefCell::new(things),
        }
    }

    /// The thing with this hash, if `is` says that it was made from the same.
    pub(super) fn find(&self, hash: u64, is: impl FnOnce(&K) -> bool) -> Option<V> {
        let things = &mut *self.things.borrow_mut();
        things.count += 1;
        let thing = things.kept.get_mut(&hash)?;
        is(&thing.key).then(|| {
            thing.used = things.count;
            thing.value.clone()
        })
    }

    /// Keep something that wasn't found. `bytes` is what the key and the value
    /// take beyond their own size.
    pub(super) fn keep(&self, hash: u64, key: K, value: &V, bytes: usize) {
        let things = &mut *self.things.borrow_mut();
        let bytes = size_of::<Thing<K, V>>() + bytes;
        if things.bytes + bytes > self.limits.all {
            return;
        }
        things.bytes += bytes;
        let thing = Thing {
            key,
            value: value.clone(),
            bytes,
            used: things.count,
        };
        // Two things hardly ever have the same hash. The later one stays.
        if let Some(other) = things.kept.insert(hash, thing) {
            things.bytes -= other.bytes;
        }
    }

    /// Another picture begins. Let go of things that nobody can ask for again,
    /// and of those that were used longest ago, if there are too many.
    pub(super) fn begin_picture(&self, can_be_asked: impl Fn(&K) -> bool) {
        let things = &mut *self.things.borrow_mut();
        // Whatever was used after this belongs to the last picture.
        let began = replace(&mut things.began, things.count);
        let mut unused = Vec::new();
        things.retain(|thing| {
            let stays = can_be_asked(&thing.key);
            if stays && thing.used <= began {
                unused.push((thing.used, thing.bytes));
            }
            stays
        });
        let mut bytes: usize = unused.iter().map(|(_, bytes)| bytes).sum();
        if bytes <= self.limits.unused {
            return;
        }
        unused.sort_unstable();
        let mut last = 0;
        for (used, taken) in unused {
            if bytes <= self.limits.unused {
                break;
            }
            bytes -= taken;
            last = used;
        }
        things.retain(|thing| thing.used > last);
    }

    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.things.borrow().kept.len()
    }

    /// What all that is kept takes.
    #[cfg(test)]
    pub(super) fn bytes(&self) -> usize {
        let things = self.things.borrow();
        let counted: usize = things.kept.values().map(|thing| thing.bytes).sum();
        assert_eq!(things.bytes, counted);
        counted
    }
}

impl<K, V> Things<K, V> {
    fn retain(&mut self, mut stays: impl FnMut(&Thing<K, V>) -> bool) {
        let bytes = &mut self.bytes;
        self.kept.retain(|_, thing| {
            let stays = stays(thing);
            if !stays {
                *bytes -= thing.bytes;
            }
            stays
        });
    }
}

pub(super) fn hash(of: impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    of.hash(&mut hasher);
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: usize = size_of::<Thing<u64, u64>>() + 100;

    /// Room for ten things of a hundred bytes, and for three that nobody uses.
    fn ten() -> Recent<u64, u64> {
        Recent::new(Limits {
            all: 10 * ONE,
            unused: 3 * ONE,
        })
    }

    /// Use some things as a picture does. How many of them were there already?
    fn picture(recent: &Recent<u64, u64>, numbers: impl IntoIterator<Item = u64>) -> usize {
        recent.begin_picture(|_| true);
        let mut found = 0;
        for number in numbers {
            match recent.find(number, |key| *key == number) {
                Some(value) => {
                    assert_eq!(value, number * number);
                    found += 1;
                }
                None => recent.keep(number, number, &(number * number), 100),
            }
            assert!(recent.bytes() <= 10 * ONE);
        }
        found
    }

    #[test]
    fn the_next_picture_finds_all_that_the_last_one_used() {
        let recent = ten();
        assert_eq!(picture(&recent, 0..10), 0);
        assert_eq!(picture(&recent, 0..10), 10);
        assert_eq!(picture(&recent, (0..10).rev()), 10);
    }

    #[test]
    fn little_is_left_of_what_was_there_before() {
        let recent = ten();
        picture(&recent, 0..7);
        picture(&recent, [6, 1]);
        // The rest was there while this picture was described.
        assert_eq!(recent.len(), 7);
        // What it used stays, and three of the others: the ones that came last.
        assert_eq!(picture(&recent, 0..7), 5);
        // Nothing uses them any more.
        recent.begin_picture(|_| true);
        recent.begin_picture(|_| true);
        assert_eq!(recent.len(), 3);
        assert_eq!(recent.bytes(), 3 * ONE);
    }

    #[test]
    fn a_picture_that_needs_more_than_there_is_room_for_finds_a_part() {
        let recent = ten();
        assert_eq!(picture(&recent, 0..15), 0);
        assert_eq!(recent.len(), 10);
        for _ in 0..3 {
            assert_eq!(picture(&recent, 0..15), 10);
        }
        // After a jump to one like it, three of the old things still take room.
        assert_eq!(picture(&recent, 100..115), 0);
        assert_eq!(picture(&recent, 100..115), 0);
        for _ in 0..3 {
            assert_eq!(picture(&recent, 100..115), 7);
        }
    }

    #[test]
    fn what_nobody_can_ask_for_goes_at_once() {
        let recent = ten();
        picture(&recent, 0..5);
        recent.begin_picture(|number| number % 2 == 0);
        assert_eq!(recent.len(), 3);
        assert_eq!(recent.bytes(), 3 * ONE);
        assert_eq!(picture(&recent, 0..5), 3);
    }

    #[test]
    fn things_with_the_same_hash_are_told_apart() {
        let recent = ten();
        recent.keep(7, 1, &10, 100);
        assert_eq!(recent.find(7, |key| *key == 2), None);
        recent.keep(7, 2, &20, 50);
        assert_eq!(recent.find(7, |key| *key == 1), None);
        assert_eq!(recent.find(7, |key| *key == 2), Some(20));
        assert_eq!(recent.bytes(), ONE - 50);
    }
}
