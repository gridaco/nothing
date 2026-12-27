//! Authored NCF source and its byte-local edit boundary.
mod animation;
mod author;
#[path = "../../../ncf/shared/curve.rs"]
pub mod curve;
#[path = "../../../ncf/shared/path_data.rs"]
mod path_data;
#[path = "../../../ncf/shared/perspective.rs"]
pub mod perspective;
pub mod rig;
mod sample;
#[path = "../../../ncf/shared/shader.rs"]
pub mod shader;
mod time;
mod validation;
pub use ncf_motion as motion;
pub use validation::is_core_attribute;

use self::source::{attributes, escaped, spliced};

mod source;
#[path = "../../../ncf/shared/xml.rs"]
mod xml;
use anyhow::{Context, Result, anyhow, bail, ensure};
use roxmltree::{Document, Node};
use std::fmt;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;
pub use xml::UnqualifiedAttributes;
use yoke::{Yoke, Yokeable};

pub use animation::{ScalarAnimationEdit, ScalarKeyframe, scalar_keyframes};
pub use author::{checkerboard, image_scene, image_scene_at_center, movie_scene};
pub use sample::{CameraView, Sample, SequenceGain, Tracks};
pub use time::{
    ExactTime, FrameRate, Placement, frame_time, frames_covering, placement, rate_parts,
    scene_rate, seconds,
};

#[derive(Yokeable)]
struct Tree<'a>(Document<'a>);

/// The source file owns artwork, keys and internal placements. Keep its text
/// intact even if a renderer cannot evaluate all its authored constructs.
#[derive(Clone)]
pub struct NcfDocument {
    path: PathBuf,
    /// The source with its elements. Neither changes, so one reading serves
    /// every question, and copies share it.
    read: Arc<Yoke<Tree<'static>, String>>,
}

impl fmt::Debug for NcfDocument {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NcfDocument")
            .field("path", &self.path)
            .field("source", &self.source())
            .finish()
    }
}

impl NcfDocument {
    pub fn open(path: &Path) -> Result<Self> {
        let source = std::fs::read_to_string(path)
            .with_context(|| format!("read UTF-8 NCF scene {}", path.display()))?;
        Self::parse(path, source)
    }

    pub fn parse(path: impl Into<PathBuf>, source: String) -> Result<Self> {
        let path = path.into();
        let read = Yoke::try_attach_to_cart(source, |source| Document::parse(source).map(Tree))
            .with_context(|| format!("parse NCF scene {}", path.display()))?;
        let document = Self {
            path,
            read: Arc::new(read),
        };
        validate_declaration(document.source())
            .with_context(|| format!("{}:1:1 XML declaration", document.path.display()))?;
        let root = document.xml().root_element();
        ensure!(
            root.has_tag_name("scene"),
            "{}: expected an unnamespaced <scene> root",
            location(&document.path, root)
        );
        Ok(document)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn source(&self) -> &str {
        self.read.backing_cart()
    }

    pub fn xml(&self) -> &Document<'_> {
        &self.read.get().0
    }

    /// Validate canonical vocabulary and ownership before requesting a sample.
    pub fn validate(&self) -> Result<()> {
        rig::validate(self).map(|_| ())
    }

    /// Validate the core around an explicitly recognized host extension.
    /// The host validates the direct child and its subtree before evaluating it.
    pub fn validate_with_root_extension(&self, namespace: &str, name: &str) -> Result<()> {
        validation::validate(self.xml(), self.path(), Some((namespace, name))).map(|_| ())
    }

    pub fn viewport(&self) -> Result<Option<[f64; 2]>> {
        let xml = self.xml();
        let root = xml.root_element();
        viewport(root).with_context(|| location(self.path(), root))
    }

    pub fn frame_rate(&self) -> Result<Option<FrameRate>> {
        let xml = self.xml();
        let root = xml.root_element();
        scene_rate(root).with_context(|| location(self.path(), root))
    }

