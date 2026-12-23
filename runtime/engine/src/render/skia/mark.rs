//! Brush marks that take their tone from a picture.
mod copies;
#[cfg(feature = "skia-gpu")]
mod gpu;
mod mesh;

use super::{Kept, blend_mode, ink};
use anyhow::{Context, Result};
#[cfg(feature = "skia-gpu")]
pub(crate) use gpu::BrushBatch;
#[cfg(feature = "skia-gpu")]
pub(super) use gpu::Masks;
#[cfg(all(test, feature = "skia-gpu"))]
pub(in crate::render) use gpu::PLANE_MASKS;
use mesh::{MARGIN, Mesh, Pass};
use nothing_picture::{Ink, Mark, Tone};
#[cfg(feature = "skia-gpu")]
use skia_safe::{AlphaType, ColorType, Data, ImageInfo, Matrix, RoundOut, images, surfaces};
use skia_safe::{
    BlendMode, Canvas, Color, FilterMode, IRect, Image, MipmapMode, Paint, Path, Rect,
    SamplingOptions, TileMode, canvas::SaveLayerRec, luma_color_filter,
};
use std::cell::OnceCell;

/// A build without the device painter has no value of this type, so what
/// calls it needs no conditions.
#[cfg(not(feature = "skia-gpu"))]
pub(crate) type BrushBatch<'a> = std::convert::Infallible;

#[cfg(test)]
thread_local! {
    pub(in crate::render) static LAYERS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    pub(in crate::render) static STRETCH_MASKS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Lay the coats of a stroke through its mark. A filter around the stroke can
/// change the device grid and the precision of a layer.
pub(super) fn paint(
    canvas: &Canvas,
    kept: &Kept,
    brushes: Option<&BrushBatch<'_>>,
    filtered: bool,
    mark: &Mark,
    inks: &[Ink],
) -> Result<()> {
    let (first, upper) = inks.split_first().context("a mark needs ink")?;
    let mark = Laid::new(mark, kept);
    let bottom = ink::paint(canvas, kept, first)?;
    let blend = blend_mode(first.blend);
    #[cfg(feature = "skia-gpu")]
    let mut brushes = brushes.filter(|batch| batch.supports_parent(canvas));
    // The one flat color that a device mask can take in a single draw.
    #[cfg(feature = "skia-gpu")]
    let solid =
        !filtered && blend == BlendMode::SrcOver && upper.is_empty() && bottom.shader().is_none();
    #[cfg(not(feature = "skia-gpu"))]
    let _ = filtered;
    #[cfg(feature = "skia-gpu")]
    if solid && mark.draw_solid(canvas, &mut brushes, &bottom) {
        return Ok(());
    }
    let mut composite = Paint::default();
    composite.set_blend_mode(blend);
    let layer = SaveLayerRec::default()
        .bounds(&mark.bounds)
        .paint(&composite);
    let state = canvas.save_layer(&layer);
    #[cfg(test)]
    LAYERS.set(LAYERS.get() + 1);
    let result = (|| {
        let mut inside = Paint::default();
        inside.set_blend_mode(BlendMode::DstIn);
        #[cfg(feature = "skia-gpu")]
        let bottom = match brushes.filter(|_| solid) {
            Some(batch) => batch.first_solid(canvas, bottom),
            None => bottom,
        };
        #[cfg(feature = "skia-gpu")]
        if solid && mark.apply_full_mask(canvas, &mut brushes, &bottom, &inside) {
            return Ok(());
        }
        canvas.draw_paint(&bottom);
        for ink in upper {
            let mut upper = ink::paint(canvas, kept, ink)?;
            upper.set_blend_mode(blend_mode(ink.blend));
            canvas.draw_paint(&upper);
        }
        let layer = SaveLayerRec::default().bounds(&mark.bounds).paint(&inside);
        canvas.save_layer(&layer);
        #[cfg(test)]
        LAYERS.set(LAYERS.get() + 1);
        mark.draw(canvas, brushes)
    })();
    canvas.restore_to_count(state);
    result
}

/// A mark on its way to a canvas. Its triangles are cut only when no mask
/// that is already there can stand in for them.
struct Laid<'a> {
    mark: &'a Mark,
    kept: &'a Kept,
    footprint: Path,
    bounds: Rect,
    passes: OnceCell<Vec<Pass<'a>>>,
}

impl<'a> Laid<'a> {
    fn new(mark: &'a Mark, kept: &'a Kept) -> Self {
        let footprint = kept.paths.path(&mark.footprint);
        let margin = match mark.tone {
            Tone::Bent(_) => MARGIN * mark.pixel,
            Tone::Scattered { .. } => 0.,
        };
        Self {
            mark,
            kept,
            bounds: footprint
                .compute_tight_bounds()
                .with_outset((margin, margin)),
            footprint,
            passes: OnceCell::new(),
        }
    }

