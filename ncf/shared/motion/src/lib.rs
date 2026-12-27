//! Document-local sampling and rig validation for NCF readers.
//!
//! The caller parses XML and validates the host vocabulary. [Sample::new] checks
//! the rig, binds it in authored rest space, and samples it at an exact time.
//! Use [Sample::at] to seek or enter a nested timeline. A sample and its clones
//! must read the same source and host inputs, since bindings and step caches use
//! document-local node IDs. Create a new sample when either changes.
//!
//! This crate owns no I/O, graphics backend, document stack or global cache.
#[path = "../../path_data.rs"]
mod path_data;
#[path = "../../xml.rs"]
mod xml;

pub mod painted;
mod sample;
mod skin;

use roxmltree::{Document, Node};
use sample::{ik, morph, parameter};
use std::rc::Rc;

pub use path_data::svgtypes_input;
pub use sample::action::{Action, Layers};
pub use sample::{Sample, Time, frame_time, morph::first_target, pose::posed, rate, seconds};
pub use skin::timeline;
pub use xml::UnqualifiedAttributes;

const VOCABULARY: &str = include_str!("../../../spec/vocabulary.tsv");

fn tag<'i>(node: Node<'_, 'i>) -> &'i str {
    node.tag_name().name()
}

fn rig_element(name: &str) -> bool {
    matches!(
        name,
        "morph"
            | "follow"
            | "aim"
            | "action"
            | "play"
            | "morph-target"
            | "skin"
            | "drive"
            | "combine"
            | "ik"
            | "spring"
            | "mesh"
            | "warp"
            | "pose"
            | "clip"
            | "input"
    )
}

/// Only syntax that could not have been host metadata in an older scene
/// activates rig semantics. In particular a static `order` alone is opaque.
/// Readers with custom host subtrees should call this on scene nodes only.
pub fn rig_syntax(node: Node) -> bool {
    node.is_element()
        && node.tag_name().namespace().is_none()
        && match tag(node) {
            "group" => node.has_unqualified_attribute("id"),
            "animate" => node.unqualified_attribute("attributeName") == Some("order"),
            name => rig_element(name),
        }
}

/// Inline sequences share their document's vocabulary. Each placed source
/// makes this choice independently.
pub fn uses_rig(doc: &Document) -> bool {
    doc.descendants().any(rig_syntax)
}

/// Names introduced by performances and shaders are reserved only on their
/// declared owners. Even existing rigs may carry them as opaque host metadata
/// elsewhere. On an animation, `action` also needs a scene action declaration.
pub fn owner_scoped_attribute(name: &str) -> bool {
    matches!(
        name,
        "inputs" | "rate" | "fade-in" | "fade-out" | "axis" | "action" | "name"
    )
}

/// Attribute names newly reserved by the rig chapters. Readers accept these
/// as opaque host fields if the document has no rig syntax. Existing names
/// such as `id`, `points` and `opacity` still require their ordinary owners.
pub fn rig_attribute(name: &str) -> bool {
    matches!(
        name,
        "angle"
            | "at"
            | "bend"
            | "bones"
            | "by"
            | "columns"
            | "damping"
            | "fade"
            | "frequency"
            | "from"
            | "invert"
            | "max"
            | "min"
            | "mix"
            | "morph"
            | "morphs"
            | "order"
            | "parts"
            | "reach"
            | "resets"
            | "rows"
            | "scale"
            | "target"
            | "tip-x"
            | "tip-y"
            | "to"
            | "triangles"
            | "weight"
            | "weight-at"
            | "weights"
    )
}

/// A drawable starts a sequence's own timeline. A mask on the placement does not.
pub fn drawable(node: Node) -> bool {
    node.is_element() && matches!(tag(node), "shape" | "group" | "sequence" | "mesh" | "warp")
}

/// Consult the source inventory only when diagnosing a refused morph target.
fn has_property(owner: &str, name: &str) -> bool {
    VOCABULARY.lines().skip(1).any(|row| {
        let mut fields = row.split('\t');
        matches!(fields.next(), Some("attribute" | "property"))
            && fields
                .next()
                .is_some_and(|owners| owners.split_whitespace().any(|s| s == owner))
            && fields
                .next()
                .is_some_and(|names| names.split_whitespace().any(|s| s == name))
    })
}

fn located(node: Node, message: String) -> String {
    if message.starts_with(morph::LOCATED) {
        message
    } else {
        morph::refusal(node, &message)
    }
}

/// Format a sampling failure without a path. Rig failures can originate at
/// a declaration or target other than the property the caller sampled.
pub fn diagnostic(node: Node, message: &str, instant: &str) -> String {
    if let Some(located) = message.strip_prefix(morph::LOCATED) {
        return located.replace(morph::INSTANT, instant);
    }
    let pos = node.document().text_pos_at(node.range().start);
    format!("{}:{}: <{}>: {message}", pos.row, pos.col, tag(node))
}

/// Check the document's rig, including Base IK and skin bindings.
/// The caller still checks general element ownership and painted geometry.
pub fn validate(doc: &Document) -> Result<(), String> {
    Sample::new(doc, None, &[]).map(drop)
}

impl Sample {
    fn base(rate: Option<Time>) -> Self {
        Self {
            time: None,
            rate,
            springs: Default::default(),
            skins: Default::default(),
        }
    }

