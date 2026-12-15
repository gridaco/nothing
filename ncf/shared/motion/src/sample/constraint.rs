//! One-way constraints. Only drawing helpers can receive a solve.
//! Reads see the final target, including IK and secondary motion.
use super::morph::{character_data, is, refusal};
use super::{Result, Sample, corrective, ik};
use crate::skin::{locator, on_timeline};
use crate::{UnqualifiedAttributes, tag};
use kurbo::{Point, Vec2};
use roxmltree::{Node, NodeId};

enum Kind {
    Follow { x: bool, y: bool },
    Aim,
}

pub(crate) struct Binding {
    reader: NodeId,
    target: NodeId,
    kind: Kind,
}

fn constraint(node: Node) -> bool {
    is(node, "follow") || is(node, "aim")
}

impl Binding {
    pub(crate) fn checked(node: Node) -> Result<Self> {
        let owner = node
            .parent_element()
            .filter(|g| is(*g, "group"))
            .ok_or("a constraint must be a direct child of a group")?;
        if owner.children().filter(|n| constraint(*n)).count() != 1 {
            return Err("a group can receive only one constraint".into());
        }
        if node
            .attributes()
            .filter(|a| a.namespace().is_none())
            .any(|a| {
                !(matches!(a.name(), "target" | "mix") || is(node, "follow") && a.name() == "axis")
            })
        {
            return Err(format!("unexpected attribute on <{}>", tag(node)));
        }
        if character_data(node)
            || node.children().filter(Node::is_element).any(|n| {
                !is(n, "animate") || n.unqualified_attribute("attributeName") != Some("mix")
            })
        {
            return Err("a constraint holds only tracks on mix".into());
        }
        for value in node
            .descendants()
            .filter(|n| is(*n, "key"))
            .filter_map(|k| k.unqualified_attribute("value"))
            .chain(node.unqualified_attribute("mix"))
        {
            ik::mix_value(value)?;
        }
        let kind = if is(node, "aim") {
            Kind::Aim
        } else {
            match node.unqualified_attribute("axis").unwrap_or("xy") {
                "x" => Kind::Follow { x: true, y: false },
                "y" => Kind::Follow { x: false, y: true },
                "xy" => Kind::Follow { x: true, y: true },
                _ => return Err("follow axis must be x, y or xy".into()),
            }
        };
        let id = node
            .unqualified_attribute("target")
            .ok_or("missing constraint target")?;
        let target = corrective::named_group(node, id, "a constraint")?;
        if locator(owner).is_some()
            || [target, owner].into_iter().any(|group| {
                group
                    .ancestors()
                    .any(|n| is(n, "warp") || is(n, "plane") || is(n, "shape"))
            })
        {
            return Err("constraints need ordinary 2D groups without locators or warps".into());
        }
        // Both maps must be independent of all constraint results. This also
        // excludes a target within the receiver, even through anonymous parents.
        if on_timeline(target)
            .chain(on_timeline(owner).skip(1))
            .any(|group| group.children().any(constraint))
        {
            return Err("a constraint cannot depend on a constrained group".into());
        }
        corrective::check_target(owner, "rotate")
            .map_err(|_| "a constraint cannot move a group read by IK, a spring or a drive")?;
        Ok(Self {
            reader: node.id(),
            target: target.id(),
            kind,
        })
    }

    pub(super) fn affects(&self, name: &str) -> bool {
        match self.kind {
            Kind::Follow { .. } => matches!(name, "translate-x" | "translate-y"),
            Kind::Aim => name == "rotate",
        }
    }
}

impl Sample {
    pub(super) fn constrained(
        &self,
        owner: Node,
        binding: &Binding,
        name: &str,
        keyed: f64,
    ) -> Result<f64> {
        let node = owner.document().get_node(binding.reader).unwrap();
        let target = owner.document().get_node(binding.target).unwrap();
        let mix = self.keyed_scalar(node, "mix", Some(1.0))?.clamp(0.0, 1.0);
        if mix == 0.0 {
            return Ok(keyed);
        }
        let parent = self.map_out(on_timeline(owner).skip(1))?;
        if parent.singular() {
            return Err(refusal(node, "constraint parent transform is singular"));
        }
        let pivot = |group| -> Result<Point> {
            Ok(Point::new(
                self.keyed_scalar(group, "pivot-x", Some(0.0))?,
                self.keyed_scalar(group, "pivot-y", Some(0.0))?,
            ))
        };
        let goal = self.map_out(on_timeline(target))?.matrix * pivot(target)?;
        let here = pivot(owner)?
            + Vec2::new(
                self.keyed_scalar(owner, "translate-x", Some(0.0))?,
                self.keyed_scalar(owner, "translate-y", Some(0.0))?,
            );
        let inverse = parent.matrix.inverse();
        let delta = match binding.kind {
            Kind::Follow { x, y } => {
                let mut displacement = goal - parent.matrix * here;
                if !x {
                    displacement.x = 0.0;
                }
                if !y {
                    displacement.y = 0.0;
                }
                // Vectors transform with the inverse linear part only.
                let [a, b, c, d, _, _] = inverse.as_coeffs();
                if name == "translate-x" {
                    a * displacement.x + c * displacement.y
                } else {
                    b * displacement.x + d * displacement.y
                }
            }
            Kind::Aim => {
                let v = inverse * goal - here;
                let scale = self.keyed_scalar(owner, "scale-x", Some(1.0))?;
                if scale == 0.0 {
                    return Err(refusal(node, "aim needs a nonzero scale-x"));
                }
                if v.hypot() <= 1e-10 {
                    return Ok(keyed);
                }
                let angle = v.y.atan2(v.x).to_degrees() + if scale < 0.0 { 180.0 } else { 0.0 };
                corrective::wrap(angle - keyed)
            }
        };
        let value = keyed + mix * delta;
        if !value.is_finite() {
            return Err(refusal(node, "non-finite constraint result"));
        }
        Ok(value)
    }
}
