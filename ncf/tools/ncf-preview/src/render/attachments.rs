//! Resolve a drawable's local attachment frame against its already-sampled host.
use super::{Context, tag};
use crate::graphics::attachment::Host;
use crate::xml::UnqualifiedAttributes;
use kurbo::Point;
use roxmltree::Node;

pub(crate) fn drawable(node: Node) -> bool {
    node.is_element() && matches!(tag(node), "shape" | "group" | "sequence" | "mesh" | "warp")
}

fn keys(node: Node, name: &str) -> bool {
    node.children().any(|c| {
        c.has_tag_name("animate") && c.unqualified_attribute("attributeName") == Some(name)
    })
}

fn authored(node: Node, name: &str) -> bool {
    node.has_unqualified_attribute(name) || keys(node, name)
}

pub(crate) fn takes_locator(node: Node) -> bool {
    ["u", "v", "along", "vertex", "orient"]
        .into_iter()
        .any(|name| authored(node, name))
}

/// A shape owns its children's host. Groups, inline sequences and masks pass it through.
pub(super) fn needs_host(node: Node) -> bool {
    let mut pending = vec![node];
    while let Some(parent) = pending.pop() {
        for child in parent.children().filter(Node::is_element) {
            if drawable(child) && takes_locator(child) {
                return true;
            }
            if matches!(tag(child), "group" | "sequence" | "mask" | "warp") {
                pending.push(child);
            }
        }
    }
    false
}

/// Positional addresses count only direct drawables. Geometry and paint edits preserve them.
pub(super) fn address(node: Node) -> String {
    let mut parts = Vec::new();
    for child in node.ancestors().filter(|n| drawable(*n)) {
        let parent = child.parent_element().unwrap();
        let index = || {
            child
                .prev_siblings()
                .skip(1)
                .filter(|n| drawable(*n))
                .count()
        };
        parts.push(match tag(parent) {
            "mask" => "mask".to_owned(),
            "boolean" => format!("operand{}", index()),
            _ => index().to_string(),
        });
    }
    parts.reverse();
    parts.join("/")
}

pub(super) struct Frame {
    pub point: Point,
    degrees: f64,
}
impl Frame {
    fn origin() -> Self {
        Self {
            point: Point::ORIGIN,
            degrees: 0.0,
        }
    }

    pub(super) fn apply(&self, own: String) -> String {
        if self.point == Point::ORIGIN && self.degrees == 0.0 {
            own
        } else {
            format!(
                "translate({} {}) rotate({}) {own}",
                self.point.x, self.point.y, self.degrees
            )
        }
    }
}

impl Context<'_> {
    fn locator_number(&mut self, node: Node, name: &str) -> Result<Option<f64>, String> {
        let Some(raw) = node.unqualified_attribute(name) else {
            if keys(node, name) {
                self.report(node, &format!("{name} is keyed and has no base"))?;
            }
            return Ok(None);
        };
        match self
            .sample
            .locator_number(node, name, raw)
            .map_err(|e| self.error(node, &e))?
        {
            Ok(value) => Ok(Some(value)),
            Err(message) => {
                self.report(node, &message)?;
                Ok(None)
            }
        }
    }

    pub(super) fn locate(&mut self, node: Node, host: &Host) -> Result<Frame, String> {
        if !takes_locator(node) {
            return Ok(Frame::origin());
        }
        let orient = self.string(node, "orient", "none")?;
        let auto = match orient.as_str() {
            "auto" => true,
            "none" => false,
            other => {
                self.report(node, &format!(r#"orient="{other}" is not a value"#))?;
                false
            }
        };
        let mut kinds = Vec::new();
        if authored(node, "vertex") {
            kinds.push("vertex");
        }
        if authored(node, "along") {
            kinds.push("along");
        }
        if authored(node, "u") || authored(node, "v") {
            kinds.push("u and v");
        }
        if kinds.len() > 1 {
            self.report(
                node,
                &format!(
                    "{} are different locators; none is used",
                    kinds.join(" and ")
                ),
            )?;
            return Ok(Frame::origin());
        }
        let kind = kinds.first().copied();
        if auto && !matches!(kind, Some("along" | "vertex")) {
            self.report(node, "orient needs along or vertex")?;
        }
        let Some(kind) = kind else {
            return Ok(Frame::origin());
        };
        let located = match kind {
            "u and v" => {
                let u = self.locator_number(node, "u")?;
                let v = self.locator_number(node, "v")?;
                host.uv(u, v)
            }
            _ => {
                let Some(value) = self.locator_number(node, kind)? else {
                    return Ok(Frame::origin());
                };
                let located = if kind == "vertex" {
                    host.vertex(value)
                } else {
                    host.along(value)
                };
                // A blended locator that leaves the open contour refuses this sample.
                if located.as_ref().is_ok_and(|p| p.clamped)
                    && let Some(target) = crate::sample::morph::first_target(node, kind)
                {
                    let message = format!(
                        "{kind} reaches {value} at {}; {kind} is outside the open contour",
                        crate::sample::morph::INSTANT
                    );
                    return Err(self.error(node, &crate::sample::morph::refusal(target, &message)));
                }
                located
            }
        };
        match located {
            Ok(p) => {
                if p.clamped {
                    self.report(
                        node,
                        &format!("{kind} is outside the open contour; the nearest end is used"),
                    )?;
                }
                Ok(Frame {
                    point: p.point,
                    degrees: if auto { p.degrees } else { 0.0 },
                })
            }
            Err(e) => {
                self.report(node, e)?;
                Ok(Frame::origin())
            }
        }
    }
}