    /// Check a document and sample it at `time` (`None` selects Base).
    /// Host assignments are `ID=VALUE` or `ID=VALUE@TIME,VALUE@TIME,…`.
    pub fn new(doc: &Document, time: Option<Time>, sets: &[String]) -> Result<Self, String> {
        let mut sample = Self::prepare(doc, sets, true, |_| Ok(()), Err)?;
        sample.time = time;
        Ok(sample)
    }

    /// Seek on the same source, sharing the checked rig, host inputs, schedules
    /// and cached spring and pose steps. Seeking backwards is deterministic.
    pub fn at(&self, time: Option<Time>) -> Self {
        Self {
            time,
            ..self.clone()
        }
    }

    /// Prepare Base while checking a reader's schema in document order.
    /// Morph targets take their parent's properties and are checked here.
    /// A nested source ignores host assignments that do not name its parameters.
    /// A best-effort reader can report and recover from a refused skin or ID.
    pub fn prepare(
        doc: &Document,
        sets: &[String],
        root_document: bool,
        mut check_element: impl FnMut(Node) -> Result<(), String>,
        mut refuse_skin: impl FnMut(String) -> Result<(), String>,
    ) -> Result<Self, String> {
        let root = doc.root_element();
        let error = |node, message: String| diagnostic(node, &message, "Base");
        if !root.has_tag_name("scene") || root.tag_name().namespace().is_some() {
            return Err(error(root, "expected <scene> root".into()));
        }
        let mut memo = sample::memo::Memo::default();
        for node in doc.descendants() {
            if node.is_pi() {
                return Err(error(
                    node,
                    "processing instructions are unsupported".into(),
                ));
            }
            if !node.is_element() {
                continue;
            }
            if Self::check_performance(node).map_err(|e| error(node, e))? {
                continue;
            }
            morph::check(node).map_err(|(at, message)| error(at, message))?;
            memo.record(node);
            if node.tag_name().namespace().is_none() {
                match tag(node) {
                    "follow" | "aim" => {
                        let binding = sample::constraint::Binding::checked(node)
                            .map_err(|e| error(node, e))?;
                        memo.constraints
                            .insert(node.parent_element().unwrap().id(), binding);
                        continue;
                    }
                    "action" | "play" => {
                        sample::action::check_declaration(node).map_err(|e| error(node, e))?;
                        continue;
                    }
                    "skin" => skin::check_placement(node).map_err(|e| error(node, e))?,
                    "morph-target" => continue,
                    _ => {}
                }
            }
            check_element(node).map_err(|e| error(node, e))?;
        }
        let rate = root
            .unqualified_attribute("frame-rate")
            .map(rate)
            .transpose()
            .map_err(|e| error(root, e))?;
        let mut base = Self::base(rate);
        memo.actions = sample::action::prepare(doc, &base, if root_document { &[] } else { sets })?;
        // Chain turns at Base depend only on authored values. Reuse them
        // for every dependent chain, rest binding and subsequent Base read.
        base.springs.memo = Some(Rc::new(memo));
        ik::check_base(doc, &base).map_err(|(at, message)| error(at, message))?;
        let inputs = parameter::host_values(doc, sets, base.rate.clone(), root_document)
            .map_err(|e| error(root, e))?;
        base.skins = Rc::new(skin::check(&base, root, |node, message| {
            refuse_skin(diagnostic(node, message, "Base"))
        })?);
        base.springs.inputs = Rc::new(inputs);
        Ok(base)
    }
}

#[cfg(test)]
mod profile_tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn attribute_reservations_match_their_vocabulary_owners() {
        let mut ordinary = BTreeSet::new();
        let mut before_performances = BTreeSet::new();
        let mut all = BTreeSet::new();
        for row in VOCABULARY.lines().skip(1) {
            let mut fields = row.split('\t');
            if fields.next() != Some("attribute") {
                continue;
            }
            let owners = fields.next().unwrap();
            for name in fields.next().unwrap().split_ascii_whitespace() {
                all.insert(name);
                if owners.split_ascii_whitespace().any(|owner| {
                    !matches!(
                        owner,
                        "action" | "play" | "performance" | "follow" | "aim" | "shader" | "param"
                    ) && (owner, name) != ("animate", "action")
                }) {
                    before_performances.insert(name);
                }
                if name != "order" && !owners.split_ascii_whitespace().all(rig_element) {
                    ordinary.insert(name);
                }
            }
        }
        for name in all {
            let scoped = !before_performances.contains(name);
            assert_eq!(owner_scoped_attribute(name), scoped, "{name}");
            assert_eq!(
                rig_attribute(name),
                !scoped && !ordinary.contains(name),
                "{name}"
            );
        }
    }

    #[test]
    fn only_unqualified_rig_syntax_activates_the_document() {
        for (content, expected) in [
            ("<shape order='12'/>", false),
            ("<group h:id='a'><h:morph/></group>", false),
            ("<animate h:attributeName='order'/>", false),
            ("<group id='layers'/>", true),
            ("<animate attributeName='order'/>", true),
            ("<sequence><group><morph id='a'/></group></sequence>", true),
        ] {
            let src = format!("<scene xmlns:h='urn:host'>{content}</scene>");
            let doc = Document::parse(&src).unwrap();
            assert_eq!(uses_rig(&doc), expected, "{content}");
        }
    }
}
