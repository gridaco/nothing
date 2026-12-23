//! Immutable device-space coverage for an unchanged stretch. The caller
//! still evaluates the stroke, all paints and the original coverage limits.
use super::{Image, Laid, Matrix, Tone};
use nothing_picture::{Outline, Strips};
use std::{
    collections::VecDeque,
    sync::{Arc, Weak},
};

const BYTES: usize = 64 << 20;
const ENTRIES: usize = 1024;

/// An unchanged stroke has the same outline and strips. The margin around
/// them also depends on the pixel size. Keep only a weak identity for each,
/// so an edit cannot pin what it replaced.
pub(super) struct Key {
    strips: Weak<Strips>,
    footprint: Weak<Outline>,
    tone: Weak<Vec<u8>>,
    pixel: u32,
    matrix: [u32; 6],
    size: [u32; 2],
    raster: bool,
}

impl Key {
    /// Nothing for strips that only this picture holds, because nobody can
    /// bring them back.
    pub(super) fn new(
        mark: &Laid<'_>,
        matrix: &Matrix,
        size: [u32; 2],
        raster: bool,
    ) -> Option<Self> {
        let Tone::Bent(ribbons) = &mark.mark.tone else {
            return None;
        };
        let [ribbon] = ribbons.as_slice() else {
            return None;
        };
        let strips = ribbon.strips.arc();
        (Arc::strong_count(strips) > 1).then(|| Self {
            strips: Arc::downgrade(strips),
            footprint: Arc::downgrade(mark.mark.footprint.arc()),
            tone: Arc::downgrade(ribbon.artwork.bytes()),
            pixel: mark.mark.pixel.to_bits(),
            // The affine transform is already relative to the clipped mask.
            matrix: std::array::from_fn(|i| matrix[i].to_bits()),
            size,
            raster,
        })
    }
}

impl PartialEq for Key {
    fn eq(&self, other: &Self) -> bool {
        self.strips.ptr_eq(&other.strips)
            && self.footprint.ptr_eq(&other.footprint)
            && self.tone.ptr_eq(&other.tone)
            && self.pixel == other.pixel
            && self.matrix == other.matrix
            && self.size == other.size
            && self.raster == other.raster
    }
}

struct Mask {
    key: Key,
    image: Image,
    charge: usize,
    bytes: usize,
}

#[derive(Default)]
pub(in crate::render::skia) struct Masks {
    recent: VecDeque<Mask>,
    bytes: usize,
}

impl Masks {
    pub(super) fn find(&mut self, key: &Key) -> Option<(Image, usize)> {
        let pos = self.recent.iter().position(|item| item.key == *key)?;
        let entry = self.recent.remove(pos)?;
        let result = (entry.image.clone(), entry.charge);
        self.recent.push_back(entry);
        Some(result)
    }

    pub(super) fn insert(&mut self, key: Key, image: Image, charge: usize, payload: usize) {
        // Charge at least the padded rows, rounded up to a 16 KiB page
        // even when the wrapped texture reports no size.
        let bytes = payload.next_multiple_of(16 << 10).max(image.texture_size());
        if bytes > BYTES {
            return;
        }
        while self.bytes + bytes > BYTES || self.recent.len() >= ENTRIES {
            self.bytes -= self.recent.pop_front().unwrap().bytes;
        }
        self.recent.push_back(Mask {
            key,
            image,
            charge,
            bytes,
        });
        self.bytes += bytes;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use skia_safe::{AlphaType, ColorType, Data, ImageInfo, images};

    #[test]
    fn both_limits_evict_without_pinning_a_source() {
        let alpha = Arc::new(vec![255u8]);
        let key = |n| Key {
            strips: Weak::new(),
            footprint: Weak::new(),
            tone: Arc::downgrade(&alpha),
            pixel: n,
            matrix: [0; 6],
            size: [1, 1],
            raster: true,
        };
        let info = ImageInfo::new((1, 1), ColorType::Alpha8, AlphaType::Premul, None);
        let image = images::raster_from_data(&info, Data::new_copy(&[255]), 1).unwrap();
        let mut masks = Masks::default();
        masks.insert(key(0), image.clone(), 100, BYTES + 1);
        assert!(masks.recent.is_empty());
        for i in 0..=ENTRIES {
            masks.insert(key(i as u32), image.clone(), 100, 1);
        }
        assert_eq!(masks.recent.len(), ENTRIES);
        assert_eq!(masks.recent[0].key.pixel, 1);
        masks.insert(key(0), image, 100, BYTES);
        assert_eq!((masks.recent.len(), masks.bytes), (1, BYTES));
        drop(alpha);
        assert!(masks.recent[0].key.tone.upgrade().is_none());
    }
}
