//! A linked SVG is a self-contained image document. Resolve its viewport
//! separately from the caller's cover fit or texture coordinate mapping.
mod limits;

#[cfg(feature = "decode")]
use crate::Raster;
use crate::{Format, check_size, decode_raster};
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use data_url::DataUrl;
#[cfg(feature = "decode")]
use resvg::tiny_skia;
use roxmltree::{Document, Node, ParsingOptions};
use std::{borrow::Cow, ops::Range, sync::Arc};
use svgtypes::{Length, LengthUnit};

const SVG_NS: &str = "http://www.w3.org/2000/svg";

/// A logical viewport and the grid on which to sample it. The tree already
/// includes the document's own viewBox transform.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fit {
    pub bounds: [f32; 2],
    pub size: [u32; 2],
    pub transform: usvg::Transform,
}

impl Fit {
    fn new(bounds: [f32; 2], size: [u32; 2], transform: usvg::Transform) -> Result<Self> {
        ensure!(transform.is_valid(), "invalid SVG sampling transform");
        Ok(Self {
            bounds,
            size,
            transform,
        })
    }
}

/// A fixed-size document can keep its vector tree between renders. Without
/// intrinsic proportions, percentages must be resolved at each paint size.
#[derive(Debug)]
pub struct Svg {
    source: String,
    view: View,
}

#[derive(Debug)]
enum View {
    Fixed(Arc<usvg::Tree>),
    /// Byte offset after the outer svg tag name for the concrete dimensions.
    Responsive(usize),
}

impl Svg {
    /// Self-contained XML for an SVG export. This preserves the original
    /// source spelling except where sizing or embedded media needed resolving.
    pub fn source(&self) -> &[u8] {
        self.source.as_bytes()
    }

    pub fn intrinsic(&self) -> Option<[f32; 2]> {
        match &self.view {
            View::Fixed(tree) => Some([tree.size().width(), tree.size().height()]),
            View::Responsive(_) => None,
        }
    }

    /// Preserve an intrinsic document for vector export. For an SVG without
    /// proportions, fix its viewport in local units before any output scaling.
    pub fn fitted_source(&self, bounds: [f32; 2]) -> Result<Cow<'_, [u8]>> {
        valid_bounds(bounds)?;
        let View::Responsive(at) = self.view else {
            return Ok(Cow::Borrowed(self.source()));
        };
        let [w, h] = bounds;
        let mut xml = self.source.clone();
        xml.insert_str(at, &format!(r#" width="{w}" height="{h}""#));
        Ok(Cow::Owned(xml.into_bytes()))
    }

    /// Size the visible paint rectangle at device density. If necessary,
    /// reduce the resolution uniformly to stay within the image budget.
    /// The dimensions of cropped-away artwork do not enter this calculation.
    pub fn sample_size(bounds: [f32; 2], density: f32) -> Result<[u32; 2]> {
        valid_bounds(bounds)?;
        ensure!(
            density.is_finite() && density > 0.,
            "invalid SVG sampling density"
        );
        let [w, h] = bounds.map(f64::from);
        let scale = f64::from(density)
            .min(f64::from(crate::MAX_DIMENSION) / w.max(h))
            .min((crate::MAX_PIXELS as f64 / (w * h)).sqrt());
        let extent = bounds.map(|n| (f64::from(n) * scale) as f32);
        let mut size = extent.map(|n| n.ceil().max(1.) as u32);
        if u64::from(size[0]) * u64::from(size[1]) > crate::MAX_PIXELS {
            // Rounding up can add a row or column beyond the budget.
            size = extent.map(|n| n.floor().max(1.) as u32);
        }
        check_size(size)?;
        Ok(size)
    }

    /// Centered cover for an image paint. Map the returned pixels to the
    /// exact logical bounds with no further aspect correction. The root SVG
    /// viewBox and its own aspect settings are already part of the vector tree.
    pub fn cover_fit(&self, bounds: [f32; 2], density: f32) -> Result<Fit> {
        let size = Self::sample_size(bounds, density)?;
        let [w, h] = bounds.map(f64::from);
        let [px, py] = size.map(f64::from);
        let sx = px / w;
        let sy = py / h;
        let transform = if let Some([iw, ih]) = self.intrinsic() {
            // Fit continuously in paint space, then account for the integer
            // grid. Rounding the fitted extent first would change the crop.
            let (iw, ih) = (f64::from(iw), f64::from(ih));
            let fit = (w / iw).max(h / ih);
            usvg::Transform::from_row(
                (fit * sx) as f32,
                0.,
                0.,
                (fit * sy) as f32,
                ((w - iw * fit) * sx * 0.5) as f32,
                ((h - ih * fit) * sy * 0.5) as f32,
            )
        } else {
            usvg::Transform::from_scale(sx as f32, sy as f32)
        };
        Fit::new(bounds, size, transform)
    }

    /// Sample the entire source for a mesh texture. Mesh grids do not crop.
    pub fn texture_fit(&self, viewport: [u32; 2]) -> Result<Fit> {
        check_size(viewport)?;
        let [w, h] = viewport.map(|n| n as f32);
        let [iw, ih] = self.intrinsic().unwrap_or([w, h]);
        Fit::new(
            [w, h],
            viewport,
            usvg::Transform::from_scale(w / iw, h / ih),
        )
    }

    /// Resolve percentages at logical size. A device scale change alone
    /// never requires another parse, even for a responsive document.
    pub fn tree(&self, bounds: [f32; 2]) -> Result<Arc<usvg::Tree>> {
        valid_bounds(bounds)?;
        match &self.view {
            View::Fixed(tree) => Ok(Arc::clone(tree)),
            View::Responsive(_) => {
                // usvg otherwise auto-sizes to artwork bounds and loses margins.
                let xml = self.fitted_source(bounds)?;
                Ok(Arc::new(build_tree(std::str::from_utf8(&xml)?)?))
            }
        }
    }
}

#[cfg(feature = "decode")]
impl Svg {
    /// Rasterize a centered cover for the CPU preview.
    pub fn cover(&self, bounds: [f32; 2], density: f32) -> Result<Raster> {
        self.draw(self.cover_fit(bounds, density)?)
    }

