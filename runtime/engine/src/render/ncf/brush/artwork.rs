//! What a brush is made of: ink from an SVG file, or tone from a PNG image.
use super::{
    ink::{joined, resolve, written},
    polygons::{area, contains, polygons},
    progressive,
};
use anyhow::{Context, Result, bail, ensure};
use nothing_format::ncf::UnqualifiedAttributes;
use nothing_picture::{Format, Pixels};
use skia_safe::{Path, PathFillType, Point};
use std::{
    fs,
    hash::{Hash, Hasher},
    path::Path as FilePath,
    sync::Arc,
};

/// How finely the artwork is read: the longer side of its box over this is
/// the longest edge a flattened curve keeps.
const READ: f32 = 1024.;
const SVG: &str = "http://www.w3.org/2000/svg";
/// The PNG signature. Artwork that begins with it is read as tone.
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

/// Brush artwork: opaque ink from an SVG file, or tone from a PNG image.
#[derive(PartialEq, Eq, Hash)]
pub(in crate::render::ncf) enum Artwork {
    Ink(Art),
    Tone(Tone),
}

impl Artwork {
    /// The artwork box, its length and its height.
    pub(super) fn size(&self) -> [f32; 2] {
        match self {
            Artwork::Ink(art) => art.size,
            Artwork::Tone(tone) => tone.size(),
        }
    }

    /// Read the artwork a brush names. A PNG signature selects tone, and
    /// anything else is read as an SVG document.
    pub(in crate::render::ncf) fn open(path: &FilePath) -> Result<Self> {
        crate::media::probe::check_regular_file(path)?;
        let bytes =
            fs::read(path).with_context(|| format!("read brush artwork {}", path.display()))?;
        if bytes.starts_with(PNG) {
            return Tone::decode(path).map(Self::Tone);
        }
        let source =
            String::from_utf8(bytes).context("brush artwork is an SVG document or a PNG image")?;
        Art::parse(&source).map(Self::Ink)
    }
}

/// Brush artwork read as tone. The alpha of each pixel is how much of the
/// stroke's paint it lays, and its color is not read. The image's pixel
/// grid is the artwork box, one unit to a pixel.
#[derive(PartialEq, Eq)]
pub(in crate::render::ncf) struct Tone {
    pub(super) artwork: Pixels,
}

impl Tone {
    fn decode(path: &FilePath) -> Result<Self> {
        let raster = crate::render::image::paint_image(path)
            .with_context(|| format!("decode brush artwork {}", path.display()))?;
        // Premultiplying leaves alpha as the file states it.
        let alpha = raster.rgba.chunks_exact(4).map(|pixel| pixel[3]).collect();
        Self::new(alpha, raster.size)
    }

    pub(super) fn new(alpha: Vec<u8>, size: [u32; 2]) -> Result<Self> {
        let artwork = Pixels::new(size, Format::Coverage, Arc::new(alpha))
            .context("brush tone needs a byte for each pixel")?;
        Ok(Self { artwork })
    }

    pub(super) fn size(&self) -> [f32; 2] {
        self.artwork.size().map(|side| side as f32)
    }

    /// The artwork as far as a reveal has uncovered it.
    pub(super) fn limited(&self, reveal: progressive::Window) -> Pixels {
        let size = self.artwork.size();
        let alpha = reveal.limit_alpha(self.artwork.bytes(), size.map(|side| side as usize));
        Pixels::new(size, Format::Coverage, Arc::new(alpha)).expect("a reveal keeps the size")
    }

    /// The whole box as ink. Its fitted image is where the tone may lay
    /// paint, and its anti-aliased edge is the edge of the mark.
    pub(super) fn footprint(&self) -> Art {
        let [width, height] = self.size();
        Art {
            size: self.size(),
            data: format!("M0 0H{width}V{height}H0Z"),
            reversed: vec![false],
        }
    }
}

impl Hash for Tone {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.artwork.size().hash(state);
        self.artwork.bytes().hash(state);
    }
}

