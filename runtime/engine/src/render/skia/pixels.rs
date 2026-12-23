//! A picture's pixels as Skia images.
use anyhow::{Context, Result};
use nothing_picture::{Alpha, Format, Pixels};
use skia_safe::{
    AlphaType, Canvas, ColorSpace, ColorType, Data, FilterMode, Image, ImageInfo, Paint, images,
};
use std::{
    cell::RefCell,
    collections::HashMap,
    sync::{Arc, Weak},
};

/// Images of pixels that outlive a picture. Skia knows an image by a number
/// of its own and keeps what it uploaded for that number, so unchanged pixels
/// have to come back as the same image.
#[derive(Default)]
pub(in crate::render) struct Images(RefCell<HashMap<*const Vec<u8>, Known>>);

/// Pixels and the image that shows them.
type Known = (Weak<Vec<u8>>, Image);

/// Lets Skia read pixels without copying them.
struct Shared(Arc<Vec<u8>>);

impl AsRef<[u8]> for Shared {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

impl Images {
    /// Let go of the images whose pixels nobody else holds.
    pub(in crate::render) fn sweep(&self) {
        self.0
            .borrow_mut()
            .retain(|_, (bytes, _image)| bytes.strong_count() > 1);
    }

    pub(super) fn image(&self, pixels: &Pixels) -> Result<Image> {
        let (color, alpha) = match pixels.format() {
            // Skia weighs color by coverage before it reads between pixels.
            // The color hidden in a see-through pixel must not tint the edge
            // beside it.
            Format::Color(Alpha::Straight) => {
                let weighed = ncf_image::premultiply(pixels.bytes().to_vec());
                let data = Data::new_with_owner(weighed);
                return image(pixels, ColorType::RGBA8888, AlphaType::Premul, data);
            }
            Format::Color(Alpha::Premultiplied) => (ColorType::RGBA8888, AlphaType::Premul),
            Format::Color(Alpha::Opaque) => (ColorType::RGBA8888, AlphaType::Opaque),
            Format::Coverage => (ColorType::Gray8, AlphaType::Opaque),
        };
        let bytes = pixels.bytes();
        if let Some((_, image)) = self.0.borrow().get(&Arc::as_ptr(bytes)) {
            return Ok(image.clone());
        }
        let data = Data::new_with_owner(Shared(Arc::clone(bytes)));
        let image = image(pixels, color, alpha, data)?;
        // Nobody else can bring back pixels that only the picture holds.
        if Arc::strong_count(bytes) > 2 {
            let kept = (Arc::downgrade(bytes), image.clone());
            self.0.borrow_mut().insert(Arc::as_ptr(bytes), kept);
        }
        Ok(image)
    }
}

fn image(pixels: &Pixels, color: ColorType, alpha: AlphaType, data: Data) -> Result<Image> {
    let [width, height] = pixels.size().map(|side| side as i32);
    let info = ImageInfo::new((width, height), color, alpha, ColorSpace::new_srgb());
    images::raster_from_data(&info, data, info.min_row_bytes())
        .context("create an image of a picture's pixels")
}

/// Lay pixels down at their own size.
pub(super) fn draw(canvas: &Canvas, images: &Images, pixels: &Pixels) -> Result<()> {
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    canvas.draw_image_with_sampling_options(
        images.image(pixels)?,
        (0., 0.),
        FilterMode::Linear,
        Some(&paint),
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pixels_somebody_keeps_come_back_as_the_same_image() -> Result<()> {
        let images = Images::default();
        let format = Format::Color(Alpha::Premultiplied);
        let pixels = Pixels::new([1, 1], format, Arc::new(vec![9; 4])).unwrap();
        let once = images.image(&pixels)?.unique_id();
        assert_ne!(once, images.image(&pixels)?.unique_id());
        let kept = pixels.clone();
        let first = images.image(&pixels)?.unique_id();
        drop(pixels);
        images.sweep();
        assert_eq!(first, images.image(&kept)?.unique_id());
        drop(kept);
        images.sweep();
        assert!(images.0.borrow().is_empty());
        Ok(())
    }

    #[test]
    fn an_image_reads_the_pixels_without_copying_them() -> Result<()> {
        let bytes = Arc::new(vec![255, 0, 0, 255, 0, 0, 255, 255]);
        let owner = Arc::downgrade(&bytes);
        let pixels = Pixels::new([2, 1], Format::Color(Alpha::Opaque), bytes).unwrap();
        let image = Images::default().image(&pixels)?;
        let read = image.peek_pixels().context("peek at the image")?;
        assert_eq!(read.bytes().unwrap().as_ptr(), pixels.bytes().as_ptr());
        drop(pixels);
        assert!(owner.upgrade().is_some());
        drop(image);
        assert!(owner.upgrade().is_none());
        Ok(())
    }
}
