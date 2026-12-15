//! Per-sample still resources, shared across nested documents and consumers.
//! Validate the original asset before emitting even a source-preserving SVG.
use super::{Context, Node, UnqualifiedAttributes};
use ncf_image::{Format, Raster, Still};
use std::{borrow::Cow, fs::File, io::Read, rc::Rc};

pub(super) struct Asset {
    still: Still,
    original: Option<(&'static str, Vec<u8>)>,
}

impl Context<'_> {
    fn asset(&mut self, image: Node) -> Result<Rc<Asset>, String> {
        let href = image.unqualified_attribute("href").unwrap_or_default();
        let format = ncf_image::reference(href).map_err(|e| self.error(image, e))?;
        let kind = format.name();
        let invalid = |e| self.error(image, &format!("invalid {kind} {href:?}: {e:#}"));
        let io_error = |e| self.error(image, &format!("{kind} {href:?}: {e}"));
        let canonical = self.resolve_local(href).canonicalize().map_err(io_error)?;
        if self.output.destination.as_ref() == Some(&canonical) {
            return Err(self.error(image, &format!("output would overwrite {kind} {href:?}")));
        }
        let key = (canonical, format);
        if let Some(found) = self.output.images.get(&key) {
            return Ok(found.clone());
        }
        if !key.0.is_file() {
            return Err(self.error(image, &format!("{kind} {href:?} must be a file")));
        }
        let file = File::open(&key.0).map_err(io_error)?;
        if file.metadata().map_err(io_error)?.len() > ncf_image::MAX_FILE_BYTES {
            return Err(self.error(
                image,
                &format!("{kind} {href:?} exceeds 256 MiB encoded limit"),
            ));
        }
        let mut bytes = Vec::new();
        file.take(ncf_image::MAX_FILE_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(io_error)?;
        let still = ncf_image::decode(format, &bytes).map_err(invalid)?;
        // Retain source bytes in the existing SVG export paths. For a pixel render,
        // use the normalized raster so resvg cannot reinterpret ICC or EXIF.
        let original = match (self.output.options.png, format) {
            (false, Format::Png) => Some(("image/png", bytes)),
            (false, Format::WebP) => Some(("image/webp", bytes)),
            _ => None,
        };
        let asset = Rc::new(Asset { still, original });
        self.output.images.insert(key, asset.clone());
        Ok(asset)
    }

    pub(crate) fn with_texture<T>(
        &mut self,
        mesh: Node,
        use_pixels: impl FnOnce(&Raster) -> Result<T, String>,
    ) -> Result<T, String> {
        let asset = self.asset(mesh)?;
        let href = mesh.unqualified_attribute("href").unwrap_or_default();
        match &asset.still {
            Still::Raster(raster) => use_pixels(raster),
            Still::Svg(svg) => {
                let raster = svg
                    .texture_size()
                    .and_then(|size| svg.rasterize(size))
                    .map_err(|e| self.error(mesh, &format!("invalid SVG {href:?}: {e:#}")))?;
                use_pixels(&raster)
            }
        }
    }

    pub(crate) fn read_image(
        &mut self,
        image: Node,
        bounds: [f32; 2],
    ) -> Result<(&'static str, String, &'static str), String> {
        use base64::{Engine, engine::general_purpose::STANDARD};
        let asset = self.asset(image)?;
        let href = image.unqualified_attribute("href").unwrap_or_default();
        let error = |e| self.error(image, &format!("image {href:?}: {e:#}"));
        let mut fit = "xMidYMid slice";
        let (mime, bytes) = if let Some((mime, bytes)) = &asset.original {
            (*mime, Cow::Borrowed(bytes.as_slice()))
        } else {
            match &asset.still {
                Still::Raster(raster) => ("image/png", Cow::Owned(raster.png().map_err(error)?)),
                Still::Svg(svg) if !self.output.options.png => {
                    ("image/svg+xml", svg.fitted_source(bounds).map_err(error)?)
                }
                Still::Svg(svg) => {
                    // The shared renderer has already applied the outer fit.
                    fit = "none";
                    // Match the native painter's maximum stretch (largest
                    // singular value), including rotated, scaled placements.
                    let [a, b, c, d, _, _] = self.scope_to_output().as_coeffs();
                    let scale = ((a + d).hypot(b - c) + (a - d).hypot(b + c)) * 0.5;
                    let density = scale.max(1.) as f32;
                    let png = svg
                        .cover(bounds, density)
                        .and_then(|r| r.png())
                        .map_err(error)?;
                    ("image/png", Cow::Owned(png))
                }
            }
        };
        Ok((mime, STANDARD.encode(bytes), fit))
    }
}
