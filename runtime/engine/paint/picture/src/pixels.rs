use std::{fmt, sync::Arc};

/// Stored pixels, row by row from the top left. Everything that shows them
/// shares them.
#[derive(Clone)]
pub struct Pixels {
    size: [u32; 2],
    format: Format,
    bytes: Arc<Vec<u8>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// Red, green, blue and alpha in stored sRGB, one byte each.
    Color(Alpha),
    /// How much of each pixel is covered, one byte.
    Coverage,
}

/// How see-through pixels are stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alpha {
    /// No pixel is see-through.
    Opaque,
    /// The color is as bright as if the pixel were opaque.
    Straight,
    /// The color is already multiplied by the alpha.
    Premultiplied,
}

impl Pixels {
    /// `None` when the bytes don't fill the size exactly.
    pub fn new(size: [u32; 2], format: Format, bytes: Arc<Vec<u8>>) -> Option<Self> {
        let each = match format {
            Format::Color(_) => 4,
            Format::Coverage => 1,
        };
        let expected = (size[0] as usize)
            .checked_mul(size[1] as usize)?
            .checked_mul(each)?;
        (expected == bytes.len()).then_some(Self {
            size,
            format,
            bytes,
        })
    }

    /// Pixels across and down.
    pub fn size(&self) -> [u32; 2] {
        self.size
    }

    pub fn format(&self) -> Format {
        self.format
    }

    /// The bytes, shared. While they live, their address tells them apart
    /// from any others, so a painter can keep what it made from them.
    pub fn bytes(&self) -> &Arc<Vec<u8>> {
        &self.bytes
    }
}

impl PartialEq for Pixels {
    fn eq(&self, other: &Self) -> bool {
        self.size == other.size
            && self.format == other.format
            && (Arc::ptr_eq(&self.bytes, &other.bytes) || self.bytes == other.bytes)
    }
}

impl Eq for Pixels {}

impl fmt::Debug for Pixels {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Pixels")
            .field("size", &self.size)
            .field("format", &self.format)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_must_fill_the_size() {
        let color = Format::Color(Alpha::Straight);
        assert!(Pixels::new([2, 3], color, Arc::new(vec![0; 24])).is_some());
        assert!(Pixels::new([2, 3], color, Arc::new(vec![0; 23])).is_none());
        assert!(Pixels::new([2, 3], Format::Coverage, Arc::new(vec![0; 6])).is_some());
        assert!(Pixels::new([u32::MAX; 2], color, Arc::default()).is_none());
    }

    #[test]
    fn equal_pixels_are_equal_wherever_they_are_stored() {
        let pixels = |byte| {
            Pixels::new([2, 1], Format::Coverage, Arc::new(vec![byte; 2])).expect("two pixels")
        };
        assert_eq!(pixels(7), pixels(7));
        assert_ne!(pixels(7), pixels(8));
        let shared = pixels(7);
        assert!(Arc::ptr_eq(shared.bytes(), shared.clone().bytes()));
    }
}
