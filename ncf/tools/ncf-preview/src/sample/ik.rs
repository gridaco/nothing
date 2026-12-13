//! Inverse kinematics: an `ik` turns two bone groups so the end of the second reaches a target
//! group's pivot. [Inverse kinematics](../../../../spec/inverse-kinematics.md)
//!
//! The document is checked once, with the shape-key checks, and every chain is then solved at
//! Base, because the rest pose includes the solve. At a sample a chain bone's `rotate` is its
//! keyed value plus the chain's turn. The turn is solved on demand from the keyed pose: the
//! bones' own keyed `rotate`, and every other transform as sampled, which includes the solved
//! turns of the chains it depends on. The document refuses a chain that would read a later
//! chain's bones, so this reads exactly the earlier chains, as solving in document order does.
//! Drives read `rotate` through the same path, so they see the solved pose.
use super::corrective::{declaration, named_group, reader_timeline, wrap};
use super::morph::{INSTANT, Refusal, character_data, is, position, refusal, tag};
use super::{Result, Sample};
use crate::graphics::skin::{number, on_timeline};
use crate::xml::UnqualifiedAttributes;
use kurbo::{Affine, Point, Vec2};
use roxmltree::{Document, Node};

/// The IDs an ik's `bones` names, in order.
fn bones<'a>(ik: Node<'a, '_>) -> Vec<&'a str> {
    ik.unqualified_attribute("bones")
        .unwrap_or("")
        .split_ascii_whitespace()
        .collect()
}

/// The group that declares `id`, if a group does.
fn group<'a, 'i>(node: Node<'a, 'i>, id: &str) -> Option<Node<'a, 'i>> {
    declaration(node, id).filter(|n| is(*n, "group"))
}

/// Whether `node` is `bone` or one of its descendants.
fn inside(node: Node, bone: Node) -> bool {
    node.ancestors().any(|n| n == bone)
}

fn iks<'a, 'i>(doc: &'a Document<'i>) -> impl Iterator<Item = Node<'a, 'i>> {
    doc.descendants().filter(|n| is(*n, "ik"))
}

fn in_plane(node: Node) -> bool {
    node.ancestors().skip(1).any(|n| is(n, "plane"))
}

fn mix_value(raw: &str) -> std::result::Result<f64, String> {
    number(raw)
        .filter(|v| (0.0..=1.0).contains(v))
        .ok_or_else(|| format!("invalid mix \"{raw}\"; mix is within [0, 1]"))
}