/// Brush artwork read as geometry. Its length runs along +x from zero and
/// its height is centered on `size[1] / 2`. The stroke's paint stack
/// supplies color.
///
/// Scene files cross threads, so the artwork keeps resolved path data and
/// builds its outline when a frame needs it.
#[derive(Clone)]
pub(in crate::render::ncf) struct Art {
    pub(super) size: [f32; 2],
    /// Contours of the ink that do not cross, clipped to the artwork box.
    data: String,
    /// Contours to traverse backwards, so that every inked region winds the
    /// same way and overlapping copies add up.
    reversed: Vec<bool>,
}

/// SVG presentation that a path takes from itself or its groups.
#[derive(Clone, Copy)]
struct Presentation {
    filled: bool,
    stroked: bool,
    rule: PathFillType,
}

impl Art {
    pub(super) fn parse(source: &str) -> Result<Self> {
        let doc = roxmltree::Document::parse(source)
            .context("brush artwork must be well-formed XML without a document type")?;
        ensure!(
            !doc.descendants().any(|node| node.is_pi()),
            "brush artwork cannot carry a processing instruction"
        );
        let root = doc.root_element();
        ensure!(
            root.has_tag_name((SVG, "svg")),
            "brush artwork is an SVG document"
        );
        let dimension = |key| -> Result<f32> {
            root.unqualified_attribute(key)
                .with_context(|| format!("brush artwork needs an explicit {key}"))?
                .trim()
                .parse()
                .ok()
                .filter(|value: &f32| value.is_finite() && *value > 0.)
                .with_context(|| format!("brush artwork {key} must be a positive number"))
        };
        let size = [dimension("width")?, dimension("height")?];
        if let Some(view) = root.unqualified_attribute("viewBox") {
            let numbers = view
                .split(|c: char| c == ',' || c.is_ascii_whitespace())
                .filter(|part| !part.is_empty())
                .map(str::parse::<f32>)
                .collect::<Result<Vec<_>, _>>()
                .context("invalid brush artwork viewBox")?;
            ensure!(
                numbers == [0., 0., size[0], size[1]],
                "brush artwork viewBox must be 0 0 width height"
            );
        }
        let mut fills = Vec::new();
        let presentation = Presentation {
            filled: true,
            stroked: false,
            rule: PathFillType::Winding,
        };
        read_ink(root, presentation, &mut fills)?;
        let Some(ink) = joined(&fills, size) else {
            // Skia gave up. The reader resolves the same ink as polygons,
            // which already wind the way the fit needs.
            let rings = resolve(&fills, size);
            return Ok(Self {
                size,
                data: written(&rings),
                reversed: vec![false; rings.len()],
            });
        };
        // The resolved contours do not cross. One that lies inside an odd
        // number of the others bounds a hole.
        let contours = polygons(&ink, size[0].max(size[1]) / READ, true);
        let reversed = contours
            .iter()
            .enumerate()
            .map(|(index, contour)| {
                if contour.len() < 3 {
                    return false;
                }
                let probe = Point::new(
                    (contour[0].x + contour[1].x) / 2.,
                    (contour[0].y + contour[1].y) / 2.,
                );
                let depth = contours
                    .iter()
                    .enumerate()
                    .filter(|(other, polygon)| *other != index && contains(polygon, probe))
                    .count();
                (area(contour) > 0.) != (depth % 2 == 0)
            })
            .collect();
        Ok(Self {
            size,
            data: if ink.is_empty() {
                String::new()
            } else {
                ink.to_svg()
            },
            reversed,
        })
    }

    pub(super) fn outline(&self) -> Result<Path> {
        if self.data.is_empty() {
            return Ok(Path::new());
        }
        crate::render::path::parse_geometry(&self.data)
    }

    /// Closed polygons of the ink. Inked regions run clockwise on a y-down
    /// canvas and holes run the other way.
    pub(super) fn polygons(
        &self,
        outline: &Path,
        stride: f32,
        split_lines: bool,
    ) -> Vec<Vec<Point>> {
        let mut polygons = polygons(outline, stride, split_lines);
        for (polygon, reversed) in polygons.iter_mut().zip(&self.reversed) {
            if *reversed {
                polygon.reverse();
            }
        }
        polygons.retain(|polygon| polygon.len() >= 3);
        polygons
    }
}

