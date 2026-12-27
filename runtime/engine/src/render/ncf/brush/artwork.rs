//! What a brush is made of: ink from an SVG file, or tone from a PNG image.
use super::{super::path_data, progressive};
use crate::MAX_SURFACE_DIMENSION;
use anyhow::{Context, Result, bail, ensure};
use ncf_image::png::Alpha;
use nothing_format::ncf::UnqualifiedAttributes;
use nothing_picture::{Bounds, Curve, Format, Merge, Outline, Pixels, Route, Rule};
use std::{
    borrow::Cow,
    fs,
    hash::{Hash, Hasher},
    path::Path,
    sync::Arc,
};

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

    /// Its ink as geometry. For a tone that is the whole box, the region where it
    /// may lay paint.
    pub(super) fn art(&self) -> Cow<'_, Art> {
        match self {
            Artwork::Ink(art) => Cow::Borrowed(art),
            Artwork::Tone(tone) => Cow::Owned(tone.footprint()),
        }
    }

    pub(super) fn is_tone(&self) -> bool {
        matches!(self, Artwork::Tone(_))
    }

    /// Read the artwork a brush names. A PNG signature selects tone, and
    /// anything else is read as an SVG document.
    pub(in crate::render::ncf) fn open(path: &Path) -> Result<Self> {
        crate::media::probe::check_regular_file(path)?;
        let bytes =
            fs::read(path).with_context(|| format!("read brush artwork {}", path.display()))?;
        if bytes.starts_with(PNG) {
            return Tone::decode(&bytes)
                .map(Self::Tone)
                .with_context(|| format!("decode brush artwork {}", path.display()));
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
    fn decode(bytes: &[u8]) -> Result<Self> {
        let image = Alpha::open(bytes)?;
        let size = image.size();
        ensure!(
            size.iter().all(|&side| side <= MAX_SURFACE_DIMENSION),
            "invalid image dimensions"
        );
        Self::new(image.read()?, size)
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
        Art::new(self.size(), &whole(self.size()))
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
#[derive(Clone, PartialEq)]
pub(in crate::render::ncf) struct Art {
    pub(super) size: [f32; 2],
    /// The edge of the ink, as far as the artwork box shows it. Each contour
    /// has the ink to its right, so overlapping copies add up.
    pub(super) edges: Vec<Route>,
}

/// The whole artwork box.
fn whole(size: [f32; 2]) -> Outline {
    Outline::from(Bounds {
        min: [0.; 2],
        max: size.map(f64::from),
    })
}

/// SVG presentation that a path takes from itself or its groups.
#[derive(Clone, Copy)]
struct Presentation {
    filled: bool,
    stroked: bool,
    rule: Rule,
}

impl Art {
    fn new(size: [f32; 2], ink: &Outline) -> Self {
        let edges = ink.rings().iter().filter_map(Route::along).collect();
        Self { size, edges }
    }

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
            rule: Rule::NonZero,
        };
        read_ink(root, presentation, &mut fills)?;
        let ink = Outline::merged(&fills.iter().collect::<Vec<_>>(), Merge::Union);
        let shown = Outline::merged(&[&ink, &whole(size)], Merge::Intersection);
        Ok(Self::new(size, &shown))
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
    fills: &mut Vec<Outline>,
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
        Some("nonzero") => presentation.rule = Rule::NonZero,
        Some("evenodd") => presentation.rule = Rule::EvenOdd,
        Some(other) => bail!("unknown brush artwork fill-rule {other}"),
    }
    Ok(presentation)
}

fn read_path(
    node: roxmltree::Node<'_, '_>,
    presentation: Presentation,
    fills: &mut Vec<Outline>,
) -> Result<()> {
    ensure!(
        !presentation.stroked,
        "brush artwork is read from fills, found a stroked path"
    );
    if !presentation.filled {
        return Ok(());
    }
    let data = node
        .unqualified_attribute("d")
        .context("brush artwork path needs d")?;
    let drawn = path_data::draw(data, presentation.rule).context("brush artwork path")?;
    fills.push(drawn.outline);
    Ok(())
}

impl Eq for Art {}

impl Hash for Art {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.size.map(f32::to_bits).hash(state);
        let curves = self.edges.iter().flat_map(Route::curves);
        for number in curves.flat_map(|(curve, _)| Curve::frame(curve)).flatten() {
            // Zero is zero, whichever sign it has.
            (number + 0.).to_bits().hash(state);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{
        Kind,
        polygons::polygons,
        tests::{artwork, covers, fitted},
    };
    use super::*;
    use nothing_picture::Point;
    use std::fmt::Write as _;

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
        assert!(unfilled.unwrap().edges.is_empty());
        let filled = svg(r##"<g fill="none"><path fill="#102030" d="M0 0H5V5H0Z"/></g>"##);
        assert!(!filled.unwrap().edges.is_empty());
        // A path may describe itself, and empty path data inks nothing.
        let described = svg(r#"<path d="M0 0H5V5H0Z"><title>Tip</title></path>"#);
        assert!(!described.unwrap().edges.is_empty());
        assert!(svg(r#"<path d=""/>"#).unwrap().edges.is_empty());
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

    /// How often the edge of the ink runs around a point.
    fn winding(polygons: &[Vec<Point>], [x, y]: Point) -> i32 {
        let mut winding = 0;
        for polygon in polygons {
            for (index, a) in polygon.iter().enumerate() {
                let b = polygon[(index + 1) % polygon.len()];
                if (a[1] > y) != (b[1] > y) && x < a[0] + (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1])
                {
                    winding += if b[1] > a[1] { 1 } else { -1 };
                }
            }
        }
        winding
    }

    /// Check that the edge of what some fills draw runs once around each point
    /// that one of them holds inside the box, and not at all around others.
    fn reads(fills: &[(&str, Rule)], size: [f32; 2]) {
        let paths = fills.iter().map(|(data, rule)| {
            let rule = [("nonzero", Rule::NonZero), ("evenodd", Rule::EvenOdd)]
                .into_iter()
                .find_map(|(name, named)| (named == *rule).then_some(name));
            format!(r#"<path fill-rule="{}" d="{data}"/>"#, rule.unwrap())
        });
        let art = artwork(size[0], size[1], &paths.collect::<String>());
        let edges = polygons(&art.edges, 0.05);
        let written: Vec<Outline> = (fills.iter())
            .map(|(data, rule)| path_data::draw(data, *rule).unwrap().outline)
            .collect();
        let is_inked =
            |at: Point| whole(size).holds(at) && written.iter().any(|fill| fill.holds(at));
        let mut compared = 0;
        for row in 0..90 {
            for column in 0..90 {
                let at = [
                    -3.3712 + f64::from(column) * f64::from(size[0] + 7.) / 90.,
                    -3.6159 + f64::from(row) * f64::from(size[1] + 7.) / 90.,
                ];
                let inked = is_inked(at);
                if winding(&edges, at) == i32::from(inked) {
                    compared += 1;
                    continue;
                }
                // Only a point too near an edge to call may differ.
                let settled = [[2e-3, 0.], [-2e-3, 0.], [0., 2e-3], [0., -2e-3]]
                    .iter()
                    .all(|off| is_inked([at[0] + off[0], at[1] + off[1]]) == inked);
                assert!(!settled, "{fills:?} at {at:?}");
            }
        }
        assert!(compared > 8000, "{fills:?}: {compared}");
    }

    #[test]
    fn fills_that_cross_and_overlap_are_one_ink() {
        let (nonzero, even_odd) = (Rule::NonZero, Rule::EvenOdd);
        let size = [20., 20.];
        for rule in [nonzero, even_odd] {
            for data in [
                // A bow tie and a five-pointed star.
                "M2 2L18 18L18 2L2 18Z",
                "M10 1L15.3 17.3L1.4 7.2L18.6 7.2L4.7 17.3Z",
                // One ring inside another, the same way round and the other.
                "M2 2H18V18H2ZM6 6H14V14H6Z",
                "M2 2H18V18H2ZM6 6V14H14V6Z",
                // The same ring twice.
                "M2 2H18V18H2ZM2 2H18V18H2Z",
                // Rings that share a corner, and rings that share a side.
                "M2 2H10V10H2ZM10 10H18V18H10Z",
                "M2 2H10V10H2ZM10 2H18V10H10Z",
                "M2 2H18V10H2ZM2 10H18V18H2Z",
                "M2 2H18V10H2ZM18 10H2V18H18Z",
                // Ink that leaves the artwork box, and a ring left open.
                "M-5 5H25V15H-5ZM5 -5L25 10L5 25Z",
                "M3 3L17 4L16 17L4 16",
                // A line that doubles back on itself.
                "M2 10H18H6V16H2Z",
            ] {
                reads(&[(data, rule)], size);
            }
        }
        // Each fill keeps its own rule.
        reads(
            &[
                ("M2 2H14V14H2ZM5 5H11V11H5Z", even_odd),
                ("M8 8H18V18H8Z", nonzero),
                ("M1 12L19 13L1 14L19 15Z", nonzero),
            ],
            size,
        );
        // Curves, a hole and ink past the box.
        reads(
            &[
                (
                    "M10 2C16 2 18 6 18 10S14 18 10 18S2 14 2 10S4 2 10 2Z",
                    nonzero,
                ),
                ("M-4 8H24V12H-4ZM6 9V11H14V9Z", nonzero),
                ("M4 4H9V9H4ZM5 5H8V8H5Z", even_odd),
            ],
            size,
        );
    }

    #[test]
    fn fills_drawn_at_random_are_one_ink() {
        // Corners on whole numbers make lines share ends, lie on one another
        // and run along the box far more often than chance would.
        let mut state = 0x2545_f491_4f6c_dd1d_u64;
        let mut draw = |limit: u64| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (state >> 33) % limit
        };
        for _ in 0..80 {
            let fills: Vec<(String, Rule)> = (0..=draw(3))
                .map(|_| {
                    let mut data = String::new();
                    for corner in 0..5 + draw(12) {
                        let verb = if corner == 0 { 'M' } else { 'L' };
                        let (x, y) = (draw(25) as i64 - 2, draw(25) as i64 - 2);
                        let _ = write!(data, "{verb}{x} {y}");
                    }
                    data.push('Z');
                    let rule = [Rule::NonZero, Rule::EvenOdd][draw(2) as usize];
                    (data, rule)
                })
                .collect();
            let fills: Vec<(&str, Rule)> = fills
                .iter()
                .map(|(data, rule)| (data.as_str(), *rule))
                .collect();
            reads(&fills, [20., 20.]);
        }
    }

    #[test]
    fn a_long_outline_that_meets_the_box_is_read() {
        // A band from one end of the artwork box to the other whose edges
        // each run for more than a thousand lines.
        let count = 1200;
        let mut data = String::new();
        let mut corner = |index: usize, level: f32, swing: f32, rate: f32| {
            let verb = if data.is_empty() { 'M' } else { 'L' };
            let x = 1000. * index as f32 / (count - 1) as f32;
            let y = level + swing * (index as f32 * rate).sin();
            let _ = write!(data, "{verb}{x} {y}");
        };
        (0..count).for_each(|index| corner(index, 20., 2., 0.37));
        (0..count)
            .rev()
            .for_each(|index| corner(index, 80., 3., 1.3));
        let art = artwork(1000., 100., &format!(r#"<path d="{data}Z"/>"#));
        let mark = fitted(&art, Kind::Stretch, "M0 0H1000", 100.);
        for (x, y) in [(500., 0.), (3., 0.), (997., 0.), (500., -25.), (500., 25.)] {
            assert!(covers(&mark, x, y), "({x}, {y})");
        }
        assert!(!covers(&mark, 500., -35.) && !covers(&mark, 500., 35.));

        // The same band inside another one.
        let inner = data.replace('M', "M0 0H1000V100H0ZM");
        let art = artwork(1000., 100., &format!(r#"<path d="{inner}Z"/>"#));
        let mark = fitted(&art, Kind::Stretch, "M0 0H1000", 100.);
        assert!(covers(&mark, 500., -45.) && covers(&mark, 500., 0.) && covers(&mark, 500., 45.));
        assert!(!covers(&mark, 500., -51.) && !covers(&mark, 500., 51.));
    }
}