/// Document checks of one `ik`, in the order of the chapter's report table.
pub(super) fn check<'a, 'i>(ik: Node<'a, 'i>) -> std::result::Result<(), Refusal<'a, 'i>> {
    let fail = |message: String| Err((ik, message));
    if in_plane(ik) {
        return fail("an ik cannot be inside a <plane>".into());
    }
    let parent = ik.parent_element().expect("the scene is the root");
    let names = bones(ik);
    let first = names.first().and_then(|id| group(ik, id));
    if !matches!(tag(parent), "scene" | "group" | "sequence")
        || first.is_some_and(|a| a.parent_element() != Some(parent))
    {
        return fail("an ik is a direct child of its first bone's parent".into());
    }
    if let Some(child) = ik.children().find(|n| {
        n.is_element()
            && !(is(*n, "animate") && n.unqualified_attribute("attributeName") == Some("mix"))
    }) {
        return Err((child, "an ik holds only tracks on mix".into()));
    }
    if character_data(ik) {
        return fail("unexpected character data".into());
    }
    if !ik.has_unqualified_attribute("bones") {
        return fail("missing required attribute bones".into());
    }
    if names.len() != 2 {
        return fail("an ik names exactly two bones".into());
    }
    let (a, b) = (names[0], names[1]);
    if let (Some(ga), Some(gb)) = (group(ik, a), group(ik, b))
        && gb.parent_element() != Some(ga)
    {
        return fail(format!("\"{b}\" is not a direct child group of \"{a}\""));
    }
    for name in ["tip-x", "tip-y", "target", "bend"] {
        if !ik.has_unqualified_attribute(name) {
            return fail(format!("missing required attribute {name}"));
        }
    }
    for name in ["tip-x", "tip-y"] {
        let raw = ik.unqualified_attribute(name).unwrap();
        if number(raw).is_none() {
            return fail(format!(
                "invalid {name} \"{raw}\"; a tip coordinate is a finite number"
            ));
        }
    }
    if !matches!(ik.unqualified_attribute("bend"), Some("cw" | "ccw")) {
        return fail("bend must be cw or ccw".into());
    }
    if let Some(raw) = ik.unqualified_attribute("mix") {
        mix_value(raw).map_err(|message| (ik, message))?;
    }
    for key in ik
        .children()
        .flat_map(|track| track.children())
        .filter(|n| is(*n, "key"))
    {
        if let Some(raw) = key.unqualified_attribute("value") {
            mix_value(raw).map_err(|message| (key, message))?;
        }
    }
    let target = ik.unqualified_attribute("target").unwrap();
    let mut groups = Vec::with_capacity(3);
    for id in [a, b, target] {
        groups.push(named_group(ik, id, "an ik").map_err(|message| (ik, message))?);
    }
    let (ga, gb, gt) = (groups[0], groups[1], groups[2]);
    for (bone, name) in [(gb, b), (ga, a)] {
        if inside(gt, bone) {
            return fail(format!(
                "target \"{target}\" lies inside bone \"{name}\" of this chain"
            ));
        }
    }
    let doc = ik.document();
    for name in [a, b] {
        if let Some(earlier) = iks(doc)
            .take_while(|n| *n != ik)
            .find(|n| bones(*n).contains(&name))
        {
            return fail(format!(
                "bone \"{name}\" is already in the chain at {}",
                position(earlier)
            ));
        }
    }
    // A later chain that shares a bone is reported there, as a bone in two chains.
    let timeline = reader_timeline(ik);
    for later in iks(doc).skip_while(|n| *n != ik).skip(1) {
        let other = bones(later);
        if other.len() != 2
            || other.iter().any(|id| names.contains(id))
            || reader_timeline(later) != timeline
        {
            continue;
        }
        let (Some(la), Some(lb)) = (group(later, other[0]), group(later, other[1])) else {
            continue;
        };
        for (kind, name, node) in [("bone", a, ga), ("bone", b, gb), ("target", target, gt)] {
            for (bone, bone_name) in [(lb, other[1]), (la, other[0])] {
                if inside(node, bone) {
                    return fail(format!(
                        "{kind} \"{name}\" lies inside bone \"{bone_name}\" of a later chain at {}",
                        position(later)
                    ));
                }
            }
        }
    }
    Ok(())
}

/// Solve every chain at Base, after the other document checks: the rest pose includes the
/// solve, so a chain that breaks a condition of the solve at Base refuses the document.
pub(crate) fn check_base<'a, 'i>(
    doc: &'a Document<'i>,
) -> std::result::Result<(), Refusal<'a, 'i>> {
    let rate = doc
        .root_element()
        .unqualified_attribute("frame-rate")
        .and_then(|r| super::rate(r).ok());
    let base = Sample {
        time: None,
        rate,
        springs: Default::default(),
    };
    for ik in iks(doc) {
        // Other errors belong to the readers that report them while sampling.
        if let Ok(Err(message)) = base.solve(ik) {
            return Err((ik, message.replace(INSTANT, "Base")));
        }
    }
    Ok(())
}

/// A chain's two turns, in degrees, each already multiplied by the sampled mix.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Turns {
    a: f64,
    b: f64,
}

/// The linear part of `m` applied to `v`.
fn linear(m: Affine, v: Vec2) -> Vec2 {
    let [a, b, c, d, _, _] = m.as_coeffs();
    Vec2::new(a * v.x + c * v.y, b * v.x + d * v.y)
}

/// ∠v: the direction of `v` in degrees, positive clockwise on screen with y down.
fn angle(v: Vec2) -> f64 {
    v.y.atan2(v.x).to_degrees()
}

/// `v` turned by `degrees` as a `rotate` turns it.
fn turn(v: Vec2, degrees: f64) -> Vec2 {
    let (s, c) = degrees.to_radians().sin_cos();
    Vec2::new(c * v.x - s * v.y, s * v.x + c * v.y)
}

