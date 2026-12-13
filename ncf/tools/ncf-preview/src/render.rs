use crate::{
    fonts::Fonts,
    graphics,
    graphics::attachment::Host,
    is_scene_path, positive,
    sample::{self, Sample, Time},
    schema,
    xml::UnqualifiedAttributes,
};
use kurbo::Affine;
use num_traits::Zero;
use resvg::usvg;
use roxmltree::{Document, Node};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

pub(crate) mod attachments;
mod backdrop;
pub(crate) mod filters;
mod spatial;

// usvg limits SVG nesting. For rasterization only, omit identity wrappers
// around a single already-isolated group. Its isolation still protects the
// same children from the backdrop. Keep the original SVG for inspection.
fn raster_tree(svg: &str) -> Result<usvg::Tree, usvg::Error> {
    let doc = Document::parse(svg).map_err(usvg::Error::ParsingFailed)?;
    let mut omit = Vec::new();
    for group in doc.descendants().filter(|n| n.has_tag_name("g")) {
        let Some(child) = group.first_element_child() else {
            continue;
        };
        if child.next_sibling_element().is_some()
            || !child.has_tag_name("g")
            || child.unqualified_attribute("style") != Some("isolation:isolate")
            || !group.attributes().all(|attr| {
                attr.namespace().is_none()
                    && match attr.name() {
                        "transform" => backdrop::affine(attr.value()) == Ok(Affine::IDENTITY),
                        "opacity" => attr.value() == "1",
                        "style" => attr.value() == "isolation:isolate",
                        name => name.starts_with("data-ncf-"),
                    }
            })
        {
            continue;
        }
        omit.push((group.range().start, child.range().start));
        omit.push((child.range().end, group.range().end));
    }
    let options = usvg::Options::default();
    if omit.is_empty() {
        return usvg::Tree::from_xmltree(&doc, &options);
    }
    omit.sort_unstable();
    let mut flat = String::with_capacity(svg.len());
    let mut cursor = 0;
    for (start, end) in omit {
        flat.push_str(&svg[cursor..start]);
        cursor = end;
    }
    flat.push_str(&svg[cursor..]);
    usvg::Tree::from_str(&flat, &options)
}

#[derive(Default)]
pub(crate) struct Options {
    pub best_effort: bool,
    pub inspect_attachments: bool,
}

pub(crate) fn tag<'input>(node: Node<'_, 'input>) -> &'input str {
    node.tag_name().name()
}

pub(crate) fn location(path: &Path, node: Node) -> String {
    let p = node.document().text_pos_at(node.range().start);
    format!(
        "{}:{}:{}: <{}>",
        path.display(),
        p.row,
        p.col,
        node.tag_name().name()
    )
}

#[derive(Default)]
struct Output {
    // Nested source documents share SVG identifiers and one reference stack.
    next_id: usize,
    sources: Vec<PathBuf>,
    // A referenced scene starts its own addresses. Prefix them by the placement
    // so two instances in one inspected SVG can be distinguished.
    inspection_prefix: String,
    destination: Option<PathBuf>,
    options: Options,
    reported: HashSet<String>,
}

// One entry per active drawable. Ordinary SVG groups stream straight into
// the output. Effects that need a complete subtree save the parent picture.
struct Layer<'a, 'i> {
    node: Node<'a, 'i>,
    children: roxmltree::Children<'a, 'i>,
    geometry: Option<Node<'a, 'i>>,
    parent_scope: Option<Affine>,
    phase: Phase,
    sequence_time: Option<Time>,
    composite: Option<Box<Composite<'a, 'i>>>,
}

// A mask may suspend the owner at three points. Its source uses the
// owner's clock even when the content is a time-shifted inline sequence.
enum Phase {
    Coverage,
    Content,
    Children,
    Measurement,
    Finish,
}

enum MaskTarget {
    Coverage(String),
    Content,
    Measurement,
}

struct PendingMask<'a, 'i> {
    target: MaskTarget,
    source: Node<'a, 'i>,
    kind: String,
    body: String,
}

struct Composite<'a, 'i> {
    pending: Option<PendingMask<'a, 'i>>,
    ordinary: Option<String>,
    picture: String,
    opening: String,
    mask: Option<Node<'a, 'i>>,
    filter: Option<Node<'a, 'i>>,
    destination: Option<Destination>,
    measure: bool,
}

struct Destination {
    frame: backdrop::Frame,
    geometry: Option<String>,
    coverage: Option<String>,
}

impl MaskTarget {
    fn content<'a>(&'a self, body: &'a str) -> Option<&'a str> {
        match self {
            Self::Coverage(white) => Some(white),
            Self::Content => Some(body),
            Self::Measurement => None,
        }
    }
}