    /// One pass for each artwork that is bent along the stroke. The original
    /// lies on the contours before the advancing tip, and a limited copy of it
    /// on the tip.
    fn passes(&self) -> &[Pass<'a>] {
        self.passes.get_or_init(|| match &self.mark.tone {
            Tone::Bent(ribbons) => ribbons
                .iter()
                .filter_map(|ribbon| Pass::new(ribbon, self.mark.pixel))
                .collect(),
            Tone::Scattered { .. } => Vec::new(),
        })
    }

    /// Draw one alpha mask for the entire paint stack. Stretch takes the
    /// largest tone across folds. Scatter combines each whole copy once.
    fn draw(&self, canvas: &Canvas, _brushes: Option<&BrushBatch<'_>>) -> Result<()> {
        if let Tone::Scattered {
            artwork,
            copies,
            overlap,
        } = &self.mark.tone
        {
            return self.draw_copies(canvas, artwork, copies, *overlap);
        }
        #[cfg(test)]
        STRETCH_MASKS.set(STRETCH_MASKS.get() + 1);
        #[cfg(feature = "skia-gpu")]
        if canvas.recorder().is_some() {
            return self.draw_mask(canvas, _brushes);
        }
        let mut luma = Paint::default();
        luma.set_color_filter(luma_color_filter::new());
        self.cover(canvas, &luma)
    }

    fn draw_mask_image(canvas: &Canvas, image: &Image, area: IRect, paint: Option<&Paint>) {
        canvas.save();
        canvas.reset_matrix();
        canvas.draw_image(image, (area.left as f32, area.top as f32), paint);
        canvas.restore();
    }

    fn cover(&self, canvas: &Canvas, restore: &Paint) -> Result<()> {
        let passes = self.passes();
        let images: Vec<_> = passes
            .iter()
            .map(|pass| self.kept.images.image(pass.artwork))
            .collect::<Result<_>>()?;
        let state = canvas.save_layer(&SaveLayerRec::default().bounds(&self.bounds).paint(restore));
        let draw = |image: &Image, mesh: &Mesh| {
            let mut tone = Paint::default();
            tone.set_shader(image.to_shader(
                (TileMode::Clamp, TileMode::Clamp),
                SamplingOptions::new(FilterMode::Linear, MipmapMode::Linear),
                None,
            ));
            // On opaque gray, lighten keeps the larger value.
            tone.set_blend_mode(BlendMode::Lighten);
            canvas.draw_vertices(&mesh.vertices(), BlendMode::Modulate, &tone);
        };
        for (pass, image) in passes.iter().zip(&images) {
            draw(image, &pass.body);
        }
        // A real sample, even zero tone, is opaque gray. Only a pixel
        // center missed by every part may use the extra edge samples for
        // antialiasing. Otherwise an extended row can win a crossing.
        if passes.iter().any(|pass| pass.fringe.is_some()) {
            let mut behind = Paint::default();
            behind.set_blend_mode(BlendMode::DstOver);
            let layer =
                canvas.save_layer(&SaveLayerRec::default().bounds(&self.bounds).paint(&behind));
            for (pass, image) in passes.iter().zip(&images) {
                if let Some(fringe) = &pass.fringe {
                    draw(image, fringe);
                }
            }
            canvas.restore_to_count(layer);
        }
        canvas.restore_to_count(state);
        let mut inside = Paint::default();
        inside.set_blend_mode(BlendMode::DstIn);
        let state = canvas.save_layer(&SaveLayerRec::default().bounds(&self.bounds).paint(&inside));
        let mut white = Paint::default();
        white.set_color(Color::WHITE).set_anti_alias(true);
        canvas.draw_path(&self.footprint, &white);
        canvas.restore_to_count(state);
        Ok(())
    }
}