    /// The latest exclusive end of a cut on the root clock. Descendant cuts
    /// within a placement do not extend that placement.
    pub fn duration(&self) -> Result<Option<ExactTime>> {
        let xml = self.xml();
        let root = xml.root_element();
        let rate = scene_rate(root).with_context(|| location(self.path(), root))?;
        let mut end = None;
        for node in root.descendants().filter(|node| {
            node.has_tag_name("sequence")
                && !node
                    .ancestors()
                    .skip(1)
                    .any(|parent| parent.has_tag_name("sequence") || parent.has_tag_name("mask"))
        }) {
            let cut = placement(node, rate.as_ref().context("cut needs a frame-rate")?)
                .with_context(|| location(self.path(), node))?;
            let cut_end = cut.begin + cut.duration;
            end = Some(end.map_or(cut_end.clone(), |old: ExactTime| old.max(cut_end)));
        }
        Ok(end)
    }

    /// Last animation boundary on the root clock. This can size an editor
    /// preview of animation without inventing an authored placement.
    pub fn animation_end(&self) -> Result<Option<ExactTime>> {
        let xml = self.xml();
        let root = xml.root_element();
        let rate = scene_rate(root).with_context(|| location(self.path(), root))?;
        let mut end = None;
        for track in root.descendants().filter(|node| {
            node.has_tag_name("animate")
                && !node
                    .ancestors()
                    .skip(2)
                    .any(|parent| parent.has_tag_name("sequence"))
        }) {
            let track_end = sample::track_extent(
                track,
                rate.as_ref().context("animation needs a frame-rate")?,
            )
            .with_context(|| location(self.path(), track))?;
            end = Some(end.map_or(track_end.clone(), |old: ExactTime| old.max(track_end)));
        }
        Ok(end)
    }

    pub fn resolve_reference(&self, href: &str) -> Result<PathBuf> {
        let reference = Path::new(href);
        ensure!(
            !href.is_empty() && !crate::begins_elsewhere(href) && !href.contains("://"),
            "{}: expected a relative source reference, got {href:?}",
            self.path.display()
        );
        Ok(self.path.parent().unwrap_or(Path::new("")).join(reference))
    }

    /// Set one or more unqualified attributes at an authored element address.
    /// Missing attributes are inserted; existing values retain their quotes.
    pub fn edit_attributes(&self, indexes: &[usize], values: &[(&str, &str)]) -> Result<Self> {
        self.patch_attributes(node_at(self.xml(), indexes)?, values)
    }

    /// Remove selected artwork elements while retaining the surrounding trivia.
    pub fn remove_elements(&self, addresses: &[Vec<usize>]) -> Result<Self> {
        let xml = self.xml();
        let mut ranges = Vec::with_capacity(addresses.len());
        for address in addresses {
            ensure!(!address.is_empty(), "the scene root cannot be removed");
            let node = node_at(xml, address)?;
            ensure!(
                matches!(node.tag_name().name(), "shape" | "group" | "sequence"),
                "{}: expected a drawable element",
                location(self.path(), node)
            );
            ranges.push(node.range());
        }
        ranges.sort_unstable_by_key(|range| (range.start, std::cmp::Reverse(range.end)));
        let mut source = self.source().to_owned();
        let mut outer = 0;
        ranges.retain(|range| {
            let keep = range.start >= outer;
            outer = outer.max(range.end);
            keep
        });
        for range in ranges.into_iter().rev() {
            source.replace_range(range, "");
        }
        Self::parse(self.path.clone(), source)
    }

    /// Byte offsets are valid only in the revision from which they were read.
    pub fn replace_attribute(&self, owner_byte: usize, name: &str, value: &str) -> Result<Self> {
        let xml = self.xml();
        let owner = xml
            .descendants()
            .find(|node| node.is_element() && node.range().start == owner_byte)
            .with_context(|| format!("{}: no element at byte {owner_byte}", self.path.display()))?;
        self.patch_attributes(owner, &[(name, value)])
    }

