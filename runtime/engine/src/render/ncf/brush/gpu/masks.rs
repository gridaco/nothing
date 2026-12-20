//! Immutable device-space coverage for an unchanged stretch. The caller
//! still evaluates the stroke, all paints and the original coverage limits.
use super::super::layout::FitId;
use super::{Image, Matrix, ToneMark};
use std::{
    collections::VecDeque,
    rc::Rc,
    sync::{Arc, Weak},
};

const BYTES: usize = 64 << 20;
const ENTRIES: usize = 1024;

/// Each admitted plain stretch layout owns a distinct token. Its key
/// covers the trimmed path, profile, fit precision and artwork dimensions.
/// The mesh margin also depends on pixel size. Keep only a weak identity
/// for the actual tone samples so an edit cannot pin superseded artwork.
pub(super) struct Key {
    layout: Rc<FitId>,
    tone: Weak<Vec<u8>>,
    pixel: u32,
    matrix: [u32; 6],
    size: [u32; 2],
    raster: bool,
}

impl Key {
    pub(super) fn new(
        mark: &ToneMark<'_>,
        matrix: &Matrix,
        size: [u32; 2],
        raster: bool,
    ) -> Option<Self> {
        let (layout, pixel) = mark.layout.as_ref()?;
        Some(Self {
            layout: layout.clone(),
            tone: Arc::downgrade(&mark.tone.alpha),
            pixel: *pixel,
            // The affine transform is already relative to the clipped mask.
            matrix: std::array::from_fn(|i| matrix[i].to_bits()),
            size,
            raster,
        })
    }
}

impl PartialEq for Key {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.layout, &other.layout)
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
pub(super) struct Masks {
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
            layout: Rc::default(),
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