/// Collect the filled paths under an artwork element, each with its fill
/// rule.
///
/// A brush reads where the artwork is filled. Anything that would move,
/// hide or shade that ink is reported.
fn read_ink(
    root: roxmltree::Node<'_, '_>,
    defaults: Presentation,
    fills: &mut Vec<Path>,
) -> Result<()> {
    // Keep one child iterator and inherited style per open element. SVG
    // groups may nest to any depth, independent of the thread's stack.
    let mut stack = vec![(root, root.children(), read_presentation(root, defaults)?)];
    while let Some((node, children, style)) = stack.last_mut() {
        let Some(child) = children.find(roxmltree::Node::is_element) else {
            if node.has_tag_name("path") {
                read_path(*node, *style, fills)?;
            }
            stack.pop();
            continue;
        };
        let name = child.tag_name().name();
        let known = child.tag_name().namespace() == Some(SVG);
        match name {
            "title" | "desc" | "metadata" if known => (),
            "g" | "path" if known && !node.has_tag_name("path") => {
                let inherited = read_presentation(child, *style)?;
                stack.push((child, child.children(), inherited));
            }
            _ => bail!("unsupported brush artwork element <{name}>"),
        }
    }
    Ok(())
}

fn read_presentation(
    node: roxmltree::Node<'_, '_>,
    mut presentation: Presentation,
) -> Result<Presentation> {
    let tag = node.tag_name().name();
    for name in [
        "transform",
        "style",
        "clip-path",
        "mask",
        "filter",
        "display",
        "visibility",
    ] {
        ensure!(
            !node.has_unqualified_attribute(name),
            "brush artwork cannot use {name} on <{tag}>"
        );
    }
    for name in ["opacity", "fill-opacity"] {
        ensure!(
            node.unqualified_attribute(name)
                .is_none_or(|value| value.trim().parse::<f32>().is_ok_and(|value| value >= 1.)),
            "brush artwork needs opaque ink, found {name} on <{tag}>"
        );
    }
    if let Some(fill) = node.unqualified_attribute("fill").map(str::trim) {
        ensure!(
            !fill.starts_with("url("),
            "brush artwork cannot fill with a paint server"
        );
        presentation.filled = fill != "none";
    }
    if let Some(stroke) = node.unqualified_attribute("stroke").map(str::trim) {
        presentation.stroked = stroke != "none";
    }
    match node.unqualified_attribute("fill-rule").map(str::trim) {
        None => (),
        Some("nonzero") => presentation.rule = PathFillType::Winding,
        Some("evenodd") => presentation.rule = PathFillType::EvenOdd,
        Some(other) => bail!("unknown brush artwork fill-rule {other}"),
    }
    Ok(presentation)
}

fn read_path(
    node: roxmltree::Node<'_, '_>,
    presentation: Presentation,
    fills: &mut Vec<Path>,
) -> Result<()> {
    ensure!(
        !presentation.stroked,
        "brush artwork is read from fills, found a stroked path"
    );
    if !presentation.filled {
        return Ok(());
    }
    let outline = crate::render::path::parse_geometry(
        node.unqualified_attribute("d")
            .context("brush artwork path needs d")?,
    )
    .context("brush artwork path")?
    .with_fill_type(presentation.rule);
    fills.push(outline);
    Ok(())
}

impl PartialEq for Art {
    fn eq(&self, other: &Self) -> bool {
        self.size == other.size && self.data == other.data && self.reversed == other.reversed
    }
}

impl Eq for Art {}

impl Hash for Art {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.size.map(f32::to_bits).hash(state);
        self.data.hash(state);
    }
}

#[cfg(test)]
mod tests {
    use super::super::{
        Kind,
        tests::{artwork, covers, fitted},
    };
    use super::*;