    /// Rasterize the entire source for a mesh texture.
    pub fn rasterize(&self, viewport: [u32; 2]) -> Result<Raster> {
        self.draw(self.texture_fit(viewport)?)
    }

    fn draw(&self, fit: Fit) -> Result<Raster> {
        let [width, height] = fit.size;
        let tree = self.tree(fit.bounds)?;
        limits::cpu_strokes(tree.root(), fit.transform)?;
        let mut surface = tiny_skia::Pixmap::new(width, height).context("invalid SVG viewport")?;
        resvg::render(&tree, fit.transform, &mut surface.as_mut());
        let mut rgba = surface.take();
        // All still-image consumers receive straight channels. Undo tiny-skia
        // premultiplication in place without an additional surface allocation.
        for pixel in rgba.as_chunks_mut::<4>().0 {
            let a = u16::from(pixel[3]);
            if a != 0 && a != 255 {
                for c in &mut pixel[..3] {
                    *c = ((u16::from(*c) * 255 + a / 2) / a).min(255) as u8;
                }
            }
        }
        Ok(Raster {
            size: fit.size,
            rgba,
        })
    }
}

fn valid_bounds(bounds: [f32; 2]) -> Result<()> {
    ensure!(
        bounds.iter().all(|v| v.is_finite() && *v > 0.),
        "invalid SVG viewport"
    );
    Ok(())
}

fn build_tree(xml: &str) -> Result<usvg::Tree> {
    let resolvers = usvg::Resolvers {
        // The library's default resolver opens local files. Permit only the
        // normalized PNGs inserted by embedded_image(), even in filters.
        image_href: usvg::ImageHrefResolver {
            resolve_string: Box::new(|_, _, _| None),
            resolve_data: Box::new(|mime, bytes, _, _| {
                (mime == "image/png").then_some(usvg::ImageKind::PNG(bytes))
            }),
        },
    };
    Ok(usvg::Tree::from_str(
        xml,
        &usvg::Options::default(),
        &resolvers,
    )?)
}

fn absolute_dimension(root: Node, name: &str) -> Result<Option<f32>> {
    let Some(value) = root.attribute(name).map(str::trim).filter(|s| *s != "auto") else {
        return Ok(None);
    };
    let length = value
        .parse::<Length>()
        .with_context(|| format!("invalid SVG {name}"))?;
    ensure!(length.number > 0., "invalid SVG {name}");
    let factor = match length.unit {
        LengthUnit::Percent => return Ok(None),
        LengthUnit::None | LengthUnit::Px => 1.,
        LengthUnit::In => 96.,
        LengthUnit::Cm => 96. / 2.54,
        LengthUnit::Mm => 96. / 25.4,
        LengthUnit::Pt => 96. / 72.,
        LengthUnit::Pc => 16.,
        LengthUnit::Em | LengthUnit::Ex => bail!("SVG {name} needs a font-independent unit"),
    };
    let px = (length.number * factor) as f32;
    ensure!(px.is_finite() && px > 0., "invalid SVG {name}");
    Ok(Some(px))
}

fn view_box(value: &str) -> Result<[f32; 2]> {
    let mut numbers = svgtypes::NumberListParser::from(value);
    let mut coords = [0f32; 4];
    for n in &mut coords {
        *n = numbers
            .next()
            .context("invalid SVG viewBox")?
            .context("invalid SVG viewBox")? as f32;
    }
    let [x, y, w, h] = coords;
    ensure!(
        numbers.next().is_none() && w > 0. && h > 0. && (x + w).is_finite() && (y + h).is_finite(),
        "invalid SVG viewBox"
    );
    Ok([w, h])
}

type Edit = (Range<usize>, String);

/// A single dimension plus a viewBox determines both dimensions. Leaving
/// the other dimension blank would make usvg mix pixels and viewBox units.
fn sizing(root: Node, edits: &mut Vec<Edit>, extra: &mut String) -> Result<bool> {
    let w = absolute_dimension(root, "width")?;
    let h = absolute_dimension(root, "height")?;
    let view = root.attribute("viewBox").map(view_box).transpose()?;
    let size = match (w, h, view) {
        (Some(_), Some(_), _) => return Ok(true),
        (Some(w), None, Some([vw, vh])) => Some([w, w * (vh / vw)]),
        (None, Some(h), Some([vw, vh])) => Some([h * (vw / vh), h]),
        (_, _, size) => size,
    };
    for (i, name) in ["width", "height"].into_iter().enumerate() {
        if let Some(attr) = root.attribute_node(name) {
            edits.push((attr.range(), String::new()));
        }
        // A viewBox alone already resolves to its own extent.
        if let Some(size) = size
            && (w.is_some() || h.is_some())
        {
            ensure!(size[i].is_finite() && size[i] > 0., "invalid SVG {name}");
            extra.push_str(&format!(" {name}=\"{}\"", size[i]));
        }
    }
    Ok(size.is_some())
}

fn embedded_image(href: &str, remaining: &mut u64) -> Result<String> {
    let url = DataUrl::process(href).context("invalid SVG data URL")?;
    let mime = url.mime_type();
    let format = match (mime.type_.as_str(), mime.subtype.as_str()) {
        ("image", "png") => Format::Png,
        ("image", "jpeg" | "jpg") => Format::Jpeg,
        ("image", "webp") => Format::WebP,
        ("image", "gif") => Format::Gif,
        _ => bail!("embedded SVG image requires a supported still raster"),
    };
    let (bytes, _) = url.decode_to_vec().context("invalid SVG image data")?;
    let raster = decode_raster(format, &bytes).context("embedded SVG image")?;
    let [w, h] = raster.size;
    *remaining = remaining
        .checked_sub(u64::from(w) * u64::from(h))
        .context("embedded SVG images exceed pixel limit")?;
    // resvg's nested image decoders do not share our orientation, profile,
    // GIF logical canvas or animation rules. Supply the resolved pixels.
    Ok(format!(
        "data:image/png;base64,{}",
        STANDARD.encode(raster.png()?)
    ))
}

fn check_style(value: &str) -> Result<()> {
    let css = value.to_ascii_lowercase();
    ensure!(!css.contains("@import"), "external SVG stylesheet");
    ensure!(
        !css.contains("@keyframes")
            && !css.contains("@-webkit-keyframes")
            && !css.split([';', '{']).any(|part| {
                part.split_once(':').is_some_and(|(name, _)| {
                    name.trim()
                        .trim_start_matches("-webkit-")
                        .starts_with("animation")
                })
            }),
        "animated SVG is not a still image"
    );
    for url in css.split("url(").skip(1) {
        ensure!(
            url.trim_start()
                .trim_start_matches(['\'', '"'])
                .starts_with('#'),
            "external SVG resource"
        );
    }
    Ok(())
}

/// Validate before preserving source bytes in the exported SVG. The renderer
/// separately blocks file access via its image resolver.
fn static_content(doc: &Document, edits: &mut Vec<Edit>) -> Result<()> {
    let root = doc.root_element();
    let mut remaining = crate::MAX_PIXELS;
    let mut arcs = 1_000_000;
    for node in doc.descendants() {
        if !node.is_element() {
            ensure!(
                node.pi().is_none_or(|pi| pi.target != "xml-stylesheet"),
                "external SVG stylesheet"
            );
            continue;
        }
        let name = node.tag_name().name();
        match name {
            "script" => bail!("scripted SVG is not a still image"),
            "animate" | "animateTransform" | "animateMotion" | "animateColor" | "set"
            | "discard" => bail!("animated SVG is not a still image"),
            "text" => bail!("convert SVG text to paths before linking the image"),
            "foreignObject" | "iframe" | "object" | "embed" | "audio" | "video" => {
                bail!("unsupported SVG {name}")
            }
            "path" => {
                if let Some(data) = node.attribute("d") {
                    limits::arcs(data, &mut arcs)?;
                }
            }
            "style" => {
                let stylesheet: String = node
                    .children()
                    .filter(Node::is_text)
                    .filter_map(|n| n.text())
                    .collect();
                check_style(&stylesheet)?;
            }
            _ => {}
        }
        // Artwork is SVG. Descriptive metadata may carry non-rendering
        // namespaces (for instance RDF from a drawing application).
        ensure!(
            node.tag_name().namespace() == root.tag_name().namespace()
                || node.ancestors().any(|n| n.has_tag_name("metadata")),
            "foreign SVG element namespace"
        );
        for attr in node.attributes() {
            ensure!(
                !attr
                    .name()
                    .get(..2)
                    .is_some_and(|s| s.eq_ignore_ascii_case("on")),
                "scripted SVG is not a still image"
            );
            ensure!(
                attr.name() != "base"
                    || attr.namespace() != Some("http://www.w3.org/XML/1998/namespace"),
                "external SVG base"
            );
            let value = attr.value().trim();
            if attr.name() == "href" {
                if value.starts_with('#') {
                    continue;
                }
                ensure!(
                    matches!(name, "image" | "feImage")
                        && value
                            .get(..5)
                            .is_some_and(|prefix| prefix.eq_ignore_ascii_case("data:")),
                    "external SVG resource"
                );
                edits.push((attr.range_value(), embedded_image(value, &mut remaining)?));
            } else if attr.name() == "style"
                || value
                    .get(..4)
                    .is_some_and(|prefix| prefix.eq_ignore_ascii_case("url("))
            {
                check_style(value)?;
            }
        }
    }
    Ok(())
}

pub fn parse(bytes: &[u8]) -> Result<Svg> {
    ensure!(
        bytes.len() as u64 <= crate::MAX_FILE_BYTES,
        "SVG exceeds encoded limit"
    );
    let xml = std::str::from_utf8(bytes).context("SVG requires UTF-8")?;
    let doc = Document::parse_with_options(
        xml,
        ParsingOptions {
            nodes_limit: 1_000_000,
            ..Default::default()
        },
    )
    .context("parse SVG XML")?;
    let root = doc.root_element();
    ensure!(
        root.tag_name().name() == "svg"
            && matches!(root.tag_name().namespace(), None | Some(SVG_NS)),
        "expected an SVG document element"
    );
    let mut edits = Vec::new();
    let mut extra = String::new();
    if root.tag_name().namespace().is_none() {
        extra.push_str(&format!(" xmlns=\"{SVG_NS}\""));
    }
    let fixed = sizing(root, &mut edits, &mut extra)?;
    let at = root.range().start
        + xml[root.range()]
            .find([' ', '\t', '\n', '\r', '>', '/'])
            .context("invalid SVG root")?;
    if !extra.is_empty() {
        edits.push((at..at, extra));
    }

    static_content(&doc, &mut edits)?;

    // Copy only once, even when many raster images need normalization.
    edits.sort_unstable_by_key(|(range, _)| range.start);
    let mut source = String::with_capacity(xml.len());
    let mut start = 0;
    for (range, replacement) in edits {
        source.push_str(&xml[start..range.start]);
        source.push_str(&replacement);
        start = range.end;
    }
    source.push_str(&xml[start..]);

    let tree = build_tree(&source)?;
    let view = if fixed {
        View::Fixed(Arc::new(tree))
    } else {
        View::Responsive(at)
    };
    Ok(Svg { source, view })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fitting_preserves_the_logical_viewport_and_borrows_fixed_trees() {
        let fixed = parse(br#"<svg width="20" height="10"/>"#).unwrap();
        let cover = fixed.cover_fit([5.5, 10.], 1.).unwrap();
        assert_eq!(cover.size, [6, 10]);
        assert_eq!(
            cover.transform,
            usvg::Transform::from_row(12. / 11., 0., 0., 1., -87. / 11., 0.)
        );
        let full = fixed.texture_fit([40, 10]).unwrap();
        assert_eq!(full.transform, usvg::Transform::from_scale(2., 1.));
        let first = fixed.tree(cover.bounds).unwrap();
        let second = fixed.tree(full.bounds).unwrap();
        assert!(std::ptr::eq(&*first, &*second));
        assert!(fixed.texture_fit([0, 10]).is_err());

        let responsive = parse(br#"<svg><rect width="50%" height="100%"/></svg>"#).unwrap();
        let fit = responsive.cover_fit([5.25, 4.], 2.).unwrap();
        let tree = responsive.tree(fit.bounds).unwrap();
        assert_eq!(tree.size().width(), 5.25);
        assert_eq!(tree.root().bounding_box().unwrap().width(), 2.625);
        assert_eq!(fit.size, [11, 8]);
        assert_eq!(fit.transform.sx, 11. / 5.25);
    }

    #[cfg(feature = "decode")]
    fn pixel(raster: &Raster, x: usize, y: usize) -> &[u8] {
        let start = (y * raster.size[0] as usize + x) * 4;
        &raster.rgba[start..start + 4]
    }

    #[cfg(feature = "decode")]
    #[test]
    fn viewbox_origin_fragments_styles_and_alpha_survive_resampling() {
        fn can_share<T: Send + Sync>() {}
        can_share::<Svg>();
        let xml = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="-8 4 16 8">
            <style>.ink {fill: #00ff00; fill-opacity:.5}</style>
            <defs><rect id="box" x="-6" y="6" width="4" height="4"/></defs>
            <use href="#box" class="ink"/>
        </svg>"##;
        let svg = parse(xml).unwrap();
        assert_eq!(svg.source(), xml);
        assert_eq!(svg.fitted_source([32., 32.]).unwrap().as_ref(), xml);
        assert_eq!(svg.intrinsic(), Some([16., 8.]));
        for scale in [1, 8] {
            let raster = svg.rasterize([16 * scale, 8 * scale]).unwrap();
            let center = 4 * scale as usize;
            assert_eq!(pixel(&raster, center, center), [0, 255, 0, 128]);
            assert_eq!(pixel(&raster, 0, 0), [0; 4]);
        }
    }

    #[cfg(feature = "decode")]
    #[test]
    fn displacement_uses_the_signed_scale_once() {
        // The red map reads the stripe at x + scale / 2. Its left edge
        // therefore moves in the opposite direction by half the scale.
        for (scale, left) in [(0, 6), (4, 4), (-4, 8)] {
            let xml = format!(
                r#"<svg width="16" height="8">
                    <filter id="shift" filterUnits="userSpaceOnUse"
                            x="0" y="0" width="16" height="8">
                        <feFlood flood-color="red" result="map"/>
                        <feDisplacementMap in="SourceGraphic" in2="map" scale="{scale}"
                            xChannelSelector="R" yChannelSelector="G"/>
                    </filter>
                    <rect x="6" width="4" height="8" filter="url(#shift)"/>
                </svg>"#
            );
            let svg = parse(xml.as_bytes()).unwrap();
            let image = svg.rasterize([16, 8]).unwrap();
            for x in 0..16 {
                let alpha = if (left..left + 4).contains(&x) {
                    255
                } else {
                    0
                };
                assert_eq!(pixel(&image, x, 4)[3], alpha, "scale {scale}, x {x}");
            }
        }
    }

    #[cfg(feature = "decode")]
    #[test]
    fn radial_gradient_starts_at_the_inner_circle_and_interpolates_in_light() {
        let svg = parse(
            br#"<svg width="17" height="17">
                <radialGradient id="ramp" gradientUnits="userSpaceOnUse"
                        cx="8.5" cy="8.5" fr="4" r="8" color-interpolation="linearRGB">
                    <stop offset="0" stop-color="black"/>
                    <stop offset="1" stop-color="white"/>
                </radialGradient>
                <rect width="17" height="17" fill="url(#ramp)"/>
            </svg>"#,
        )
        .unwrap();
        let image = svg.cover([17., 17.], 1.).unwrap();
        assert_eq!(pixel(&image, 10, 8), [0, 0, 0, 255]);
        // Radius six is halfway from black to white in linear light.
        let mid = pixel(&image, 14, 8);
        assert!(mid[..3].iter().all(|v| v.abs_diff(188) <= 1), "{mid:?}");
        assert_eq!(mid[3], 255);
        assert_eq!(pixel(&image, 16, 8), [255; 4]);
    }

    #[cfg(feature = "decode")]
    #[test]
    fn cover_samples_only_the_visible_center_at_device_density() {
        // The full cover would be 640,000 pixels wide. Only the middle
        // 96 pixels need sampling, with the center square enlarged to 64.
        let svg = parse(
            br#"<svg viewBox="0 0 10000 1">
            <rect x="4999.5" width="1" height="1" fill="red"/>
        </svg>"#,
        )
        .unwrap();
        let image = svg.cover([6., 4.], 16.).unwrap();
        assert_eq!(image.size, [96, 64]);
        for x in 0..96 {
            let expected = if (16..80).contains(&x) {
                [255, 0, 0, 255]
            } else {
                [0; 4]
            };
            assert_eq!(pixel(&image, x, 16), expected);
        }
        // The root SVG's own meet fit leaves horizontal bands. Covering
        // a wide rectangle crops both bands, without a second inner fit.
        let square = parse(
            br#"<svg width="20" height="20" viewBox="0 0 2 1">
            <rect width="2" height="1" fill="blue"/>
        </svg>"#,
        )
        .unwrap();
        let cropped = square.cover([80., 40.], 1.).unwrap();
        assert!(
            cropped
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .all(|px| *px == [0, 0, 255, 255])
        );
    }

    #[test]
    fn sampling_budget_preserves_logical_size_and_bounds_allocations() {
        assert_eq!(Svg::sample_size([10.25, 12.5], 2.).unwrap(), [21, 25]);
        assert_eq!(Svg::sample_size([512., 512.], 32.).unwrap(), [4096; 2]);
        assert_eq!(Svg::sample_size([8192., 10.], 30.).unwrap(), [8192, 10]);
        for bounds in [[9000., 6000.], [1., 1e20], [1e20, 1.]] {
            check_size(Svg::sample_size(bounds, 16.).unwrap()).unwrap();
        }
        for invalid in [-1., 0., f32::NAN, f32::INFINITY] {
            assert!(Svg::sample_size([invalid, 1.], 1.).is_err());
            assert!(Svg::sample_size([1., 2.], invalid).is_err());
        }
    }

    #[cfg(feature = "decode")]
    #[test]
    fn absolute_dimensions_establish_the_inner_svg_viewport() {
        let svg = parse(
            br#"<svg width="20" height="20" viewBox="0 0 2 1">
            <rect width="2" height="1" fill="red"/>
        </svg>"#,
        )
        .unwrap();
        assert_eq!(svg.intrinsic(), Some([20., 20.]));
        let img = svg.rasterize([20, 20]).unwrap();
        assert_eq!(pixel(&img, 1, 4), [0; 4]);
        assert_eq!(pixel(&img, 1, 5), [255, 0, 0, 255]);
        assert_eq!(pixel(&img, 1, 15), [0; 4]);
        for root in [
            r#"width="1in""#,
            r#"height="48px""#,
            r#"width="auto" height="36pt""#,
        ] {
            let xml = format!(r#"<svg {root} viewBox="0,0,8,4"/>"#);
            let svg = parse(xml.as_bytes()).unwrap();
            assert_eq!(svg.intrinsic(), Some([96., 48.]));
            assert_eq!(parse(svg.source()).unwrap().intrinsic(), svg.intrinsic());
        }
    }

    #[cfg(feature = "decode")]
    #[test]
    fn no_aspect_ratio_uses_paint_bounds_including_empty_margins() {
        let svg = parse(
            br#"<svg>
            <rect width="8" height="8" fill="red"/>
            <rect x="90%" width="10%" height="100%" fill="blue"/>
        </svg>"#,
        )
        .unwrap();
        assert_eq!(svg.intrinsic(), None);
        for width in [80, 100] {
            let img = svg.rasterize([width, 40]).unwrap();
            assert_eq!(pixel(&img, 3, 3), [255, 0, 0, 255]);
            let start = width as usize * 9 / 10;
            assert_eq!(pixel(&img, start - 1, 30), [0; 4]);
            assert_eq!(pixel(&img, start, 30), [0, 0, 255, 255]);
        }
        let bounds = [80., 40.];
        let zoom = svg.cover(bounds, 4.).unwrap();
        assert_eq!(zoom.size, [320, 160]);
        assert_eq!(pixel(&zoom, 31, 31), [255, 0, 0, 255]);
        assert_eq!(pixel(&zoom, 32, 31), [0; 4]);
        assert_eq!(pixel(&zoom, 287, 31), [0; 4]);
        assert_eq!(pixel(&zoom, 288, 31), [0, 0, 255, 255]);
        let exported = parse(&svg.fitted_source(bounds).unwrap()).unwrap();
        assert_eq!(exported.intrinsic(), Some(bounds));
        assert_eq!(exported.rasterize(zoom.size).unwrap().rgba, zoom.rgba);
        assert_eq!(svg.intrinsic(), None); // exporting a paint cannot give a mesh its grid
        assert!(svg.rasterize([u32::MAX, 1]).is_err());
        assert!(svg.rasterize([0, 1]).is_err());
    }

    #[cfg(feature = "decode")]
    #[test]
    fn embedded_gif_uses_the_logical_canvas_and_rejects_animation() {
        let encode = |count| {
            let mut encoder = gif::Encoder::new(Vec::new(), 4, 1, &[0, 0, 0, 255, 0, 0]).unwrap();
            for _ in 0..count {
                encoder
                    .write_frame(&gif::Frame {
                        width: 1,
                        height: 1,
                        left: 2,
                        transparent: Some(0),
                        buffer: std::borrow::Cow::Borrowed(&[1]),
                        ..Default::default()
                    })
                    .unwrap();
            }
            let url = STANDARD.encode(encoder.into_inner().unwrap());
            format!(
                r#"<svg width="4" height="1"><image href="data:image/gif;base64,{url}"/></svg>"#
            )
        };
        let svg = parse(encode(1).as_bytes()).unwrap();
        assert!(
            std::str::from_utf8(svg.source())
                .unwrap()
                .contains("data:image/png;base64,")
        );
        let raster = svg.rasterize([4, 1]).unwrap();
        assert_eq!(pixel(&raster, 0, 0), [0; 4]);
        assert_eq!(pixel(&raster, 2, 0), [255, 0, 0, 255]);
        assert!(parse(encode(2).as_bytes()).is_err());
    }

    #[test]
    fn no_live_content_external_resources_or_malformed_sizes() {
        assert!(
            parse(b"invalid SVG")
                .unwrap_err()
                .to_string()
                .contains("parse SVG XML")
        );
        for xml in [
            "<html/>",
            "<svg xmlns='urn:other'/>",
            "<svg><foo:rect xmlns:foo='urn:other'/></svg>",
            "<svg><foreignObject/></svg>",
            "<svg><iframe src='local.html'/></svg>",
            "<svg><html:script xmlns:html='http://www.w3.org/1999/xhtml'/></svg>",
            "<svg xml:base='file:///tmp/picture.svg'/>",
            "<?xml-stylesheet href='style.css'?><svg/>",
            "<!DOCTYPE svg><svg/>",
            "<svg width='0' height='2'/>",
            "<svg viewBox='0 0 8 -1'/>",
            "<svg viewBox='0 0 8 4 1'/>",
            "<svg><script/></svg>",
            "<svg onload='foo()'/>",
            "<svg><rect ONCLICK='foo()'/></svg>",
            "<svg><animateTransform/></svg>",
            "<svg><rect style='animation:move 1s'/></svg>",
            "<svg><style>@keyframes move {}</style></svg>",
            "<svg><image href='file.png'/></svg>",
            "<svg><rect fill='url(paint.svg#x)'/></svg>",
            "<svg><style>@import 'style.css'</style></svg>",
            "<svg><image href='data:image/png;base64,AA=='/></svg>",
            "<svg><text>asset</text></svg>",
        ] {
            assert!(parse(xml.as_bytes()).is_err(), "{xml}");
        }
    }
}