#[cfg(feature = "skia-gpu")]
impl Laid<'_> {
    fn can_compute(&self) -> bool {
        matches!(&self.mark.tone, Tone::Bent(ribbons) if (1..=2).contains(&ribbons.len()))
    }

    /// Apply the coverage straight to the isolated paint layer.
    /// DstIn leaves pixels outside an image untouched. The image must
    /// cover every pixel in the isolated layer.
    fn apply_full_mask(
        &self,
        canvas: &Canvas,
        brushes: &mut Option<&BrushBatch<'_>>,
        bottom: &Paint,
        inside: &Paint,
    ) -> bool {
        if !self.can_compute() {
            return false;
        }
        let Some(batch) = *brushes else {
            return false;
        };
        if !canvas.is_clip_rect() {
            return false;
        }
        let matrix = canvas.local_to_device_as_3x3();
        if !matrix.is_finite() || matrix.has_perspective() {
            return false;
        }
        let area = if canvas.recorder().is_some() {
            // Compare the uncut Graphite extent before intersecting the clip.
            let area: IRect = matrix.map_rect(self.bounds).0.round_out();
            if canvas.device_clip_bounds() != Some(area) {
                return false;
            }
            area
        } else {
            // On raster planes the mask is computed for the actual layer.
            let Some(area) = batch.plane_area(canvas) else {
                return false;
            };
            if !gpu::compute_plane_mask(area) {
                return self.paint_small_plane(canvas, bottom, area, &matrix);
            }
            area
        };
        // A failed attempt can already have reserved batch storage. Keep
        // the ordinary mask layer and raster fallback, without retrying it.
        *brushes = None;
        let Some(image) = batch.cover(self, area, &matrix) else {
            return false;
        };
        #[cfg(test)]
        STRETCH_MASKS.set(STRETCH_MASKS.get() + 1);
        if !batch.paint_plane_mask(canvas, &image, bottom) {
            canvas.draw_paint(bottom);
            Self::draw_mask_image(canvas, &image, area, Some(inside));
        }
        true
    }

    /// A single Graphite Lighten draw can lose earlier triangles at
    /// crossings. Resolve the entire mark at device resolution before
    /// painting it, using the original raster path for unsupported masks.
    fn draw_mask(&self, canvas: &Canvas, brushes: Option<&BrushBatch<'_>>) -> Result<()> {
        let matrix = canvas.local_to_device_as_3x3();
        let Some(clip) = canvas.device_clip_bounds() else {
            return Ok(());
        };
        let Some(area) = IRect::intersect(&matrix.map_rect(self.bounds).0.round_out(), &clip)
        else {
            return Ok(());
        };
        let image = match brushes.and_then(|b| b.cover(self, area, &matrix)) {
            Some(image) => image,
            None => self.cpu_mask(area, &matrix)?,
        };
        Self::draw_mask_image(canvas, &image, area, None);
        Ok(())
    }

    fn cpu_mask(&self, area: IRect, matrix: &Matrix) -> Result<Image> {
        let mut surface = surfaces::raster_n32_premul(area.size())
            .context("allocate the coverage of tonal artwork")?;
        let pixels = surface.canvas();
        pixels.translate((-area.left as f32, -area.top as f32));
        pixels.concat(matrix);
        self.cover(pixels, &Paint::default())?;
        Self::tone_alpha(&mut surface)
    }

    /// Only opaque Gray8 samples and transparent black enter the isolated
    /// N32 surface. Lighten and DstOver preserve equal RGB, so luminance
    /// is that same byte. DstIn scales it just as it would scale alpha.
    /// Upload one coverage byte per pixel without a luma filter pass.
    fn tone_alpha(surface: &mut skia_safe::Surface) -> Result<Image> {
        let map = surface.peek_pixels().context("read tonal coverage")?;
        let width = map.width() as usize;
        let mut alpha = Vec::with_capacity(width * map.height() as usize);
        for row in map
            .bytes()
            .context("read tonal pixels")?
            .chunks(map.row_bytes())
        {
            // Both RGBA and BGRA store a gray channel first.
            alpha.extend(row[..width * 4].chunks_exact(4).map(|p| p[0]));
        }
        let info = ImageInfo::new(map.dimensions(), ColorType::Alpha8, AlphaType::Premul, None);
        images::raster_from_data(&info, Data::new_with_owner(alpha), width)
            .context("create tonal coverage")
    }
}

#[cfg(all(test, feature = "skia-gpu"))]
mod tests {
    use super::*;
    use crate::render::ncf::samples::{Stroke, coverage};
    use skia_safe::Point;

    #[test]
    fn isolated_tone_upload_matches_luma_at_edges_and_crossings() -> Result<()> {
        let art = coverage(|x, y| (x + 100 * y) as u8);
        let mark = Stroke {
            ends: [0., 12.],
            reveal: Some([0., 0.92]),
            ..Stroke::new(&art, "M10 60H110M50 10L70 120Q140 120 115 45", 20.)
        };
        let (mark, kept) = (mark.mark(None), Kept::default());
        let mark = Laid::new(&mark, &kept);
        assert_eq!(mark.passes().len(), 2);
        for rotation in [0., 17.] {
            let mut surface = surfaces::raster_n32_premul((151, 143)).unwrap();
            let canvas = surface.canvas();
            canvas.translate((-3.25, 1.75));
            canvas.rotate(rotation, Some(Point::new(75., 70.)));
            mark.cover(canvas, &Paint::default())?;
            let upload = Laid::tone_alpha(&mut surface)?;
            assert_eq!(upload.color_type(), ColorType::Alpha8);
            surface.canvas().clear(Color::TRANSPARENT);
            mark.draw(surface.canvas(), None)?;
            let reference = surface.peek_pixels().unwrap();
            let alpha = upload.peek_pixels().unwrap();
            for (rgba, mask) in reference
                .bytes()
                .unwrap()
                .chunks(reference.row_bytes())
                .zip(alpha.bytes().unwrap().chunks(alpha.row_bytes()))
            {
                assert!(
                    rgba.chunks_exact(4)
                        .zip(mask)
                        .all(|(p, &a)| p == [0, 0, 0, a])
                );
            }
        }
        Ok(())
    }
}