    #[test]
    fn artwork_outside_the_profile_is_reported() {
        let svg = |body: &str| {
            Art::parse(&format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10">{body}</svg>"#
            ))
        };
        for body in [
            r#"<path transform="scale(2)" d="M0 0H5V5H0Z"/>"#,
            r#"<g opacity="0.5"><path d="M0 0H5V5H0Z"/></g>"#,
            r##"<path stroke="#000000" d="M0 0H5V5H0Z"/>"##,
            r##"<g stroke="#000000"><path d="M0 0H5V5H0Z"/></g>"##,
            r#"<path fill="url(#ramp)" d="M0 0H5V5H0Z"/>"#,
            r#"<path style="fill:#000" d="M0 0H5V5H0Z"/>"#,
            r#"<path display="none" d="M0 0H5V5H0Z"/>"#,
            r#"<g visibility="hidden"><path d="M0 0H5V5H0Z"/></g>"#,
            r#"<path fill-rule="winding" d="M0 0H5V5H0Z"/>"#,
            r#"<path/>"#,
            r#"<path d="M0 0H5V5H"/>"#,
            r#"<rect width="5" height="5"/>"#,
            r#"<svg width="5" height="5"><path d="M0 0H5V5H0Z"/></svg>"#,
            r#"<path d="M0 0H5V5H0Z"><animate attributeName="d" to="M0 0"/></path>"#,
            r#"<path xmlns="urn:example" d="M0 0H5V5H0Z"/>"#,
            r#"<?page break?><path d="M0 0H5V5H0Z"/>"#,
        ] {
            assert!(svg(body).is_err(), "{body}");
        }
        for document in [
            // A view box that scales the artwork.
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10" viewBox="0 0 20 20"/>"#,
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"/>"#,
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="10px" height="10"/>"#,
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="0" height="10"/>"#,
            r#"<svg width="10" height="10"/>"#,
            r#"<!DOCTYPE svg><svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"/>"#,
        ] {
            assert!(Art::parse(document).is_err(), "{document}");
        }

        // A group passes its fill to its paths, and unfilled paths ink nothing.
        let unfilled = svg(r#"<title>Tip</title><g fill="none"><path d="M0 0H5V5H0Z"/></g>"#);
        assert!(unfilled.unwrap().outline().unwrap().is_empty());
        let filled = svg(r##"<g fill="none"><path fill="#102030" d="M0 0H5V5H0Z"/></g>"##);
        assert!(!filled.unwrap().outline().unwrap().is_empty());
        // A path may describe itself, and empty path data inks nothing.
        let described = svg(r#"<path d="M0 0H5V5H0Z"><title>Tip</title></path>"#);
        assert!(!described.unwrap().outline().unwrap().is_empty());
        assert!(
            svg(r#"<path d=""/>"#)
                .unwrap()
                .outline()
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn deeply_nested_groups_inherit_fill_and_restore_it_for_siblings() {
        let body = format!(
            r#"<g xmlns:h="urn:host" h:fill="black" fill="none">{}<path d="M0 0H100V20H0Z"/>
               <path fill="black" d="M0 0H25V20H0Z"/>{}</g>
               <path d="M75 0H100V20H75Z"/>"#,
            "<g>".repeat(8192),
            "</g>".repeat(8192),
        );
        let art = artwork(100., 20., &body);
        let mark = fitted(&art, Kind::Stretch, "M0 0H100", 20.);
        assert!(covers(&mark, 10., 0.));
        assert!(!covers(&mark, 50., 0.));
        assert!(covers(&mark, 90., 0.));
    }

    #[test]
    fn ink_outside_the_box_is_not_used() {
        let art = artwork(100., 20., r#"<path d="M-50 -30H150V50H-50Z"/>"#);
        let mark = fitted(&art, Kind::Stretch, "M0 0H100", 20.);
        assert!(covers(&mark, 50., 9.5) && !covers(&mark, 50., 10.5));
        assert!(!covers(&mark, -1., 0.) && !covers(&mark, 101., 0.));
    }
}