    fn patch_attributes(&self, owner: Node, values: &[(&str, &str)]) -> Result<Self> {
        let mut seen = std::collections::HashSet::new();
        let mut changes = Vec::new();
        for &(name, value) in values {
            let mut chars = name.chars();
            ensure!(
                chars
                    .next()
                    .is_some_and(|ch| ch.is_alphabetic() || ch == '_')
                    && chars.all(|ch| ch.is_alphanumeric() || matches!(ch, '_' | '-' | '.')),
                "expected an unqualified XML attribute name"
            );
            ensure!(seen.insert(name), "duplicate edit to {name:?}");
            if owner.has_tag_name("sequence")
                && matches!(name, "begin" | "dur" | "source-start")
                && let Some(previous) = owner.unqualified_attribute(name)
            {
                ensure!(
                    previous.as_bytes().last() == value.as_bytes().last(),
                    "keep the sequence attribute's authored time unit"
                );
            }
            if owner.unqualified_attribute(name) != Some(value) {
                changes.push((name, Some(value)));
            }
        }
        let edits = attributes(self.source().as_bytes(), owner, &changes)?;
        Self::parse(
            self.path.clone(),
            String::from_utf8(spliced(self.source().as_bytes(), edits))?,
        )
    }

    /// Replace one literal character-data node selected by its authored range.
    pub fn replace_text_range(&self, range: Range<usize>, value: &str) -> Result<Self> {
        let xml = self.xml();
        let text = xml
            .descendants()
            .find(|node| {
                node.is_text()
                    && node.parent_element().is_some_and(is_copy_owner)
                    && (node.range() == range || self.literal_range(*node) == range)
            })
            .context("no character data at the selected NCF source range")?;
        if self.literal_range(text) == range && text.text() == Some(value) {
            return Ok(self.clone());
        }
        if let Some(cdata) = self.source()[range.clone()]
            .strip_prefix("<![CDATA[")
            .and_then(|source| source.strip_suffix("]]>"))
            && !cdata.contains("]]>")
            && !value.contains('\r')
        {
            let encoded = value.replace("]]>", "]]]]><![CDATA[>");
            return self.replace_range(range.start + 9..range.end - 3, &encoded);
        }
        self.replace_range(range, &escaped(value, false))
    }

    fn literal_range(&self, text: Node) -> Range<usize> {
        // roxmltree combines adjacent literal content and CDATA into one text
        // node, retaining the first token's range. Recover the full source run
        // using the next token or the start of its owner's closing tag.
        let end = text.next_sibling().map_or_else(
            || {
                let owner = text.parent_element().unwrap().range();
                owner.start + self.source()[owner].rfind("</").unwrap()
            },
            |next| next.range().start,
        );
        text.range().start..end
    }

    /// Edit simple copy when there is one literal range. Mixed copy must
    /// target the specific range or key in its owning element.
    pub fn edit_copy(&self, indexes: &[usize], value: &str) -> Result<Self> {
        let xml = self.xml();
        let owner = node_at(xml, indexes)?;
        ensure!(is_copy_owner(owner), "copy belongs to <text> or <span>");
        ensure!(
            !owner.children().any(|node| node.has_tag_name("span")),
            "select the literal range or span to edit"
        );
        let mut text = owner.children().filter(Node::is_text);
        if let Some(node) = text.next() {
            ensure!(text.next().is_none(), "select the literal range to edit");
            return self.replace_text_range(self.literal_range(node), value);
        }
        if value.is_empty() {
            return Ok(self.clone());
        }
        let range = owner.range();
        let source = &self.source()[range.clone()];
        let value = escaped(value, false);
        if source.ends_with("/>") {
            return self.replace_range(
                range.end - 2..range.end,
                &format!(">{value}</{}>", owner.tag_name().name()),
            );
        }
        let close = range.start + source.rfind("</").context("missing closing tag")?;
        self.replace_range(close..close, &value)
    }

    fn replace_range(&self, range: Range<usize>, value: &str) -> Result<Self> {
        let mut source = self.source().to_owned();
        source.replace_range(range, value);
        Self::parse(self.path.clone(), source)
    }

