use crate::{
    fonts::Fonts,
    graphics,
    graphics::attachment::Host,
    is_scene_path, positive,
    sample::{self, Sample, Time},
    schema,
    xml::UnqualifiedAttributes,
};
use kurbo::{Affine, Rect};
use num_traits::Zero;
use resvg::usvg;
use roxmltree::{Document, Node};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

struct CachedSample {
    source: String,
    sets: Vec<String>,
    saved: Option<String>,
    root: bool,
    best_effort: bool,
    rig: bool,
    sample: Sample,
}

std::thread_local! {
    /// Reuse a checked rig and its spring and pose steps across a frame sequence.
    /// The source, host inputs and reader mode are part of the binding.
    static SAMPLES: std::cell::RefCell<HashMap<PathBuf, Vec<CachedSample>>> =
        std::cell::RefCell::new(HashMap::new());
}

fn shared_sample(
    path: &Path,
    canonical: &Path,
    doc: &Document,
    saved: Option<&str>,
    output: &mut Output,
) -> Result<(Sample, bool), String> {
    let root = output.sources.is_empty();
    let best_effort = output.options.best_effort;
    if let Some(sample) = SAMPLES.with(|all| {
        let all = all.borrow();
        let cached = all.get(canonical)?.iter().find(|cached| {
            cached.root == root
                && cached.best_effort == best_effort
                && cached.saved.as_deref() == saved
                && cached.sets == output.options.sets
                && cached.source == doc.input_text()
        })?;
        Some((cached.sample.clone(), cached.rig))
    }) {
        return Ok(sample);
    }
    let rig = ncf_motion::uses_rig(doc);
    let inputs = Sample::placement_inputs(doc, saved, &output.options.sets)?;
    let sample = Sample::prepare(
        doc,
        &inputs,
        root,
        |node| schema::check_node(node, rig),
        |message| {
            if !best_effort {
                return Err(message);
            }
            let message = format!("{}:{message}", path.display());
            if output.reported.insert(message.clone()) {
                eprintln!("{message}");
            }
            Ok(())
        },
    )
    .map_err(|e| format!("{}:{e}", path.display()))?;
    let cached = CachedSample {
        source: doc.input_text().to_owned(),
        sets: output.options.sets.clone(),
        saved: saved.map(str::to_owned),
        root,
        best_effort,
        rig,
        sample: sample.clone(),
    };
    SAMPLES.with(|all| {
        // Alternating two performances of one source should keep both histories.
        let mut all = all.borrow_mut();
        let variants = all.entry(canonical.to_owned()).or_default();
        variants.retain(|entry| entry.source == cached.source);
        if variants.len() == 8 {
            variants.remove(0);
        }
        variants.push(cached);
    });
    Ok((sample, rig))
}

pub(crate) mod attachments;
mod backdrop;
pub(crate) mod filters;
mod image;
pub(crate) mod order;
mod spatial;