impl<'a, 'i> Composite<'a, 'i> {
    fn prepare_backdrop(
        &mut self,
        ctx: &mut Context,
        node: Node,
        picture: &mut String,
    ) -> Result<(), String> {
        let Some(dest) = &mut self.destination else {
            return Ok(());
        };
        if !dest.frame.pass_through {
            return Ok(());
        }
        // Opaque pass-through replaces the parent, so it can take its picture.
        let frame = &mut dest.frame;
        let mut initial = if self.mask.is_none() && frame.opacity == 1.0 {
            std::mem::take(&mut self.picture)
        } else {
            self.picture.clone()
        };
        if frame.sigma > 0.0 {
            let opacity = frame.opacity;
            frame.opacity = 1.0;
            frame.pass_through = false;
            frame
                .replace(
                    &mut initial,
                    "",
                    dest.geometry.as_deref(),
                    None,
                    "",
                    &ctx.id(),
                )
                .map_err(|message| ctx.error(node, &message))?;
            frame.pass_through = true;
            frame.opacity = opacity;
            frame.sigma = 0.0;
        }
        *picture = backdrop::transformed(frame.local.inverse(), &initial);
        Ok(())
    }

    fn apply_mask(&mut self, target: MaskTarget, result: String, picture: &mut String) {
        match target {
            MaskTarget::Coverage(_) => self.destination.as_mut().unwrap().coverage = Some(result),
            MaskTarget::Content if self.destination.is_some() => self.ordinary = Some(result),
            MaskTarget::Content => *picture = result,
            MaskTarget::Measurement => picture.push_str(&result),
        }
    }

    fn start_mask(
        &mut self,
        ctx: &mut Context,
        target: MaskTarget,
        host: &Host,
        picture: &mut String,
    ) -> Result<Option<Node<'a, 'i>>, String> {
        let content = target.content(picture);
        match graphics::mask(ctx, self.mask.unwrap(), content, host)? {
            graphics::Mask::Ready(result) => {
                self.apply_mask(target, result, picture);
                Ok(None)
            }
            graphics::Mask::Paint { source, kind } => {
                self.pending = Some(PendingMask {
                    target,
                    source,
                    kind,
                    body: std::mem::take(picture),
                });
                Ok(Some(source))
            }
        }
    }

    fn finish_mask(&mut self, ctx: &mut Context, picture: &mut String) -> Result<(), String> {
        if let Some(PendingMask {
            target,
            source,
            kind,
            body,
        }) = self.pending.take()
        {
            let content = target.content(&body);
            let result = graphics::painted_mask(ctx, &kind, source, content, picture)?;
            *picture = body;
            self.apply_mask(target, result, picture);
        }
        Ok(())
    }
}

pub(crate) struct Context<'a> {
    path: &'a Path,
    pub(super) sample: Sample,
    viewport: (f64, f64),
    backdrop_viewport: (f64, f64),
    scope_to_viewport: Option<Affine>,
    measuring_plane: bool,
    destination_ancestors: HashSet<roxmltree::NodeId>,
    pub(crate) fonts: &'a Fonts,
    output: &'a mut Output,
}