    /// Change one internal cut time, preserving the unit authored on it.
    pub fn edit_placement_time(
        &self,
        indexes: &[usize],
        name: &str,
        value: &ExactTime,
    ) -> Result<Self> {
        let xml = self.xml();
        let owner = node_at(xml, indexes)?;
        ensure!(
            owner.has_tag_name("sequence") && matches!(name, "begin" | "dur" | "source-start"),
            "expected an NCF placement time attribute"
        );
        let rate = scene_rate(xml.root_element())?.context("cut needs a frame-rate")?;
        let old = owner
            .unqualified_attribute(name)
            .with_context(|| format!("missing {name}"))?;
        if time::placement_time(old, &rate)? == *value {
            return Ok(self.clone());
        }
        let authored = if old.ends_with('f') {
            let frames = value * &rate;
            ensure!(
                frames.is_integer(),
                "{name} must remain a whole number of frames"
            );
            format!("{}f", frames.to_integer())
        } else {
            format!("{value}s")
        };
        let result = self.patch_attributes(owner, &[(name, &authored)])?;
        let result_xml = result.xml();
        placement(node_at(result_xml, indexes)?, &rate)?;
        Ok(result)
    }
}

fn validate_declaration(source: &str) -> Result<()> {
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let Some(declaration) = source
        .strip_prefix("<?xml")
        .filter(|rest| rest.starts_with([' ', '\t', '\n', '\r']))
    else {
        return Ok(());
    };
    // The XML parser has already checked the declaration's token grammar.
    // Check the values it accepts without interpreting.
    let (mut attributes, _) = declaration
        .split_once("?>")
        .context("unclosed declaration")?;
    while !attributes.trim().is_empty() {
        let (name, raw) = attributes
            .split_once('=')
            .context("missing declaration value")?;
        let raw = raw.trim_start();
        let quote = raw.chars().next().context("missing declaration quote")?;
        let (value, rest) = raw[1..]
            .split_once(quote)
            .context("missing declaration closing quote")?;
        match name.trim() {
            "version" => ensure!(value == "1.0", "NCF requires XML 1.0, got {value:?}"),
            "encoding" => ensure!(
                value.eq_ignore_ascii_case("UTF-8"),
                "NCF requires UTF-8, got {value:?}"
            ),
            "standalone" => ensure!(
                matches!(value, "yes" | "no"),
                "invalid standalone value {value:?}"
            ),
            name => bail!("unexpected declaration attribute {name:?}"),
        }
        attributes = rest;
    }
    Ok(())
}

fn is_copy_owner(node: Node) -> bool {
    node.has_tag_name("text") || node.has_tag_name("span")
}

/// The root uses an empty address. Each index selects an element child,
/// including declarations such as geometry and attributes' animation tracks.
pub fn node_at<'a, 'input>(
    xml: &'a Document<'input>,
    indexes: &[usize],
) -> Result<Node<'a, 'input>> {
    let mut node = xml.root_element();
    for &index in indexes {
        node = node
            .children()
            .filter(Node::is_element)
            .nth(index)
            .with_context(|| {
                format!(
                    "no element child {index} under <{}>",
                    node.tag_name().name()
                )
            })?;
    }
    Ok(node)
}

pub fn location(path: &Path, node: Node) -> String {
    let pos = node.document().text_pos_at(node.range().start);
    format!(
        "{}:{}:{} <{}>",
        path.display(),
        pos.row,
        pos.col,
        node.tag_name().name()
    )
}

pub fn viewport(scene: Node) -> Result<Option<[f64; 2]>> {
    let dimensions = match (
        scene.unqualified_attribute("width"),
        scene.unqualified_attribute("height"),
    ) {
        (None, None) => return Ok(None),
        (Some(width), Some(height)) => [width, height],
        _ => bail!("scene width and height must be supplied together"),
    };
    let dimension = |value: &str| {
        finite(value)
            .ok()
            .filter(|value| *value > 0.0)
            .ok_or_else(|| anyhow!("expected a positive finite viewport dimension, got {value:?}"))
    };
    Ok(Some([dimension(dimensions[0])?, dimension(dimensions[1])?]))
}

pub fn finite(value: &str) -> Result<f64> {
    value
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite())
        .ok_or_else(|| anyhow!("expected a finite decimal, got {value:?}"))
}
