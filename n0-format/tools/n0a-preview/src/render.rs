use crate::{
    graphics, positive,
    sample::{self, Sample, Time},
    schema,
    text::Fonts,
};
use num_traits::Zero;
use roxmltree::{Document, Node};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub(crate) mod filters;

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
    destination: Option<PathBuf>,
}

pub(crate) struct Context<'a> {
    path: &'a Path,
    pub(super) sample: Sample,
    viewport: (f64, f64),
    pub(crate) fonts: &'a Fonts,
    output: &'a mut Output,
}

impl Context<'_> {
    pub(crate) fn error(&self, node: Node, message: &str) -> String {
        format!("{}: {message}", location(self.path, node))
    }
    pub(crate) fn read_image(&self, image: Node) -> Result<(&'static str, Vec<u8>), String> {
        let href = image.attribute("href").unwrap(); // Required by the schema.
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
        let mut picture = String::new();
        if color[3] > 0.0 {
            let (w, h) = self.viewport;
            picture = format!(
                r#"<rect width="{w}" height="{h}" fill="{}" fill-opacity="{}"/>"#,
                graphics::color_css(color),
                color[3]
            );
        }
        picture.push_str(&self.children(root)?);
        Ok(picture)
    }

    fn children(&mut self, node: Node) -> Result<String, String> {
        let mut result = String::new();
        for child in node.children().filter(Node::is_element) {
            if matches!(tag(child), "shape" | "group" | "sequence") {
                result.push_str(&self.drawable(child)?);
            }
        }
        Ok(result)
    }
    pub(crate) fn drawable(&mut self, node: Node) -> Result<String, String> {
        let mut body = match tag(node) {
            "group" => self.children(node)?,
            "shape" => graphics::shape(self, node)?,
            "sequence" => match self.sequence(node)? {
                Some(picture) => picture,
                None => return Ok(String::new()),
            },
            _ => return Err(self.error(node, "expected drawable")),
        };
        if let Some(filter) = node.children().find(|n| n.has_tag_name("filter")) {
            body = filters::render(self, filter, body)?;
        }
        if let Some(mask) = node.children().find(|n| n.has_tag_name("mask")) {
            body = graphics::mask(self, mask, &body)?;
        }
        let transform = self.transform(node)?;
        let opacity = self.scalar(node, "opacity", 1.)?;
        if !(0.0..=1.0).contains(&opacity) {
            return Err(self.error(node, "opacity outside [0,1]"));
        }
        Ok(format!(
            r#"<g transform="{transform}" opacity="{opacity}">{body}</g>"#
        ))
    }
    fn sequence(&mut self, node: Node) -> Result<Option<String>, String> {
        let clock = |name| {
            sample::seconds(node.attribute(name).unwrap_or(""))
                .map_err(|e| self.error(node, &format!("{name}: {e}")))
        };
        let begin = clock("begin")?;
        let dur = clock("dur")?;
        let start = clock("source-start")?;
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
        let source_time = start + (t - begin);
        if let Some(href) = node.attribute("href") {
            let relative = Path::new(href);
            if relative.is_absolute()
                || href.contains(':')
                || relative.extension().and_then(|s| s.to_str()) != Some("n0a")
            {
                return Err(self.error(node, "preview accepts local relative .n0a references only"));
            }
            let path = self.path.parent().unwrap_or(Path::new(".")).join(relative);
            let inner = render_file(
                &path,
                Address::Time(source_time),
                Some(self.viewport),
                self.fonts,
                self.output,
            )
            .map_err(|e| self.error(node, &format!("source {href:?}: {e}")))?;
            return Ok(Some(inner));
        }
        let parent_time = self.sample.time.replace(source_time);
        let body = self.children(node);
        self.sample.time = parent_time;
        body.map(Some)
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
    let dims = match (root.attribute("width"), root.attribute("height")) {
        (Some(w), Some(h)) => positive(w).and_then(|w| Ok((w, positive(h)?))),
        (None, None) => {
            viewport.ok_or("scene needs a caller viewport (--viewport WIDTHxHEIGHT)".to_string())
        }
        _ => Err("width and height must be supplied together".to_string()),
    }
    .map_err(|e| format!("{}: {e}", location(path, root)))?;
    let rate = root
        .attribute("frame-rate")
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
    output.sources.push(canonical);
    let body = Context {
        path,
        sample: Sample { time, rate },
        viewport: dims,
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
) -> Result<String, String> {
    let mut output = Output {
        destination,
        ..Output::default()
    };
    render_file(path, address, viewport, fonts, &mut output)
}