/// The exact two-bone solve in the chain's parent space. `ja` is J − A, `tj` is T − J and
/// `ga` is G − A. `bend` is 1 for `cw` and −1 for `ccw`. Returns (Δa, Δb), unmixed.
fn solve_triangle(ja: Vec2, tj: Vec2, ga: Vec2, bend: f64) -> (f64, f64) {
    let (l1, l2, d) = (ja.hypot(), tj.hypot(), ga.hypot());
    let ta = ja + tj;
    let u = if d > 0.0 {
        ga / d
    } else if ta.hypot() > 0.0 {
        ta / ta.hypot()
    } else {
        ja / l1
    };
    let c = d.clamp((l1 - l2).abs(), l1 + l2);
    let e = if c == 0.0 {
        0.0
    } else {
        (c * c + l1 * l1 - l2 * l2) / (2.0 * c)
    };
    let k = (l1 * l1 - e * e).max(0.0).sqrt();
    let n = Vec2::new(-u.y, u.x);
    // J* − A.
    let joint = e * u + bend * k * n;
    let delta_a = wrap(angle(joint) - angle(ja));
    // T₁ − J* and (A + c·u) − J*.
    let tip = turn(ta, delta_a) - joint;
    let goal = (c - e) * u - bend * k * n;
    let delta_b = wrap(angle(goal) - angle(tip));
    (delta_a, delta_b)
}

impl Sample {
    /// The turn an ik adds to `group`'s keyed `rotate`, if the group is a bone of a chain.
    pub(super) fn ik_turn(&self, group: Node) -> Result<Option<f64>> {
        if !is(group, "group") {
            return Ok(None);
        }
        let Some(id) = group.unqualified_attribute("id") else {
            return Ok(None);
        };
        let Some(parent) = group.parent_element() else {
            return Ok(None);
        };
        let first = parent
            .children()
            .find(|n| is(*n, "ik") && bones(*n).first() == Some(&id));
        let (ik, is_first) = match first {
            Some(ik) => (ik, true),
            None => {
                let (Some(grand), Some(pid)) =
                    (parent.parent_element(), parent.unqualified_attribute("id"))
                else {
                    return Ok(None);
                };
                let Some(ik) = grand
                    .children()
                    .find(|n| is(*n, "ik") && bones(*n) == [pid, id])
                else {
                    return Ok(None);
                };
                (ik, false)
            }
        };
        // A chain reads the pose before springs: a target carried by a spring bone is reached
        // where the keys put it, and a chain inside a spring bone is carried by the swing.
        let turns = self
            .before_springs()
            .solve(ik)?
            .map_err(|message| refusal(ik, &message))?;
        Ok(Some(if is_first { turns.a } else { turns.b }))
    }

    /// The local map of a group with the given `rotate`: translate, then about the pivot
    /// rotate, skew and scale.
    pub(super) fn local_map(&self, node: Node, rotate: f64) -> Result<Affine> {
        let scalar = |name, base| self.scalar(node, name, Some(base));
        let (px, py) = (scalar("pivot-x", 0.0)?, scalar("pivot-y", 0.0)?);
        let (tx, ty) = (scalar("translate-x", 0.0)?, scalar("translate-y", 0.0)?);
        Ok(Affine::translate((tx + px, ty + py))
            * Affine::rotate(rotate.to_radians())
            * Affine::skew(scalar("skew-x", 0.0)?.to_radians().tan(), 0.0)
            * Affine::scale_non_uniform(scalar("scale-x", 1.0)?, scalar("scale-y", 1.0)?)
            * Affine::translate((-px, -py)))
    }

