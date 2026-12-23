//! Whole copies of an artwork, laid one after another.
use super::Laid;
use crate::render::{ncf::placement, skia::outline::matrix};
use anyhow::{Context, Result};
use nothing_picture::{Overlap, Pixels, Place};
use skia_safe::{
    AlphaType, Canvas, ColorType, Data, IRect, ImageInfo, Point, Rect, RoundOut, images,
};

impl Laid<'_> {
    /// Resolve the mask in device space on both painters. Each copy owns
    /// one inverse map. A tessellation seam must never add ink twice, and
    /// averaging the edge samples before overlap would darken coincident
    /// opaque silhouettes. Retain four floating samples through the last
    /// copy and quantize only once, on upload.
    pub(super) fn draw_copies(
        &self,
        canvas: &Canvas,
        artwork: &Pixels,
        copies: &[Place],
        overlap: Overlap,
    ) -> Result<()> {
        let device = canvas.local_to_device_as_3x3();
        let Some(clip) = canvas.device_clip_bounds() else {
            return Ok(());
        };
        let Some(area) = IRect::intersect(&device.map_rect(self.bounds).0.round_out(), &clip)
        else {
            return Ok(());
        };
        let [width, height] = artwork.size().map(|side| side as f32);
        let bounds = Rect::from_wh(width, height);
        let visible: Vec<_> = copies
            .iter()
            .filter_map(|copy| {
                let placed = device * matrix(copy);
                let covered: IRect = placed.map_rect(bounds).0.round_out();
                Some((IRect::intersect(&covered, &area)?, placed.invert()?))
            })
            .collect();
        if visible.is_empty() {
            return Ok(());
        }
        let combine = match overlap {
            Overlap::Accumulate => placement::Overlap::Accumulate,
            Overlap::Strongest => placement::Overlap::Max,
        };
        let size = artwork.size().map(|side| side as usize);
        let stride = area.width() as usize;
        let mut mask = vec![[0_f32; 4]; stride * area.height() as usize];
        for (rect, inverse) in visible {
            for y in rect.top..rect.bottom {
                let row = (y - area.top) as usize * stride;
                for x in rect.left..rect.right {
                    let samples = &mut mask[row + (x - area.left) as usize];
                    let (x, y) = (x as f32, y as f32);
                    let mut points = [
                        Point::new(x + 0.25, y + 0.25),
                        Point::new(x + 0.75, y + 0.25),
                        Point::new(x + 0.25, y + 0.75),
                        Point::new(x + 0.75, y + 0.75),
                    ];
                    inverse.map_points_inplace(&mut points);
                    for (dst, at) in samples.iter_mut().zip(points) {
                        let at = [f64::from(at.x), f64::from(at.y)];
                        let src = placement::sample(artwork.bytes(), size, at);
                        *dst = combine.combine(*dst, src);
                    }
                }
            }
        }
        let alpha: Vec<u8> = mask
            .into_iter()
            .map(|v| (v.into_iter().sum::<f32>() * (255. / 4.)).round() as u8)
            .collect();
        let info = ImageInfo::new(area.size(), ColorType::Alpha8, AlphaType::Premul, None);
        let image = images::raster_from_data(&info, Data::new_with_owner(alpha), stride)
            .context("create scattered brush coverage")?;
        Self::draw_mask_image(canvas, &image, area, None);
        Ok(())
    }
}
