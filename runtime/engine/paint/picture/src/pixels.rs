use crate::{Shared, video_color};
use std::{fmt, sync::Arc};

/// Stored pixels, row by row from the top left. Everything that shows them
/// shares them.
#[derive(Clone, PartialEq, Eq)]
pub struct Pixels {
    size: [u32; 2],
    format: Format,
    bytes: Shared<Vec<u8>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Format {
    /// Red, green, blue and alpha in stored sRGB, one byte each.
    Color(Alpha),
    /// How much of each pixel is covered, one byte.
    Coverage,
    /// What most movies hold: one byte for each pixel says how bright it is.
    /// After all of them come one for every two by two pixels that says how blue
    /// they are, and then one that says how red. [`video_color`] is what that
    /// looks like. Both sides are even, and no pixel is see-through.
    Video,
}

impl Format {
    /// How many bytes an image takes, if it can have this size.
    pub fn bytes(self, [width, height]: [u32; 2]) -> Option<usize> {
        let pixels = (width as usize).checked_mul(height as usize)?;
        match self {
            Self::Color(_) => pixels.checked_mul(4),
            Self::Coverage => Some(pixels),
            Self::Video if (width | height) % 2 == 0 => pixels.checked_add(pixels / 2),
            Self::Video => None,
        }
    }
}

/// How see-through pixels are stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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
        (format.bytes(size)? == bytes.len()).then_some(Self {
            size,
            format,
            bytes: bytes.into(),
        })
    }

    /// Pixels across and down.
    pub fn size(&self) -> [u32; 2] {
        self.size
    }

    pub fn format(&self) -> Format {
        self.format
    }

    /// Red, green, blue and alpha of all pixels, as they are stored. Coverage has
    /// none of them.
    pub fn rgba(&self) -> Arc<Vec<u8>> {
        if let Format::Color(_) = self.format {
            return Arc::clone(self.bytes());
        }
        let [width, height] = self.size.map(|side| side as usize);
        let pixels = (0..height).flat_map(|y| (0..width).map(move |x| [x, y]));
        Arc::new(pixels.filter_map(|at| self.stored(at)).flatten().collect())
    }

    /// The color of a pixel as it is stored, with its alpha. Coverage has none.
    pub(crate) fn stored(&self, [x, y]: [usize; 2]) -> Option<[u8; 4]> {
        let [width, height] = self.size.map(|side| side as usize);
        let byte = |at: usize| self.bytes.get(at).copied();
        match self.format {
            Format::Color(_) => {
                let first = (y * width + x) * 4;
                self.bytes.get(first..first + 4)?.try_into().ok()
            }
            Format::Coverage => None,
            Format::Video => {
                let blue = width * height + y / 2 * (width / 2) + x / 2;
                let red = blue + width * height / 4;
                let bytes = [byte(y * width + x)?, byte(blue)?, byte(red)?];
                let [r, g, b] = video_color(bytes);
                Some([r, g, b, 255])
            }
        }
    }

    /// How much is covered at a point, from 0 to 1, for pixels that hold
    /// coverage. The outermost ones go on to the edge. Past it, nothing is.
    #[inline]
    pub fn coverage(&self, [x, y]: [f64; 2]) -> f32 {
        let [width, height] = self.size.map(|side| side as usize);
        if !(0.0..width as f64).contains(&x) || !(0.0..height as f64).contains(&y) {
            return 0.;
        }
        let axis = |at: f64, side: usize| {
            let from_first = (at - 0.5).clamp(0., (side - 1) as f64);
            let before = from_first as usize;
            let after = (before + 1).min(side - 1);
            (before, after, (from_first - before as f64) as f32)
        };
        let (left, right, across) = axis(x, width);
        let (top, bottom, down) = axis(y, height);
        let row = |y: usize| {
            let [a, b] = [left, right].map(|x| f32::from(self.bytes[y * width + x]));
            a + (b - a) * across
        };
        let above = row(top);
        (above + (row(bottom) - above) * down) / 255.
    }

    /// The bytes, shared. While they live, their address tells them apart
    /// from any others, so a painter can keep what it made from them.
    pub fn bytes(&self) -> &Arc<Vec<u8>> {
        self.bytes.arc()
    }
}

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
        // Six bytes for every four pixels.
        assert!(Pixels::new([2, 4], Format::Video, Arc::new(vec![0; 12])).is_some());
        assert!(Pixels::new([2, 4], Format::Video, Arc::new(vec![0; 8])).is_none());
        assert!(Pixels::new([3, 4], Format::Video, Arc::new(vec![0; 18])).is_none());
    }

    #[test]
    fn coverage_changes_evenly_between_centers_and_stops_at_the_edge() {
        let pixels = |side, bytes: &[u8]| {
            Pixels::new([side; 2], Format::Coverage, Arc::new(bytes.to_vec())).unwrap()
        };
        let one = pixels(2, &[255, 0, 0, 0]);
        // The outermost pixels go on to the edge, and nothing is past it.
        assert_eq!(one.coverage([0.1, 0.1]), 1.);
        assert_eq!(one.coverage([-0.01, 0.1]), 0.);
        assert_eq!(one.coverage([0.1, 2.]), 0.);
        assert_eq!(pixels(1, &[128]).coverage([0.9, 0.9]), 128. / 255.);
        // Halfway between centers, across, down and both.
        assert_eq!(one.coverage([1., 0.5]), 0.5);
        assert_eq!(one.coverage([0.5, 1.]), 0.5);
        assert_eq!(one.coverage([1., 1.]), 0.25);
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