    /// The composed local maps of `nodes`, innermost first, as sampled: solved chains included.
    pub(super) fn map_out<'a, 'i: 'a>(
        &self,
        nodes: impl Iterator<Item = Node<'a, 'i>>,
    ) -> Result<Affine> {
        let mut m = Affine::IDENTITY;
        for node in nodes.filter(|n| matches!(tag(*n), "shape" | "group" | "sequence")) {
            m = self.local_map(node, self.scalar(node, "rotate", Some(0.0))?)? * m;
        }
        Ok(m)
    }

    /// Solve a checked chain at this sample from the keyed pose and the earlier chains. The
    /// outer error is any other error; the inner one is a condition of the solve, reported at
    /// the ik and naming [`INSTANT`].
    fn solve(&self, ik: Node) -> Result<std::result::Result<Turns, String>> {
        let names = bones(ik);
        let found = |id: &str| group(ik, id).ok_or_else(|| super::at(ik, "unresolved group"));
        let (a, b) = (found(names[0])?, found(names[1])?);
        let target = found(ik.unqualified_attribute("target").unwrap_or(""))?;
        let keyed = |node| self.keyed_scalar(node, "rotate", Some(0.0));
        let scalar = |node, name, base| self.scalar(node, name, Some(base));
        let (sx, sy, skew) = (
            scalar(a, "scale-x", 1.0)?,
            scalar(a, "scale-y", 1.0)?,
            scalar(a, "skew-x", 0.0)?,
        );
        if sx != sy || skew != 0.0 {
            return Ok(Err(format!(
                "bone \"{}\" must scale uniformly without skew; it has scale {sx} × {sy} and skew {skew} at {INSTANT}",
                names[0]
            )));
        }
        let la = self.local_map(a, keyed(a)?)?;
        let lb = self.local_map(b, keyed(b)?)?;
        let pivot = |node| -> Result<Point> {
            Ok(Point::new(
                scalar(node, "pivot-x", 0.0)?,
                scalar(node, "pivot-y", 0.0)?,
            ))
        };
        let (pa, pb) = (pivot(a)?, pivot(b)?);
        let tip = Point::new(
            number(ik.unqualified_attribute("tip-x").unwrap_or("")).unwrap_or(0.0),
            number(ik.unqualified_attribute("tip-y").unwrap_or("")).unwrap_or(0.0),
        );
        // J − A and T − J through the linear parts, so a zero length is exactly zero.
        let knee = lb * pb;
        let ja = linear(la, knee - pa);
        let tj = linear(la, linear(lb, tip - pb));
        for (length, name) in [(ja, names[0]), (tj, names[1])] {
            if length.hypot() == 0.0 {
                return Ok(Err(format!("bone \"{name}\" has zero length at {INSTANT}")));
            }
        }
        let parent = self.map_out(on_timeline(a).skip(1))?;
        let det = parent.determinant();
        if det == 0.0 || !det.is_finite() {
            return Ok(Err(format!(
                "the parent of bone \"{}\" has a singular world map at {INSTANT}",
                names[0]
            )));
        }
        let goal = parent.inverse() * (self.map_out(on_timeline(target))? * pivot(target)?);
        let hip = la * pa;
        let bend = if ik.unqualified_attribute("bend") == Some("ccw") {
            -1.0
        } else {
            1.0
        };
        let (delta_a, delta_b) = solve_triangle(ja, tj, goal - hip, bend);
        let mix = self.keyed_scalar(ik, "mix", Some(1.0))?.clamp(0.0, 1.0);
        Ok(Ok(Turns {
            a: mix * delta_a,
            b: mix * delta_b,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample::{frame_time, rate};

    fn at_frame(frame: &str) -> Sample {
        Sample {
            time: Some(frame_time(frame, &rate("24").unwrap()).unwrap()),
            rate: Some(rate("24").unwrap()),
            springs: Default::default(),
        }
    }

    fn base() -> Sample {
        Sample {
            time: None,
            rate: Some(rate("24").unwrap()),
            springs: Default::default(),
        }
    }

    fn close(got: f64, want: f64) {
        assert!((got - want).abs() < 1e-9, "got {got}, want {want}");
    }

    fn rotate(sample: &Sample, doc: &Document, id: &str) -> f64 {
        let group = doc
            .descendants()
            .find(|n| is(*n, "group") && n.unqualified_attribute("id") == Some(id))
            .unwrap();
        sample.scalar(group, "rotate", Some(0.0)).unwrap()
    }

    /// The leg of the chapter's example: hip (60, 20), knee (60, 50), ankle (60, 80).
    fn leg(goal: (f64, f64), extra: &str) -> String {
        format!(
            r#"<scene frame-rate="24"><group id="hips">
              <ik bones="thigh shin" tip-x="60" tip-y="80" target="foot" {extra}/>
              <group id="thigh" pivot-x="60" pivot-y="20"><group id="shin" pivot-x="60" pivot-y="50"/></group>
            </group><group id="foot" pivot-x="{}" pivot-y="{}"/></scene>"#,
            goal.0, goal.1
        )
    }

    #[test]
    fn both_bends_reach_the_goal_from_opposite_sides() {
        let source = leg((90.0, 50.0), r#"bend="cw""#);
        let doc = Document::parse(&source).unwrap();
        close(rotate(&base(), &doc, "thigh"), 0.0);
        close(rotate(&base(), &doc, "shin"), -90.0);
        let source = leg((90.0, 50.0), r#"bend="ccw""#);
        let doc = Document::parse(&source).unwrap();
        close(rotate(&base(), &doc, "thigh"), -90.0);
        close(rotate(&base(), &doc, "shin"), 90.0);
    }

    #[test]
    fn out_of_reach_points_straight_and_too_close_folds_along_the_line() {
        let ja = Vec2::new(0.0, 30.0);
        let tj = Vec2::new(0.0, 30.0);
        let (a, b) = solve_triangle(ja, tj, Vec2::new(90.0, 30.0), 1.0);
        close(a, 30f64.atan2(90.0).to_degrees() - 90.0);
        close(b, 0.0);
        // A short shin: c = |30 − 10| and the tip folds back along u.
        let (a, b) = solve_triangle(ja, Vec2::new(0.0, 10.0), Vec2::new(0.0, 5.0), 1.0);
        close(a, 0.0);
        close(b, 180.0);
        // On the root, equal bones fold a quarter turn off the keyed direction.
        let (a, b) = solve_triangle(ja, tj, Vec2::ZERO, 1.0);
        close(a, 90.0);
        close(b, 180.0);
    }

    #[test]
    fn mix_takes_the_shorter_way_and_reads_the_seam_as_plus_180() {
        // The goal straight up from a chain hanging down: Δa is exactly ±180 and reads +180.
        let (a, _) = solve_triangle(
            Vec2::new(0.0, 30.0),
            Vec2::new(0.0, 30.0),
            Vec2::new(0.0, -100.0),
            1.0,
        );
        assert_eq!(a, 180.0);
        // Up and left: −225 the long way, +135 the short way.
        let source = leg((0.0, -40.0), r#"bend="cw" mix="0.5""#);
        let doc = Document::parse(&source).unwrap();
        close(rotate(&base(), &doc, "thigh"), 67.5);
        // Ten units right of straight up: the other side.
        let (a, _) = solve_triangle(
            Vec2::new(0.0, 30.0),
            Vec2::new(0.0, 30.0),
            Vec2::new(10.0, -100.0),
            1.0,
        );
        assert!(a < -170.0, "{a}");
        // A keyed mix is sampled at t: 0 keeps the keyed pose, 1 reaches the solved one.
        let source = leg((90.0, 50.0), r#"bend="cw""#).replace(
            "bend=\"cw\"/>",
            r#"bend="cw"><animate attributeName="mix" fill="freeze"><key frame="0" value="0" ease="linear"/><key frame="1" value="1"/></animate></ik>"#,
        );
        let doc = Document::parse(&source).unwrap();
        close(rotate(&at_frame("0"), &doc, "shin"), 0.0);
        close(rotate(&at_frame("1"), &doc, "shin"), -90.0);
    }

    #[test]
    fn a_later_chain_reads_the_earlier_chain_solved() {
        // An arm reaches for a grip on the leg's shin. Asked first or last, the arm sees the
        // grip carried by the solved shin: (60, 65) turns −90 about the knee to (75, 50).
        let source = r#"<scene frame-rate="24">
            <group id="hips"><ik bones="thigh shin" tip-x="60" tip-y="80" target="foot" bend="cw"/>
              <group id="thigh" pivot-x="60" pivot-y="20"><group id="shin" pivot-x="60" pivot-y="50">
                <group id="grip" pivot-x="60" pivot-y="65"/></group></group></group>
            <group id="foot" pivot-x="90" pivot-y="50"/>
            <group id="torso"><ik bones="upper fore" tip-x="55" tip-y="50" target="grip" bend="cw"/>
              <group id="upper" pivot-x="105" pivot-y="50"><group id="fore" pivot-x="80" pivot-y="50"/></group></group>
          </scene>"#;
        let doc = Document::parse(source).unwrap();
        let sample = base();
        close(rotate(&sample, &doc, "upper"), 53.13010235415598);
        close(rotate(&sample, &doc, "shin"), -90.0);
        close(rotate(&sample, &doc, "fore"), -106.26020470831196);
        // Document checks: the arm reads the leg, which comes first.
        for ik in iks(&doc) {
            assert!(check(ik).is_ok());
        }
    }

    #[test]
    fn refusals_name_the_chain_and_the_condition() {
        let message = |source: &str| {
            let doc = Document::parse(source).unwrap();
            let ik = iks(&doc).next().unwrap();
            check(ik).and_then(|()| check_base(&doc)).unwrap_err().1
        };
        let source = leg((90.0, 50.0), r#"bend="cw""#);
        assert_eq!(
            message(&source.replace("target=\"foot\"", "target=\"shin\"")),
            "target \"shin\" lies inside bone \"shin\" of this chain"
        );
        assert_eq!(
            message(&source.replace("tip-y=\"80\"", "tip-y=\"50\"")),
            "bone \"shin\" has zero length at Base"
        );
        assert_eq!(
            message(&source.replace("pivot-y=\"20\"", "pivot-y=\"20\" scale-x=\"2\"")),
            "bone \"thigh\" must scale uniformly without skew; it has scale 2 × 1 and skew 0 at Base"
        );
    }
}