// usvg limits SVG nesting. For rasterization only, omit identity wrappers
// around a single group. If the wrapper isolates, the child must provide
// the same isolation. Keep the original SVG for inspection.
fn raster_tree(svg: &str) -> Result<usvg::Tree, usvg::Error> {
    let doc = Document::parse(svg).map_err(usvg::Error::ParsingFailed)?;
    let mut omit = Vec::new();
    for group in doc.descendants().filter(|n| n.has_tag_name("g")) {
        let Some(child) = group.first_element_child() else {
            continue;
        };
        if child.next_sibling_element().is_some()
            || !child.has_tag_name("g")
            || (group.unqualified_attribute("style").is_some()
                && child.unqualified_attribute("style") != Some("isolation:isolate"))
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
    let resolvers = usvg::Resolvers::default();
    if omit.is_empty() {
        return usvg::Tree::from_xmltree(&doc, &options, &resolvers);
    }
    omit.sort_unstable();
    let mut flat = String::with_capacity(svg.len());
    let mut cursor = 0;
    for (start, end) in omit {
        flat.push_str(&svg[cursor..start]);
        cursor = end;
    }
    flat.push_str(&svg[cursor..]);
    usvg::Tree::from_str(&flat, &options, &resolvers)
}

#[derive(Default)]
pub(crate) struct Options {
    pub png: bool,
    pub best_effort: bool,
    pub inspect_attachments: bool,
    /// Host values for parameters: `ID=V`, or `ID=V@T,V@T,…` linear between instants.
    pub sets: Vec<String>,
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
    images: HashMap<(PathBuf, ncf_image::Format), std::rc::Rc<image::Asset>>,
    // Nested source documents share SVG identifiers and one reference stack.
    next_id: usize,
    sources: Vec<PathBuf>,
    // A referenced scene starts its own addresses. Prefix them by the placement
    // so two instances in one inspected SVG can be distinguished.
    inspection_prefix: String,
    destination: Option<PathBuf>,
    options: Options,
    reported: HashSet<String>,
    // The requested instant, as a sample refusal names it.
    instant: String,
}

// One entry per active drawable. Ordinary SVG groups stream straight into
// the output. Effects that need a complete subtree save the parent picture.
struct Layer<'a, 'i> {
    node: Node<'a, 'i>,
    children: roxmltree::Children<'a, 'i>,
    // Members by `order`, read once the scope's clock is set. None paints the tree.
    sorted: Option<std::vec::IntoIter<Node<'a, 'i>>>,
    ordered: bool,
    geometry: Option<Node<'a, 'i>>,
    parent_scope: Option<Affine>,
    phase: Phase,
    sequence_time: Option<Time>,
    composite: Option<Box<Composite<'a, 'i>>>,
    // A sorted member's open groups: they place it and composite nothing.
    wrap: Option<Wrap<'a, 'i>>,
}

struct Wrap<'a, 'i> {
    member: Option<Node<'a, 'i>>,
    local: Affine,
    parent_scope: Option<Affine>,
    // The scope's picture, set aside while the member paints alone. None when the member reads
    // the scope's picture, which then holds it in the member's coordinates.
    saved: Option<String>,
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
    // How meshes painted before a mesh source switched them to coverage.
    mesh_coverage: Option<bool>,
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
    clipped: bool,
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
        let mut initial = if self.mask.is_none() && !self.clipped && frame.opacity == 1.0 {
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
            graphics::Mask::Paint {
                source,
                kind,
                coverage,
            } => {
                let mesh_coverage =
                    coverage.map(|coverage| std::mem::replace(&mut ctx.meshes.coverage, coverage));
                self.pending = Some(PendingMask {
                    target,
                    source,
                    kind,
                    body: std::mem::take(picture),
                    mesh_coverage,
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
            mesh_coverage,
        }) = self.pending.take()
        {
            if let Some(previous) = mesh_coverage {
                ctx.meshes.coverage = previous;
            }
            let content = target.content(&body);
            let result = graphics::painted_mask(ctx, &kind, source, content, picture)?;
            *picture = body;
            self.apply_mask(target, result, picture);
        }
        Ok(())
    }
}

/// A scene keeps its own logical viewport for layout and clipping. Raster
/// operations share the enclosing picture's pixel grid across file boundaries.
#[derive(Clone, Copy)]
pub(crate) struct RasterSpace {
    pub(crate) size: (f64, f64),
    pub(crate) from_viewport: Affine,
}

impl RasterSpace {
    fn local(size: (f64, f64)) -> Self {
        Self {
            size,
            from_viewport: Affine::IDENTITY,
        }
    }

    /// Backdrop blur clamps at the scene edge. A source filter inside the
    /// scene or above its placement can move offscreen paint into view.
    /// Match Nothing's draw_reference scale and per-axis limit for a full surface.
    fn full_scene(self, (w, h): (f64, f64)) -> Self {
        const MAX_SURFACE_DIMENSION: f64 = 8192.;
        let [a, b, c, d, _, _] = self.from_viewport.as_coeffs();
        let extent = |length: f64| length.ceil().clamp(1., MAX_SURFACE_DIMENSION);
        let size = (extent(w * a.hypot(b)), extent(h * c.hypot(d)));
        Self {
            size,
            from_viewport: Affine::scale_non_uniform(size.0 / w, size.1 / h),
        }
    }
}

pub(crate) struct Context<'a> {
    path: &'a Path,
    rig: bool,
    pub(super) sample: Sample,
    viewport: (f64, f64),
    pub(crate) raster: RasterSpace,
    scope_to_viewport: Option<Affine>,
    measuring_plane: bool,
    destination_ancestors: HashSet<roxmltree::NodeId>,
    pub(crate) fonts: &'a Fonts,
    output: &'a mut Output,
    pub(crate) meshes: graphics::mesh::Meshes,
    // A sequence placement and any host above it keep their enclosing clock.
    enclosing_times: HashMap<Option<roxmltree::NodeId>, Time>,
}

impl Context<'_> {
    pub(crate) fn error(&self, node: Node, message: &str) -> String {
        format!(
            "{}:{}",
            self.path.display(),
            sample::diagnostic(node, message, &self.output.instant)
        )
    }
    pub(crate) fn report(&mut self, node: Node, message: &str) -> Result<(), String> {
        let message = match attachments::address(node) {
            address if address.is_empty() => self.error(node, message),
            address => self.error(node, &format!("{address}: {message}")),
        };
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
        if graphics::mesh::flattened(node) {
            // Meshes carry their own placement, and warps bend what lies inside them.
            return Ok(("matrix(1 0 0 1 0 0)".into(), String::new()));
        }
        let frame = self.locate(node, host)?;
        let transform = frame.apply(self.transform(node)?);
        Ok((transform, self.inspection(node, frame.point, true)))
    }

    /// A clip can name a mesh in a branch that has not painted yet. Resolve
    /// its ancestors just as the painter would, including attachment frames
    /// and transforms inside a warp that are baked into points.
    pub(crate) fn mesh_transform(&mut self, node: Node) -> Result<Affine, String> {
        let host = if attachments::takes_locator(node) {
            Some(
                match node.ancestors().skip(1).find(|n| n.has_tag_name("shape")) {
                    Some(shape) => self.on_owner_clock(shape, |ctx| ctx.shape_host(shape))?,
                    None => Host::scene(self.viewport.0, self.viewport.1),
                },
            )
        } else {
            None
        };
        self.on_owner_clock(node, |ctx| {
            let mut transform = ctx.transform(node)?;
            if let Some(host) = host {
                transform = ctx.locate(node, &host)?.apply(transform);
            }
            backdrop::affine(&transform).map_err(|e| ctx.error(node, &e))
        })
    }

    fn on_owner_clock<T>(
        &mut self,
        node: Node,
        f: impl FnOnce(&mut Self) -> Result<T, String>,
    ) -> Result<T, String> {
        if self.enclosing_times.is_empty() {
            return f(self);
        }
        let Some(time) = self.enclosing_times.get(&sample::timeline(node)) else {
            return f(self);
        };
        let current = self.sample.time.replace(time.clone());
        let result = f(self);
        self.sample.time = current;
        result
    }

    /// A local reference resolved against the source file, as a cache key.
    pub(crate) fn resolve_local(&self, href: &str) -> PathBuf {
        self.path.parent().unwrap_or(Path::new(".")).join(href)
    }
    /// The brush reads PNG by signature, regardless of the file extension.
    pub(crate) fn read_artwork(&self, brush: Node) -> Result<Vec<u8>, String> {
        let href = brush.unqualified_attribute("href").unwrap(); // Required by the schema.
        let relative = Path::new(href);
        if relative.has_root() || href.contains(':') {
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
    fn scope_to_output(&self) -> Affine {
        self.raster.from_viewport * self.scope_to_viewport.unwrap_or(Affine::IDENTITY)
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
        let (selected, camera) = self.active_camera(root)?.unzip();
        let filter = selected.and_then(|n| n.children().find(|c| c.has_tag_name("filter")));
        if let Some(filter) = filter.filter(Node::has_children) {
            self.report(
                filter,
                "the preview does not apply a camera's filter. --best-effort leaves it out",
            )?;
        }
        if let Some(spatial::Camera::Spatial(camera)) = camera {
            // Projection consumes local plane textures before the scene is placed.
            self.raster = RasterSpace::local(self.viewport);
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
            // Meshes rasterize at output pixels: a camera that pulls back must not clip them to
            // the scene's own rectangle, nor raster them finer than they show.
            self.meshes.camera = backdrop::affine(&transform)?;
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

    /// The camera that the scene selects now, and how it frames the artwork.
    fn active_camera<'a, 'i>(
        &self,
        root: Node<'a, 'i>,
    ) -> Result<Option<(Node<'a, 'i>, spatial::Camera<'a, 'i>)>, String> {
        let (w, h) = self.viewport;
        let (mid_x, mid_y) = (w / 2., h / 2.);
        let mut cameras = HashMap::new();
        let mut spatial_scene = None;
        let source = self.sample.at(None);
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
            cameras.insert(id, (node, camera));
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
        if let Some(members) = self.sorted_members(node)? {
            for member in members {
                if member.parent_element() == Some(node) {
                    self.paint_into(member, host, picture)?;
                    continue;
                }
                let mut wrap = self.begin_wrap(member, node, host, picture)?;
                let result = self.paint_into(member, host, picture);
                self.end_wrap(&mut wrap, picture);
                result?;
            }
            return Ok(());
        }
        for child in node.children().filter(|&n| attachments::drawable(n)) {
            self.paint_into(child, host, picture)?;
        }
        Ok(())
    }

    /// A scope's members by increasing `order`, ties in document order, or None when none of
    /// them carries an order and the scope paints in tree order. An open group's drawables
    /// belong to the enclosing scope.
    fn sorted_members<'a, 'i>(
        &mut self,
        node: Node<'a, 'i>,
    ) -> Result<Option<Vec<Node<'a, 'i>>>, String> {
        if !self.rig
            || !matches!(tag(node), "scene" | "group" | "sequence" | "plane")
            || order::open(node)
        {
            return Ok(None);
        }
        if !order::members(node).any(order::has_order) {
            return Ok(None);
        }
        let mut keyed = Vec::new();
        for member in order::members(node) {
            let order = self.scalar(member, "order", 0.)?;
            if !order.is_finite() {
                return Err(self.error(member, "non-finite sampled order"));
            }
            keyed.push((order, member));
        }
        // Stable numeric order preserves document order for ties, including -0 and +0.
        keyed.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        Ok(Some(keyed.into_iter().map(|(_, member)| member).collect()))
    }

    /// Place a sorted member by the transforms of the open groups above it.
    fn begin_wrap<'a, 'i>(
        &mut self,
        member: Node<'a, 'i>,
        scope_node: Node<'a, 'i>,
        host: &Host,
        picture: &mut String,
    ) -> Result<Wrap<'a, 'i>, String> {
        let mut local = Affine::IDENTITY;
        for group in member.ancestors().skip(1).take_while(|&n| n != scope_node) {
            let (transform, _) = self.placed_transform(group, host)?;
            local = backdrop::affine(&transform).map_err(|e| self.error(group, &e))? * local;
        }
        let parent_scope = self.scope_to_viewport;
        let scope = parent_scope.map(|parent| parent * local);
        let reads = scope.is_some_and(|s| s.determinant() != 0.0)
            && (needs_destination(member) || self.destination_ancestors.contains(&member.id()));
        let saved = if reads {
            // The member reads what the scope painted so far, in its own coordinates.
            *picture = backdrop::transformed(local.inverse(), picture);
            None
        } else {
            Some(std::mem::take(picture))
        };
        self.scope_to_viewport = scope;
        Ok(Wrap {
            member: Some(member),
            local,
            parent_scope,
            saved,
        })
    }

    fn end_wrap(&mut self, wrap: &mut Wrap, picture: &mut String) {
        self.scope_to_viewport = wrap.parent_scope;
        let body = backdrop::transformed(wrap.local, picture);
        match wrap.saved.take() {
            Some(parent) => {
                *picture = parent;
                picture.push_str(&body);
            }
            None => *picture = body,
        }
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
            if let Some(wrap) = &mut layer.wrap {
                if let Some(member) = wrap.member.take() {
                    next = Some(member);
                } else {
                    self.end_wrap(wrap, picture);
                    layers.pop();
                }
                continue;
            }
            if let Some(c) = layer.composite.as_deref_mut() {
                c.finish_mask(self, picture)?;
            }
            let mut composite = layer.composite.as_deref_mut();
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
                        if c.clipped
                            && let Some(dest) = &mut c.destination
                        {
                            let plane = match dest.coverage.take() {
                                Some(coverage) => coverage,
                                None => dest.frame.coverage_plane(),
                            };
                            dest.coverage = Some(graphics::clip::apply(self, layer.node, plane)?);
                        }
                        c.prepare_backdrop(self, layer.node, picture)?;
                    }
                    if layer.node.has_tag_name("mesh") {
                        graphics::mesh::paint(self, layer.node, picture)?;
                    }
                    if let Some(time) = layer.sequence_time.take() {
                        if let Some(href) = layer.node.unqualified_attribute("href") {
                            picture.push_str(&self.referenced_sequence(layer.node, href, time)?);
                        } else {
                            layer.sequence_time = self.sample.time.replace(time);
                            if let Some(parent_time) = &layer.sequence_time {
                                self.enclosing_times
                                    .entry(sample::timeline(layer.node))
                                    .or_insert_with(|| parent_time.clone());
                            }
                        }
                    }
                }
                Phase::Children => {
                    if !layer.ordered {
                        layer.ordered = true;
                        if layer.geometry.is_none() {
                            layer.sorted = self.sorted_members(layer.node)?.map(Vec::into_iter);
                        }
                    }
                    if let Some(member) = layer.sorted.as_mut().and_then(Iterator::next) {
                        if member.parent_element() == Some(layer.node) {
                            next = Some(member);
                        } else {
                            let wrap = self.begin_wrap(member, layer.node, host, picture)?;
                            layers.push(Layer {
                                node: member,
                                children: member.children(),
                                sorted: None,
                                ordered: true,
                                geometry: None,
                                parent_scope: None,
                                phase: Phase::Finish,
                                sequence_time: None,
                                composite: None,
                                wrap: Some(wrap),
                            });
                        }
                        continue;
                    }
                    if layer.sorted.is_none()
                        && let Some(child) = layer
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
                    if let Some(c) = composite.as_deref_mut()
                        && c.clipped
                    {
                        // A clip cuts the content after its mask. Pass-through clips by coverage.
                        match &c.destination {
                            Some(dest) if dest.frame.pass_through => {}
                            Some(_) => {
                                let ordinary = c.ordinary.take().unwrap_or_else(|| picture.clone());
                                c.ordinary =
                                    Some(graphics::clip::apply(self, layer.node, ordinary)?);
                            }
                            None => {
                                let body = std::mem::take(picture);
                                *picture = graphics::clip::apply(self, layer.node, body)?;
                            }
                        }
                    }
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
            if matches!(tag(node), "group" | "warp") {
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
        // A geometry mask reads only triangle coverage. A part of a pose
        // shows at the pose's opacity for it.
        let opacity = if self.meshes.coverage && node.has_tag_name("mesh") {
            1.0
        } else if node.has_tag_name("group") {
            opacity
                * self
                    .sample
                    .pose_opacity(node)
                    .map_err(|e| self.error(node, &e))?
        } else {
            opacity
        };
        let mask = node.children().find(|n| n.has_tag_name("mask"));
        let clipped = node.children().any(|n| n.has_tag_name("clip"));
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
        // A referenced SVG supplies its own isolation via its viewport clip.
        // Stacking redundant layers in resvg can clip a large, cropped source.
        let reference = self.output.options.png
            && node.has_tag_name("sequence")
            && node.has_unqualified_attribute("href");
        let isolation = if (pass || reference) && opacity == 1.0 {
            ""
        } else {
            r#" style="isolation:isolate""#
        };
        let mut opening =
            format!(r#"<g{inspect} transform="{transform}" opacity="{opacity}"{isolation}>"#);
        if let Some(parent) = parent.map(|p| self.raster.from_viewport * p)
            && uses_destination
            && opacity > 0.0
            && !picture.is_empty()
            && (parent * local).determinant() != 0.0
        {
            let frame = backdrop::Frame {
                viewport: self.raster.size,
                parent,
                local,
                sigma,
                opacity,
                blend,
                pass_through: pass,
                keep_outside: node
                    .ancestors()
                    .any(|a| a.children().any(|n| n.has_tag_name("filter"))),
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
        let composite = if reads
            || destination.is_some()
            || filter.is_some()
            || mask.is_some()
            || clipped
            || measure
        {
            Some(Box::new(Composite {
                picture: std::mem::take(picture),
                ordinary: None,
                pending: None,
                opening,
                mask,
                filter,
                destination,
                measure,
                clipped,
            }))
        } else {
            picture.push_str(&opening);
            None
        };
        self.scope_to_viewport = scope;
        Ok(Some(Layer {
            node,
            children: node.children(),
            sorted: None,
            ordered: false,
            geometry: node.has_tag_name("shape").then(|| graphics::geometry(node)),
            parent_scope: parent,
            phase: Phase::Coverage,
            sequence_time: source_time,
            composite,
            wrap: None,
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
            clipped,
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
                if mask.is_none() && !clipped && frame.opacity == 1.0 {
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
        if relative.has_root() || href.contains(':') || !is_scene_path(relative) {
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
        // Filters can bring offscreen pixels back into the parent viewport.
        let filtered = node
            .ancestors()
            .any(|n| n.children().any(|c| c.has_tag_name("filter")));
        let visible = self
            .scope_to_viewport
            .filter(|scope| {
                self.output.options.png
                    && scope.determinant() != 0.
                    && !filtered
                    && !node.ancestors().any(|n| n.has_tag_name("plane"))
            })
            .map(|scope| {
                let (w, h) = self.viewport;
                scope.inverse().transform_rect_bbox(Rect::new(0., 0., w, h))
            });
        // While measuring a plane there is no target grid yet. Measure
        // the complete referenced artwork in its own coordinates.
        let placement = self.scope_to_viewport.map(|scope| Placement {
            raster: RasterSpace {
                from_viewport: self.raster.from_viewport * scope,
                size: self.raster.size,
            },
            filtered,
            visible,
        });
        let inner = render_file(
            &path,
            Address::Time(source_time),
            Some(self.viewport),
            placement,
            self.fonts,
            Sample::saved_inputs(node),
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

struct Placement {
    raster: RasterSpace,
    filtered: bool,
    // Bounds of the enclosing viewport in this scene's coordinates.
    visible: Option<Rect>,
}

fn render_file(
    path: &Path,
    address: Address,
    viewport: Option<(f64, f64)>,
    placement: Option<Placement>,
    fonts: &Fonts,
    saved: Option<&str>,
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
    let (sample, rig) = shared_sample(path, &canonical, &doc, saved, output)?;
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
    let rate = &sample.rate;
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
    let mut has_filter = false;
    for node in doc.descendants() {
        has_filter |= node.has_tag_name("filter") || node.has_tag_name("backdrop-filter");
        if !needs_destination(node) {
            continue;
        }
        for parent in node.ancestors().skip(1) {
            if !destination_ancestors.insert(parent.id()) {
                break;
            }
        }
    }
    let (raster, visible) = match placement {
        None => (RasterSpace::local(dims), None),
        Some(p) if p.filtered || has_filter => (p.raster.full_scene(dims), None),
        Some(p) => (p.raster, p.visible),
    };
    output.sources.push(canonical);
    let mut context = Context {
        rig,
        path,
        sample: sample.at(time),
        viewport: dims,
        raster,
        scope_to_viewport: (!destination_ancestors.is_empty()
            || doc.descendants().any(|n| {
                n.has_tag_name("brush")
                    || n.has_tag_name("image")
                    || (n.has_tag_name("sequence") && n.has_unqualified_attribute("href"))
            }))
        .then_some(Affine::IDENTITY),
        destination_ancestors,
        measuring_plane: false,
        fonts,
        output,
        meshes: graphics::mesh::Meshes::default(),
        enclosing_times: HashMap::new(),
    };
    // When the enclosing viewport clips more tightly, the nested clip
    // is redundant unless the source needs its own isolated destination.
    let (w, h) = dims;
    let omit_clip = context.destination_ancestors.is_empty()
        && visible.is_some_and(|r| r.is_finite() && Rect::new(0., 0., w, h).contains_rect(r));
    let body = context.scene(root);
    output.sources.pop();
    if omit_clip {
        return body;
    }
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
    let instant = match &address {
        Address::Base => "the base sample".to_owned(),
        Address::Frame(frame) => format!("frame {frame}"),
        Address::Time(time) => format!("{time}s"),
    };
    let mut output = Output {
        destination,
        options,
        instant,
        ..Output::default()
    };
    render_file(path, address, viewport, None, fonts, None, &mut output)
}

/// Rasterize a standalone sample at one pixel per scene unit.
pub(crate) fn raster(svg: &str) -> Result<Vec<u8>, String> {
    use resvg::tiny_skia;
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default(), &usvg::Resolvers::default())
        .map_err(|error| format!("raster: {error}"))?;
    let size = tree.size().to_int_size();
    let mut image =
        tiny_skia::Pixmap::new(size.width(), size.height()).ok_or("raster: invalid viewport")?;
    resvg::render(&tree, tiny_skia::Transform::identity(), &mut image.as_mut());
    image
        .encode_png()
        .map_err(|error| format!("raster: {error}"))
}

fn needs_destination(node: Node) -> bool {
    node.has_tag_name("backdrop-filter")
        || node
            .unqualified_attribute("blend-mode")
            .is_some_and(|mode| mode != "normal")
        || (node.has_tag_name("animate")
            && node.unqualified_attribute("attributeName") == Some("blend-mode"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use resvg::tiny_skia::Pixmap;

    #[test]
    fn linear_sampling_is_local_to_image_paints() {
        use usvg::ImageRendering::{OptimizeQuality, Smooth};

        fn collect(group: &usvg::Group, modes: &mut Vec<usvg::ImageRendering>) {
            for node in group.children() {
                match node {
                    usvg::Node::Group(child) => collect(child, modes),
                    usvg::Node::Image(image) => modes.push(image.rendering_mode()),
                    _ => {}
                }
            }
        }

        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../conformance/still-images/01-postcards.nothing");
        let svg = preview(
            &path,
            Address::Frame("8"),
            None,
            &Fonts::default(),
            None,
            Options {
                png: true,
                ..Default::default()
            },
        )
        .unwrap();
        let tree = raster_tree(&svg).unwrap();
        let mut modes = Vec::new();
        collect(tree.root(), &mut modes);
        // Each row has two paints and a mesh whose texture has already
        // been sampled. A global linear filter changes transformed meshes.
        assert_eq!(modes, [Smooth, Smooth, OptimizeQuality].repeat(5));
    }

    #[test]
    fn cached_samples_are_scoped_to_source_inputs_and_root_status() {
        let path = Path::new("cached.nothing");
        let mut output = Output::default();
        let empty = Document::parse("<scene/>").unwrap();
        let unknown = Document::parse("<scene><typo/></scene>").unwrap();
        shared_sample(path, path, &empty, None, &mut output).unwrap();
        assert!(
            shared_sample(path, path, &unknown, None, &mut output)
                .unwrap_err()
                .contains("unexpected element")
        );
        output.options.sets.push("blink=0".to_owned());
        assert!(shared_sample(path, path, &empty, None, &mut output).is_err());
        output.sources.push("parent.nothing".into());
        shared_sample(path, path, &empty, None, &mut output).unwrap();
        output.sources.clear();
        assert!(shared_sample(path, path, &empty, None, &mut output).is_err());
    }

    fn frame_zero(contents: &str) -> Pixmap {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("scene.nothing");
        fs::write(
            dir.path().join("half.png"),
            include_bytes!("../../../conformance/clips/half.png"),
        )
        .unwrap();
        let scene = format!(
            r##"<scene width="120" height="20" background="#FFFFFFFF" frame-rate="1">{contents}</scene>"##
        );
        fs::write(&path, scene).unwrap();
        render_frame(&path, "0", false)
    }

    fn render_frame(path: &Path, number: &str, png: bool) -> Pixmap {
        let svg = preview(
            path,
            Address::Frame(number),
            None,
            &Fonts::default(),
            None,
            Options {
                png,
                ..Default::default()
            },
        )
        .unwrap();
        Pixmap::decode_png(&raster(&svg).unwrap()).unwrap()
    }

    #[test]
    fn equal_orders_keep_document_order_even_at_negative_zero() {
        let frame = frame_zero(
            r##"<shape><rect width="20" height="20"/>
                 <fill><paint><solid color="#FF0000FF"/></paint></fill></shape>
               <group id="back"><shape order="-0"><rect width="20" height="20"/>
                 <fill><paint><solid color="#0000FFFF"/></paint></fill></shape></group>"##,
        );
        assert_eq!(frame.pixel(5, 5).unwrap().blue(), 255);
        assert_eq!(frame.pixel(5, 5).unwrap().red(), 0);
    }

    #[test]
    fn a_collapsed_open_group_preserves_the_backdrop() {
        let frame = frame_zero(
            r##"<shape><rect width="20" height="20"/>
                 <fill><paint><solid color="#FF0000FF"/></paint></fill></shape>
               <group id="collapsed" scale-x="0"><shape order="1" blend-mode="multiply">
                 <rect width="20" height="20"/>
                 <fill><paint><solid color="#0000FFFF"/></paint></fill></shape></group>"##,
        );
        assert_eq!(&frame.data()[..4], &[255, 0, 0, 255]);
    }

    #[test]
    fn offscreen_paint_in_pass_through_groups_does_not_hide_visible_children() {
        let frame = frame_zero(
            r##"<group><group>
                 <shape><rect width="12" height="12" offset-x="24" offset-y="-190"/>
                   <fill><paint><solid color="#0000FFFF"/></paint></fill></shape>
                 <shape><rect width="12" height="12" offset-x="24" offset-y="10"/>
                   <fill><paint><solid color="#FF0000FF"/></paint></fill></shape>
               </group></group>"##,
        );
        let p = frame.pixel(24, 10).unwrap();
        assert_eq!([p.red(), p.green(), p.blue(), p.alpha()], [255, 0, 0, 255]);
    }

    #[test]
    fn exported_svg_and_png_keep_placed_line_widths() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../conformance/still-images/05-lines.nothing");
        for png in [false, true] {
            let frame = render_frame(&path, "1", png);
            // Inspect every pixel across mesh, clip, normal and Multiply.
            for (column, line, step) in [(0..16, 7..9, 8), (16..48, 30..34, 16)] {
                for row in 0..4 {
                    let y = row * step + step / 2;
                    for x in column.clone() {
                        let p = frame.pixel(x, y).unwrap();
                        let expected = if line.contains(&x) {
                            [0, 142, 158, 255]
                        } else {
                            [255; 4]
                        };
                        assert_eq!(
                            [p.red(), p.green(), p.blue(), p.alpha()],
                            expected,
                            "png={png} ({x},{y})"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_filter_can_shadow_a_mesh_outside_the_parent_crop() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("parent.nothing");
        fs::write(
            dir.path().join("half.png"),
            include_bytes!("../../../conformance/clips/half.png"),
        )
        .unwrap();
        // x = 225 is outside the 144px shot and beyond the 64px mesh margin.
        // A filter on either side of the reference casts a shadow at x = 81.
        let shadow =
            r##"<filter><drop-shadow dx="-72" dy="0" sigma="0" color="#FF0000FF"/></filter>"##;
        for (outer, inner) in [(shadow, ""), ("", shadow)] {
            let child = format!(
                r#"<scene width="128" height="8"><group>{inner}
                <mesh href="half.png" x="112.5" points="0,0 1,0 1,8 0,8" triangles="0 1 2 0 2 3"/>
            </group></scene>"#
            );
            let parent = format!(
                r#"<scene width="144" height="16" frame-rate="24">
                <sequence href="child.nothing" begin="0f" dur="1f" source-start="0s"
                          scale-x="2" scale-y="2">{outer}</sequence>
            </scene>"#
            );
            fs::write(dir.path().join("child.nothing"), child).unwrap();
            fs::write(&path, parent).unwrap();
            for png in [false, true] {
                let frame = render_frame(&path, "0", png);
                assert_eq!(
                    [80, 81, 82, 83].map(|x| frame.pixel(x, 8).unwrap().alpha()),
                    [0, 255, 255, 0]
                );
            }
        }
    }

    #[test]
    fn plane_measurement_includes_distant_meshes_in_placed_artwork() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("plane.nothing");
        fs::write(
            dir.path().join("half.png"),
            include_bytes!("../../../conformance/clips/half.png"),
        )
        .unwrap();
        let art = r#"<scene width="1024" height="100">
            <mesh href="half.png" x="500" y="40" points="0,0 20,0 20,20 0,20" triangles="0 1 2 0 2 3"/>
        </scene>"#;
        let scene = r#"<scene width="200" height="100" frame-rate="24" camera="shot" meters-per-unit="0.001">
            <camera id="shot" projection="perspective" position-x="100" position-y="50" position-z="1000"
                    focal-length-mm="50" sensor-width-mm="36" f-stop="0" focus-distance="1000"/>
            <plane>
              <sequence href="art.nothing" begin="0f" dur="1f" source-start="0s" translate-x="-410"/>
            </plane>
        </scene>"#;
        fs::write(dir.path().join("art.nothing"), art).unwrap();
        fs::write(&path, scene).unwrap();
        let frame = render_frame(&path, "0", true);
        assert_eq!(frame.pixel(99, 50).unwrap().alpha(), 255);
    }

    #[test]
    fn a_placed_scene_clips_before_its_parent_filters() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("child.nothing"),
            r##"<scene width="32" height="32">
              <shape><rect width="32" height="32" anchor-u="0" anchor-v="0" offset-x="16"/>
                <fill><paint><solid color="#FF0000FF"/></paint></fill></shape>
            </scene>"##,
        )
        .unwrap();
        let path = dir.path().join("parent.nothing");
        // The half beyond the source viewport must neither show in a wider
        // parent nor cast a shadow back into an equally wide parent.
        let shadow =
            r##"<filter><drop-shadow dx="-32" dy="0" sigma="0" color="#FF0000FF"/></filter>"##;
        for (width, filter, outside) in [(64, "", 40), (32, shadow, 8)] {
            fs::write(
                &path,
                format!(r#"<scene width="{width}" height="32" frame-rate="24">
                  <group>{filter}<sequence href="child.nothing" begin="0f" dur="1f" source-start="0s"/></group>
                </scene>"#),
            )
            .unwrap();
            let svg = preview(
                &path,
                Address::Frame("0"),
                None,
                &Fonts::default(),
                None,
                Options {
                    png: true,
                    ..Default::default()
                },
            )
            .unwrap();
            let frame = Pixmap::decode_png(&raster(&svg).unwrap()).unwrap();
            assert_eq!(frame.pixel(24, 16).unwrap().alpha(), 255);
            assert_eq!(frame.pixel(outside, 16).unwrap().alpha(), 0);
        }
    }

    #[test]
    fn a_cropped_reference_keeps_the_rotated_multiply_result() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("child.nothing"),
            r##"<scene width="64" height="80">
              <shape><rect anchor-u="0" anchor-v="0" width="64" height="80"/>
                <fill><paint><solid color="#FF0000FF"/></paint></fill></shape>
              <group rotate="30" pivot-x="32" pivot-y="40">
                <shape order="1" blend-mode="multiply">
                  <rect width="50" height="50" offset-x="32" offset-y="40"/>
                  <fill><paint><solid color="#0000FFFF"/></paint></fill></shape>
              </group>
            </scene>"##,
        )
        .unwrap();
        let path = dir.path().join("parent.nothing");
        fs::write(
            &path,
            r##"<scene width="64" height="24" frame-rate="24" background="#FFFFFFFF">
              <group><sequence href="child.nothing" begin="0f" dur="1f"
                source-start="0s" translate-y="-28"/></group>
            </scene>"##,
        )
        .unwrap();
        for png in [false, true] {
            let svg = preview(
                &path,
                Address::Frame("0"),
                None,
                &Fonts::default(),
                None,
                Options {
                    png,
                    ..Default::default()
                },
            )
            .unwrap();
            let frame = Pixmap::decode_png(&raster(&svg).unwrap()).unwrap();
            // Blue multiplied over red at the center of the child should be black.
            let p = frame.pixel(32, 12).unwrap();
            assert_eq!([p.red(), p.green(), p.blue(), p.alpha()], [0, 0, 0, 255]);
        }
    }

    #[test]
    fn clips_include_locators_on_both_branches_even_before_the_source_paints() {
        let frame = frame_zero(
            r##"<shape u="0.25"><rect width="90" height="20" anchor-u="0" anchor-v="0"/>
                 <fill><paint><solid color="#0000FFFF"/></paint></fill><clip by="m"/></shape>
               <group u="0.5"><mesh id="m" opacity="0" href="half.png"
                 points="0,0 20,0 20,20 0,20" triangles="0 1 2 0 2 3"/></group>"##,
        );
        let red = |x| frame.pixel(x, 10).unwrap().red();
        assert_eq!([red(35), red(65), red(75), red(95)], [255, 0, 127, 255]);
    }

    #[test]
    fn a_shifted_mesh_uses_the_placement_and_host_at_parent_time() {
        // At frame 0 the host is 80 wide and the sequence sits at 0. The
        // mesh's group is at 40, plus 20 from the group's own frame 1.
        let frame = frame_zero(
            r#"<shape><rect width="80" height="20" anchor-u="0" anchor-v="0">
                 <animate attributeName="width">
                   <key frame="0" value="80" ease="linear"/><key frame="2" value="960"/>
                 </animate></rect>
               <sequence begin="0s" dur="3s" source-start="1s">
                 <animate attributeName="translate-x">
                   <key frame="0" value="0" ease="linear"/><key frame="2" value="440"/>
                 </animate>
                 <warp width="120" height="20" columns="1" rows="1">
                   <group u="0.5">
                     <animate attributeName="translate-x">
                       <key frame="0" value="0" ease="linear"/><key frame="2" value="40"/>
                     </animate>
                     <mesh href="half.png" points="0,0 20,0 20,20 0,20" triangles="0 1 2 0 2 3"/>
                   </group>
                 </warp>
               </sequence></shape>"#,
        );
        let green = |x| frame.pixel(x, 10).unwrap().green();
        assert_eq!([green(45), green(65), green(75)], [255, 0, 127]);
    }
}