impl Context<'_> {
    pub(crate) fn error(&self, node: Node, message: &str) -> String {
        format!("{}: {message}", location(self.path, node))
    }
    pub(crate) fn report(&mut self, node: Node, message: &str) -> Result<(), String> {
        let message = self.error(node, &format!("{}: {message}", attachments::address(node)));
        if !self.output.options.best_effort {
            return Err(message);
        }
        if self.output.reported.insert(message.clone()) {
            eprintln!("{message}");
        }
        Ok(())
    }

    pub(crate) fn warn(&mut self, node: Node, message: &str) {
        let message = self.error(node, message);
        if self.output.reported.insert(message.clone()) {
            eprintln!("{message}");
        }
    }

    pub(crate) fn report_invalid_geometry(
        &mut self,
        source: Node,
        error: String,
    ) -> Result<(), String> {
        let kind = tag(source);
        if !self.output.options.best_effort || !matches!(kind, "path" | "polygon" | "polyline") {
            return Err(error);
        }
        let message = match kind {
            "path" => "path data is malformed".to_owned(),
            _ if error.contains("finite") => {
                format!("{kind} points has a number that is not finite")
            }
            _ => format!("{kind} points is malformed"),
        };
        self.report(source, &format!("{message}; it draws nothing ({error})"))
    }

    fn inspection(&self, node: Node, point: kurbo::Point, active: bool) -> String {
        if !self.output.options.inspect_attachments {
            return String::new();
        }
        format!(
            r#" data-ncf-address="{}{}" data-ncf-point="{} {}" data-ncf-active="{active}""#,
            self.output.inspection_prefix,
            attachments::address(node),
            point.x,
            point.y,
        )
    }

    pub(crate) fn placed_transform(
        &mut self,
        node: Node,
        host: &Host,
    ) -> Result<(String, String), String> {
        let frame = self.locate(node, host)?;
        let transform = frame.apply(self.transform(node)?);
        Ok((transform, self.inspection(node, frame.point, true)))
    }
    pub(crate) fn read_image(&self, image: Node) -> Result<(&'static str, Vec<u8>), String> {
        let href = image.unqualified_attribute("href").unwrap(); // Required by the schema.
        let relative = Path::new(href);
        if relative.is_absolute() || href.contains(':') {
            return Err(self.error(
                image,
                "image paint preview requires a local relative reference",
            ));
        }
        let extension = relative
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or("");
        let (kind, media_type) = if extension.eq_ignore_ascii_case("png") {
            ("PNG", "image/png")
        } else if extension.eq_ignore_ascii_case("svg") {
            ("SVG", "image/svg+xml")
        } else {
            return Err(self.error(
                image,
                "image paint preview supports local .png and .svg files",
            ));
        };
        let path = self.path.parent().unwrap_or(Path::new(".")).join(relative);
        let io_error = |e| self.error(image, &format!("{kind} {href:?}: {e}"));
        let canonical = path.canonicalize().map_err(io_error)?;
        if self.output.destination.as_ref() == Some(&canonical) {
            return Err(self.error(image, &format!("output would overwrite {kind} {href:?}")));
        }
        if !canonical.is_file() {
            return Err(self.error(image, &format!("{kind} {href:?} must be a file")));
        }
        let bytes = fs::read(canonical).map_err(io_error)?;
        if media_type == "image/png" {
            let invalid = |e| self.error(image, &format!("invalid PNG {href:?}: {e}"));
            let mut decoder = png::Decoder::new(std::io::Cursor::new(&bytes));
            decoder.ignore_checksums(false);
            let mut reader = decoder.read_info().map_err(invalid)?;
            if reader.info().animation_control.is_some() {
                return Err(self.error(image, "image fill preview requires a still PNG"));
            }
            // A truncated IDAT stream can have a perfectly valid header. Verify the
            // pixels one scanline at a time before exporting the original PNG bytes.
            while reader.next_row().map_err(invalid)?.is_some() {}
            reader.finish().map_err(invalid)?;
        } else {
            let invalid = |e: &str| self.error(image, &format!("invalid SVG {href:?}: {e}"));
            let xml = std::str::from_utf8(&bytes).map_err(|e| invalid(&e.to_string()))?;
            let options = roxmltree::ParsingOptions {
                allow_dtd: true,
                ..Default::default()
            };
            let doc =
                Document::parse_with_options(xml, options).map_err(|e| invalid(&e.to_string()))?;
            if !doc
                .root_element()
                .has_tag_name(("http://www.w3.org/2000/svg", "svg"))
            {
                return Err(invalid("expected an SVG document element"));
            }
        }
        Ok((media_type, bytes))
    }
    /// The brush reads PNG by signature, regardless of the file extension.
    pub(crate) fn read_artwork(&self, brush: Node) -> Result<Vec<u8>, String> {
        let href = brush.unqualified_attribute("href").unwrap(); // Required by the schema.
        let relative = Path::new(href);
        if relative.is_absolute() || href.contains(':') {
            return Err(self.error(brush, "brush artwork requires a local relative reference"));
        }
        let path = self.path.parent().unwrap_or(Path::new(".")).join(relative);
        let io_error = |e| self.error(brush, &format!("brush artwork {href:?}: {e}"));
        let canonical = path.canonicalize().map_err(io_error)?;
        if self.output.destination.as_ref() == Some(&canonical) {
            return Err(self.error(
                brush,
                &format!("output would overwrite brush artwork {href:?}"),
            ));
        }
        if !canonical.is_file() {
            return Err(self.error(brush, &format!("brush artwork {href:?} must be a file")));
        }
        fs::read(canonical).map_err(io_error)
    }
    pub(crate) fn required(&self, node: Node, name: &str) -> Result<f64, String> {
        self.sample
            .scalar(node, name, None)
            .map_err(|e| self.error(node, &e))
    }
    pub(crate) fn trim_endpoint(
        &self,
        node: Node,
        name: &str,
        closed: bool,
    ) -> Result<f64, String> {
        self.sample
            .scalar_checked(node, name, None, |v| closed || (0.0..=1.0).contains(&v))
            .map_err(|e| self.error(node, &e))
    }
    pub(crate) fn scalar(&self, node: Node, name: &str, base: f64) -> Result<f64, String> {
        self.sample
            .scalar(node, name, Some(base))
            .map_err(|e| self.error(node, &e))
    }
    pub(crate) fn string(&self, node: Node, name: &str, base: &str) -> Result<String, String> {
        self.sample
            .string(node, name, base)
            .map_err(|e| self.error(node, &e))
    }
    pub(crate) fn color(&self, node: Node, name: &str) -> Result<[f64; 4], String> {
        self.sample
            .color(node, name)
            .map_err(|e| self.error(node, &e))
    }
    pub(crate) fn id(&mut self) -> String {
        self.output.next_id += 1;
        format!("n{}", self.output.next_id)
    }
    /// Use the longer transformed unit axis when sizing local raster masks.
    pub(crate) fn mask_scale(&self) -> f64 {
        let [a, b, c, d, _, _] = self
            .scope_to_viewport
            .unwrap_or(Affine::IDENTITY)
            .as_coeffs();
        a.hypot(b).max(c.hypot(d))
    }
    pub(crate) fn transform(&self, node: Node) -> Result<String, String> {
        let x = self.scalar(node, "translate-x", 0.)?;
        let y = self.scalar(node, "translate-y", 0.)?;
        let px = self.scalar(node, "pivot-x", 0.)?;
        let py = self.scalar(node, "pivot-y", 0.)?;
        let sx = self.scalar(node, "scale-x", 1.)?;
        let sy = self.scalar(node, "scale-y", 1.)?;
        let skew = self.scalar(node, "skew-x", 0.)?;
        let r = self.scalar(node, "rotate", 0.)?;
        Ok(format!(
            "translate({x} {y}) translate({px} {py}) rotate({r}) skewX({skew}) scale({sx} {sy}) translate({} {})",
            -px, -py
        ))
    }
    fn scene(&mut self, root: Node) -> Result<String, String> {
        let color = self.color(root, "background")?;
        let camera = self.active_camera(root)?;
        if let Some(spatial::Camera::Spatial(camera)) = camera {
            return self.spatial_scene(root, camera, color);
        }
        if let Some(plane) = root.children().find(|n| n.has_tag_name("plane")) {
            return Err(self.error(plane, "a plane requires a spatial camera"));
        }
        if root.has_unqualified_attribute("meters-per-unit") {
            return Err(self.error(root, "meters-per-unit requires a spatial scene"));
        }
        let mut picture = String::new();
        if color[3] > 0.0 {
            let (w, h) = self.viewport;
            picture = format!(
                r#"<rect width="{w}" height="{h}" fill="{}" fill-opacity="{}"/>"#,
                graphics::color_css(color),
                color[3]
            );
        }
        let host = Host::scene(self.viewport.0, self.viewport.1);
        if let Some(spatial::Camera::Planar(transform)) = camera {
            let mut contents = String::new();
            if self.scope_to_viewport.is_some() {
                let projection = backdrop::affine(&transform)?;
                self.scope_to_viewport = Some(projection);
                if self.destination_ancestors.contains(&root.id()) {
                    contents =
                        backdrop::transformed(projection.inverse(), &std::mem::take(&mut picture));
                }
            }
            self.paint_children(root, &host, &mut contents)?;
            picture.push_str(&format!(r#"<g transform="{transform}">{contents}</g>"#));
        } else {
            self.paint_children(root, &host, &mut picture)?;
        }
        Ok(picture)
    }

    fn active_camera<'a, 'i>(
        &self,
        root: Node<'a, 'i>,
    ) -> Result<Option<spatial::Camera<'a, 'i>>, String> {
        let (w, h) = self.viewport;
        let (mid_x, mid_y) = (w / 2., h / 2.);
        let mut cameras = HashMap::new();
        let mut spatial_scene = None;
        let source = Sample {
            time: None,
            rate: self.sample.rate.clone(),
        };
        for node in root.children().filter(|n| n.has_tag_name("camera")) {
            let id = node
                .unqualified_attribute("id")
                .expect("camera id was checked");
            if id.is_empty()
                || !id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
            {
                return Err(self.error(node, &format!("invalid camera id {id:?}")));
            }
            if cameras.contains_key(id) {
                return Err(self.error(node, &format!("duplicate camera id {id:?}")));
            }
            let projection = node.unqualified_attribute("projection").unwrap_or("2d");
            let spatial = projection != "2d";
            if spatial_scene.is_some_and(|previous| previous != spatial) {
                return Err(self.error(node, "a scene cannot mix 2d and spatial cameras"));
            }
            spatial_scene = Some(spatial);
            self.validate_camera_fields(node, projection)?;
            let camera = if spatial {
                self.spatial_camera(root, node, &source)?;
                spatial::Camera::Spatial(node)
            } else {
                let x = self.scalar(node, "center-x", mid_x)?;
                let y = self.scalar(node, "center-y", mid_y)?;
                let zoom = self
                    .sample
                    .scalar_checked(node, "zoom", Some(1.), |v| v > 0.)
                    .map_err(|e| self.error(node, &e))?;
                let roll = self.scalar(node, "roll", 0.)?;
                spatial::Camera::Planar(format!(
                    "translate({mid_x} {mid_y}) scale({zoom}) rotate({}) translate({} {})",
                    -roll, -x, -y
                ))
            };
            cameras.insert(id, camera);
        }
        let selector_is_keyed = root.children().any(|child| {
            child.has_tag_name("animate")
                && child.unqualified_attribute("attributeName") == Some("camera")
        });
        let Some(base) = root.unqualified_attribute("camera") else {
            if cameras.is_empty() && !selector_is_keyed {
                return Ok(None);
            }
            return Err(self.error(root, "named cameras require an authored scene camera"));
        };
        self.sample
            .discrete(root, "camera", base, |id| {
                cameras
                    .get(id)
                    .cloned()
                    .ok_or_else(|| format!("unknown camera {id:?}"))
            })
            .map(Some)
            .map_err(|e| self.error(root, &e))
    }

    fn children(&mut self, node: Node, host: &Host) -> Result<String, String> {
        let mut result = String::new();
        self.paint_children(node, host, &mut result)?;
        Ok(result)
    }

    fn paint_children(
        &mut self,
        node: Node,
        host: &Host,
        picture: &mut String,
    ) -> Result<(), String> {
        for child in node.children().filter(|&n| attachments::drawable(n)) {
            self.paint_into(child, host, picture)?;
        }
        Ok(())
    }

    fn paint_into(
        &mut self,
        node: Node,
        parent_host: &Host,
        picture: &mut String,
    ) -> Result<(), String> {
        let scope = self.scope_to_viewport;
        let time = self.sample.time.clone();
        let result = self.paint_tree(node, parent_host, picture);
        // A failed descendant can leave several scopes and sequence clocks open.
        self.scope_to_viewport = scope;
        self.sample.time = time;
        result
    }

    fn paint_tree(
        &mut self,
        root: Node,
        parent_host: &Host,
        picture: &mut String,
    ) -> Result<(), String> {
        // Only shapes establish hosts. Groups and inline sequences inherit the
        // nearest shape's geometry, sampled before switching sequence clocks.
        let mut hosts = Vec::new();
        let mut layers = Vec::new();
        let mut next = Some(root);
        loop {
            if let Some(node) = next.take() {
                let parent = hosts.last().unwrap_or(parent_host);
                let own = if node.has_tag_name("shape") {
                    Some(self.shape_host(node)?)
                } else {
                    None
                };
                if let Some(layer) = self.begin_layer(node, parent, picture)? {
                    if let Some(host) = own {
                        hosts.push(host);
                    }
                    layers.push(layer);
                }
            }
            let Some(layer) = layers.last_mut() else {
                break;
            };
            let host = hosts.last().unwrap_or(parent_host);
            if let Some(c) = layer.composite.as_deref_mut() {
                c.finish_mask(self, picture)?;
            }
            let composite = layer.composite.as_deref_mut();
            match layer.phase {
                Phase::Coverage => {
                    layer.phase = Phase::Content;
                    if let Some(c) = composite
                        && let Some(dest) = &c.destination
                        && c.mask.is_some()
                    {
                        let white = dest.frame.coverage_plane();
                        next = c.start_mask(self, MaskTarget::Coverage(white), host, picture)?;
                    }
                }
                Phase::Content => {
                    layer.phase = Phase::Children;
                    if let Some(c) = composite {
                        c.prepare_backdrop(self, layer.node, picture)?;
                    }
                    if let Some(time) = layer.sequence_time.take() {
                        if let Some(href) = layer.node.unqualified_attribute("href") {
                            picture.push_str(&self.referenced_sequence(layer.node, href, time)?);
                        } else {
                            layer.sequence_time = self.sample.time.replace(time);
                        }
                    }
                }
                Phase::Children => {
                    if let Some(child) = layer
                        .children
                        .find(|&n| Some(n) == layer.geometry || attachments::drawable(n))
                    {
                        if Some(child) == layer.geometry {
                            self.paint_geometry(layer.node, picture)?;
                        } else {
                            next = Some(child);
                        }
                        continue;
                    }
                    if let Some(time) = layer.sequence_time.take() {
                        self.sample.time = Some(time);
                    }
                    layer.phase = Phase::Measurement;
                    if let Some(c) = composite {
                        if let Some(filter) = c.filter {
                            *picture = filters::render(self, filter, std::mem::take(picture))?;
                        }
                        if c.mask.is_some()
                            && !c.destination.as_ref().is_some_and(|d| d.frame.pass_through)
                        {
                            next = c.start_mask(self, MaskTarget::Content, host, picture)?;
                        }
                    }
                }
                Phase::Measurement => {
                    self.scope_to_viewport = layer.parent_scope;
                    layer.phase = Phase::Finish;
                    if let Some(c) = composite
                        && c.measure
                        && c.destination.is_none()
                    {
                        if layer.geometry.is_some() {
                            picture.push_str(&graphics::geometry_coverage(self, layer.node)?);
                        } else if c.mask.is_some() {
                            next = c.start_mask(self, MaskTarget::Measurement, host, picture)?;
                        }
                    }
                }
                Phase::Finish => {
                    let layer = layers.pop().unwrap();
                    if let Some(c) = layer.composite {
                        self.composite(layer.node, picture, *c)?;
                    } else {
                        picture.push_str("</g>");
                    }
                    if layer.geometry.is_some() {
                        hosts.pop();
                    }
                }
            }
        }
        Ok(())
    }

    fn shape_host(&mut self, node: Node) -> Result<Host, String> {
        let source = graphics::geometry(node);
        let host = if !attachments::needs_host(node) {
            Host::empty()
        } else if source.has_tag_name("text") {
            Host::bounds_only(Some(crate::text::attachment_bounds(self, source)?))
        } else {
            match Host::geometry(self, source) {
                Ok(host) => host,
                Err(e) => {
                    self.report_invalid_geometry(source, e)?;
                    Host::empty()
                }
            }
        };
        Ok(host)
    }

    fn begin_layer<'a, 'i>(
        &mut self,
        node: Node<'a, 'i>,
        parent_host: &Host,
        picture: &mut String,
    ) -> Result<Option<Layer<'a, 'i>>, String> {
        let source_time = if node.has_tag_name("sequence") {
            let Some(time) = self.sequence_time(node)? else {
                if self.output.options.inspect_attachments {
                    picture.push_str(&format!(
                        "<g{}/>",
                        self.inspection(node, kurbo::Point::ORIGIN, false)
                    ));
                }
                return Ok(None);
            };
            Some(time)
        } else {
            None
        };
        let (transform, inspect) = self.placed_transform(node, parent_host)?;
        let parent = self.scope_to_viewport;
        let local = if parent.is_some() {
            backdrop::affine(&transform).map_err(|message| self.error(node, &message))?
        } else {
            Affine::IDENTITY
        };
        let scope = parent.map(|parent| parent * local);
        let filter = node
            .children()
            .find(|n| n.has_tag_name("filter"))
            .filter(|filter| {
                filter
                    .children()
                    .any(|n| n.is_element() && n.tag_name().namespace().is_none())
            });
        let mode = self.string(
            node,
            "blend-mode",
            if tag(node) == "group" {
                "pass-through"
            } else {
                "normal"
            },
        )?;
        let pass = mode == "pass-through" && filter.is_none();
        let blend = match mode.as_str() {
            "normal" | "pass-through" => backdrop::Blend::Normal,
            "multiply" => backdrop::Blend::Multiply,
            "screen" => backdrop::Blend::Screen,
            _ => return Err(self.error(node, "invalid drawable blend mode")),
        };
        let opacity = self.scalar(node, "opacity", 1.)?;
        if !(0.0..=1.0).contains(&opacity) {
            return Err(self.error(node, "opacity outside [0,1]"));
        }
        let mask = node.children().find(|n| n.has_tag_name("mask"));
        let sigma = backdrop::operation(node)
            .map(|blur| {
                self.sample
                    .scalar_checked(blur, "sigma", Some(0.0), |v| v >= 0.0)
                    .map_err(|message| self.error(blur, &message))
            })
            .transpose()?
            .unwrap_or_default();
        let reads = self.destination_ancestors.contains(&node.id());
        let uses_destination =
            (pass && reads) || sigma > 0.0 || !matches!(blend, backdrop::Blend::Normal);
        let mut destination = None;
        let mut opening = format!(
            r#"<g{inspect} transform="{transform}" opacity="{opacity}" style="isolation:isolate">"#
        );
        if let (Some(parent), Some(owner)) = (parent, scope)
            && uses_destination
            && opacity > 0.0
            && !picture.is_empty()
            && owner.determinant() != 0.0
        {
            let frame = backdrop::Frame {
                viewport: self.backdrop_viewport,
                parent,
                local,
                sigma,
                opacity,
                blend,
                pass_through: pass,
            };
            let geometry = if sigma > 0.0 && tag(node) == "shape" {
                Some(graphics::geometry_coverage(self, node)?)
            } else {
                None
            };
            if pass {
                opening = format!(r#"<g{inspect} transform="{transform}">"#);
            }
            destination = Some(Destination {
                frame,
                geometry,
                coverage: None,
            });
        }
        let measure = self.measuring_plane && sigma > 0.0 && opacity > 0.0;
        let composite =
            if reads || destination.is_some() || filter.is_some() || mask.is_some() || measure {
                Some(Box::new(Composite {
                    picture: std::mem::take(picture),
                    ordinary: None,
                    pending: None,
                    opening,
                    mask,
                    filter,
                    destination,
                    measure,
                }))
            } else {
                picture.push_str(&opening);
                None
            };
        self.scope_to_viewport = scope;
        Ok(Some(Layer {
            node,
            children: node.children(),
            geometry: node.has_tag_name("shape").then(|| graphics::geometry(node)),
            parent_scope: parent,
            phase: Phase::Coverage,
            sequence_time: source_time,
            composite,
        }))
    }

    fn composite(
        &mut self,
        node: Node,
        picture: &mut String,
        composite: Composite,
    ) -> Result<(), String> {
        let Composite {
            picture: parent,
            opening,
            mask,
            destination,
            ordinary,
            ..
        } = composite;
        let body = std::mem::replace(picture, parent);
        if let Some(Destination {
            frame,
            geometry,
            coverage,
        }) = destination
        {
            if frame.pass_through {
                if mask.is_none() && frame.opacity == 1.0 {
                    *picture = format!("{opening}{body}</g>");
                } else {
                    frame
                        .replace(picture, &body, None, coverage.as_deref(), "", &self.id())
                        .map_err(|message| self.error(node, &message))?;
                }
                return Ok(());
            }
            let ordinary = ordinary.as_deref().unwrap_or(&body);
            let normal = format!("{opening}{ordinary}</g>");
            return frame
                .replace(
                    picture,
                    &body,
                    geometry.as_deref(),
                    coverage.as_deref(),
                    &normal,
                    &self.id(),
                )
                .map_err(|message| self.error(node, &message));
        }
        picture.push_str(&opening);
        picture.push_str(&body);
        picture.push_str("</g>");
        Ok(())
    }

    fn in_scope<T>(
        &mut self,
        scope: Option<Affine>,
        action: impl FnOnce(&mut Self) -> Result<T, String>,
    ) -> Result<T, String> {
        let previous = std::mem::replace(&mut self.scope_to_viewport, scope);
        let result = action(self);
        self.scope_to_viewport = previous;
        result
    }

    fn paint_geometry(&mut self, node: Node, picture: &mut String) -> Result<(), String> {
        let own = graphics::shape(self, node)?;
        if self.output.options.inspect_attachments {
            picture.push_str(&format!(
                r#"<g data-ncf-paint="{}{}">{own}</g>"#,
                self.output.inspection_prefix,
                attachments::address(node)
            ));
        } else {
            picture.push_str(&own);
        }
        Ok(())
    }

    fn sequence_time(&self, node: Node) -> Result<Option<Time>, String> {
        let clock = |name| {
            self.sample
                .placement_time(node.unqualified_attribute(name).unwrap_or(""))
                .map_err(|e| self.error(node, &format!("{name}: {e}")))
        };
        let begin = clock("begin")?;
        let dur = clock("dur")?;
        let start = sample::seconds(node.unqualified_attribute("source-start").unwrap_or(""))
            .map_err(|e| self.error(node, &format!("source-start: {e}")))?;
        if dur <= Time::zero() {
            return Err(self.error(node, "dur must be positive"));
        }
        if self.scalar(node, "gain", 1.)? < 0.0 {
            return Err(self.error(node, "gain must be nonnegative"));
        }
        let t = self
            .sample
            .time
            .as_ref()
            .ok_or_else(|| self.error(node, "placement requires --frame or --time"))?;
        if *t < begin || *t >= &begin + dur {
            return Ok(None);
        }
        Ok(Some(start + (t - begin)))
    }

    fn referenced_sequence(
        &mut self,
        node: Node,
        href: &str,
        source_time: Time,
    ) -> Result<String, String> {
        let relative = Path::new(href);
        if relative.is_absolute() || href.contains(':') || !is_scene_path(relative) {
            return Err(self.error(
                node,
                "preview accepts local relative .nothing references only",
            ));
        }
        let path = self.path.parent().unwrap_or(Path::new(".")).join(relative);
        let prefix_len = self.output.inspection_prefix.len();
        if self.output.options.inspect_attachments {
            self.output
                .inspection_prefix
                .push_str(&attachments::address(node));
            self.output.inspection_prefix.push_str("/source/");
        }
        let inner = render_file(
            &path,
            Address::Time(source_time),
            Some(self.viewport),
            self.fonts,
            self.output,
        );
        self.output.inspection_prefix.truncate(prefix_len);
        inner.map_err(|e| self.error(node, &format!("source {href:?}: {e}")))
    }
}

pub(crate) enum Address<'a> {
    Base,
    Frame(&'a str),
    Time(Time),
}

fn render_file(
    path: &Path,
    address: Address,
    viewport: Option<(f64, f64)>,
    fonts: &Fonts,
    output: &mut Output,
) -> Result<String, String> {
    if !is_scene_path(path) {
        return Err(format!("{}: expected a .nothing source", path.display()));
    }
    let canonical = path
        .canonicalize()
        .map_err(|e| format!("{}: {e}", path.display()))?;
    if output.destination.as_ref() == Some(&canonical) {
        return Err(format!("output would overwrite source {}", path.display()));
    }
    if output.sources.contains(&canonical) {
        return Err(format!("cyclic reference to {}", path.display()));
    }
    let input = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let doc = Document::parse(&input).map_err(|e| format!("{}: {e}", path.display()))?;
    schema::validate(&doc, path)?;
    let root = doc.root_element();
    let dims = match (
        root.unqualified_attribute("width"),
        root.unqualified_attribute("height"),
    ) {
        (Some(w), Some(h)) => positive(w).and_then(|w| Ok((w, positive(h)?))),
        (None, None) => {
            viewport.ok_or("scene needs a caller viewport (--viewport WIDTHxHEIGHT)".to_string())
        }
        _ => Err("width and height must be supplied together".to_string()),
    }
    .map_err(|e| format!("{}: {e}", location(path, root)))?;
    let rate = root
        .unqualified_attribute("frame-rate")
        .map(sample::rate)
        .transpose()
        .map_err(|e| format!("{}: {e}", location(path, root)))?;
    if rate.is_none()
        && doc
            .descendants()
            .any(|n| n.has_tag_name("animate") || n.has_tag_name("sequence"))
    {
        return Err(format!(
            "{}: a timed scene requires frame-rate",
            location(path, root)
        ));
    }
    let time = match address {
        Address::Base => None,
        Address::Time(t) => Some(t),
        Address::Frame(f) => Some(sample::frame_time(
            f,
            rate.as_ref().ok_or_else(|| {
                format!(
                    "{}: --frame needs an authored frame-rate",
                    location(path, root)
                )
            })?,
        )?),
    };
    // Mark each parent at most once instead of scanning every group's subtree.
    let mut destination_ancestors = HashSet::new();
    for node in doc.descendants().filter(|&n| needs_destination(n)) {
        for parent in node.ancestors().skip(1) {
            if !destination_ancestors.insert(parent.id()) {
                break;
            }
        }
    }
    output.sources.push(canonical);
    let body = Context {
        path,
        sample: Sample { time, rate },
        viewport: dims,
        backdrop_viewport: dims,
        scope_to_viewport: (!destination_ancestors.is_empty()
            || doc.descendants().any(|n| n.has_tag_name("brush")))
        .then_some(Affine::IDENTITY),
        destination_ancestors,
        measuring_plane: false,
        fonts,
        output,
    }
    .scene(root);
    output.sources.pop();
    let (w, h) = dims;
    Ok(format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}" overflow="hidden">{}</svg>"#,
        body?
    ))
}

pub(crate) fn preview(
    path: &Path,
    address: Address,
    viewport: Option<(f64, f64)>,
    fonts: &Fonts,
    destination: Option<PathBuf>,
    options: Options,
) -> Result<String, String> {
    let mut output = Output {
        destination,
        options,
        ..Output::default()
    };
    render_file(path, address, viewport, fonts, &mut output)
}

fn needs_destination(node: Node) -> bool {
    node.has_tag_name("backdrop-filter")
        || node
            .unqualified_attribute("blend-mode")
            .is_some_and(|mode| mode != "normal")
        || (node.has_tag_name("animate")
            && node.unqualified_attribute("attributeName") == Some("blend-mode"))
}
