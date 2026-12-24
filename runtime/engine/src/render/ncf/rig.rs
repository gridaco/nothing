//! Level 1 rigs: which mesh lies on which, and where their points are now. The
//! scene keeps immutable topology and decoded images. Only the thread that
//! describes frames holds the evaluator's mutable simulation checkpoints.
use super::{
    Scene, attach, child, geometry, mesh,
    moment::{DrawableScope, Moment},
    place::transform,
    prepare::reference_path,
    view_rect,
};
use anyhow::{Context, Result, bail, ensure};
use kurbo::{Affine, Point};
use nothing_format::ncf::{
    UnqualifiedAttributes,
    motion::{
        Sample,
        painted::{self, clip, order},
    },
};
use nothing_picture::{Bent, Blend, Clip, Grid, Group, Merged, Mesh, Shared};
use roxmltree::{Document, Node, NodeId};
use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap, HashSet},
    path::Path,
    rc::Rc,
    sync::{Arc, Weak},
};

/// Decode each referenced texture once. Check paths and collect dependencies on
/// the caller's thread. Keep errors in document order regardless of job order.
pub(super) fn textures(
    doc: &nothing_format::ncf::NcfDocument,
    xml: &Document,
    observe: &mut dyn FnMut(&Path),
) -> Result<BTreeMap<String, super::paint::StillImage>> {
    let mut seen = HashSet::new();
    let mut jobs = Vec::new();
    for node in xml.descendants().filter(|n| n.has_tag_name("mesh")) {
        let href = node
            .unqualified_attribute("href")
            .context("missing mesh href")?;
        if seen.insert(href) {
            let path = reference_path(doc, node, href)?;
            observe(&path);
            jobs.push((node, href, path));
        }
    }
    let workers = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(6)
        .min(jobs.len());
    let decode =
        |(_, _, path): &(_, _, std::path::PathBuf)| super::paint::StillImage::open_mesh(path);
    let mut results = Vec::with_capacity(jobs.len());
    if workers <= 1 {
        results.extend(jobs.iter().map(decode));
    } else {
        std::thread::scope(|scope| {
            let chunks = jobs.chunks(jobs.len().div_ceil(workers));
            let handles: Vec<_> = chunks
                .map(|chunk| scope.spawn(move || chunk.iter().map(decode).collect::<Vec<_>>()))
                .collect();
            for handle in handles {
                results.extend(handle.join().expect("mesh texture worker"));
            }
        });
    }
    jobs.into_iter()
        .zip(results)
        .map(|((node, href, _), result)| {
            let picture =
                result.with_context(|| nothing_format::ncf::location(doc.path(), node))?;
            Ok((href.to_owned(), picture))
        })
        .collect()
}

pub(super) struct Rig {
    revision: Arc<()>,
    meshes: HashMap<NodeId, Shared<Grid>>,
}

struct Prepared {
    revision: Weak<()>,
    inputs: Vec<String>,
    saved: Option<String>,
    base: Sample,
}

thread_local! {
    // A revision never outlives its prepared scene. The weak key also prevents
    // allocator address reuse from aliasing a different document.
    static PREPARED: RefCell<Vec<Prepared>> = const { RefCell::new(Vec::new()) };
}

pub(super) struct Frame {
    base: Sample,
    lattices: RefCell<HashMap<NodeId, painted::Lattice>>,
    groups: RefCell<HashMap<NodeId, Option<skia_safe::Matrix>>>,
    sequence_hosts: RefCell<HashMap<NodeId, Rc<attach::Host>>>,
}

impl Rig {
    pub(super) fn prepare(doc: &Document) -> Result<Self> {
        let mut meshes = HashMap::new();
        for node in doc.descendants().filter(|n| n.has_tag_name("mesh")) {
            let points = painted::rest_points(
                node.unqualified_attribute("points")
                    .context("missing mesh points")?,
            )
            .map_err(anyhow::Error::msg)?;
            let triangles = painted::triangles(
                node.unqualified_attribute("triangles")
                    .context("missing mesh triangles")?,
                points.len(),
            )
            .map_err(anyhow::Error::msg)?;
            let rest = points.into_iter().map(|(x, y)| [x, y]).collect();
            let grid = Grid::new(rest, triangles).context("mesh index out of range")?;
            meshes.insert(node.id(), Shared::new(grid));
        }
        Ok(Self {
            revision: Arc::new(()),
            meshes,
        })
    }

    pub(super) fn frame(
        &self,
        doc: &Document,
        inputs: &[String],
        saved: Option<&str>,
    ) -> Result<Frame> {
        let revision = Arc::downgrade(&self.revision);
        let base = PREPARED.with(|cache| -> Result<Sample> {
            let mut cache = cache.borrow_mut();
            cache.retain(|entry| entry.revision.strong_count() > 0);
            if let Some(entry) = cache.iter().find(|entry| {
                entry.revision.ptr_eq(&revision)
                    && entry.inputs == inputs
                    && entry.saved.as_deref() == saved
            }) {
                return Ok(entry.base.clone());
            }
            // Bindings are checked at the root. A referenced scene consumes
            // only the parameters it declares, on its own source clock.
            let local = Sample::placement_inputs(doc, saved, inputs).map_err(anyhow::Error::msg)?;
            let base =
                Sample::prepare(doc, &local, false, |_| Ok(()), Err).map_err(anyhow::Error::msg)?;
            if cache.len() == 8 {
                cache.remove(0);
            }
            cache.push(Prepared {
                revision,
                inputs: inputs.to_vec(),
                saved: saved.map(str::to_owned),
                base: base.clone(),
            });
            Ok(base)
        })?;
        Ok(Frame {
            base,
            lattices: RefCell::default(),
            groups: RefCell::default(),
            sequence_hosts: RefCell::default(),
        })
    }
}

impl Scene {
    pub(crate) fn with_rig_inputs(&self, sets: &[String]) -> Result<Arc<Self>> {
        ensure!(self.file.rig.is_some(), "scene has no rig");
        Sample::new(self.file.xml(), None, sets).map_err(anyhow::Error::msg)?;
        Ok(Arc::new(Self {
            inputs: sets.into(),
            ..self.clone()
        }))
    }
}

impl Moment<'_> {
    pub(super) fn motion_instant(&self) -> String {
        match (self.sample.time, self.sample.rate) {
            (Some(time), Some(rate)) if (time * rate).is_integer() => {
                format!("frame {}", time * rate)
            }
            (Some(time), _) => format!("{time}s"),
            (None, _) => "Base".to_owned(),
        }
    }

    pub(super) fn motion_error(&self, node: Node, message: String) -> anyhow::Error {
        anyhow::anyhow!(
            "{}:{}",
            self.file.doc.path().display(),
            nothing_format::ncf::motion::diagnostic(node, &message, &self.motion_instant())
        )
    }

    pub(super) fn motion(&self) -> Option<Sample> {
        Some(self.rig?.base.at(self.sample.time.cloned()))
    }
}

/// The members of a parent in painting order, on the clock of its children.
/// A stable sort keeps the XML order for ties, including signed zero.
pub(super) fn schedule<'a, 'i>(
    ctx: &Moment,
    parent: Node<'a, 'i>,
    scope: &DrawableScope,
) -> Result<Vec<Node<'a, 'i>>> {
    if parent.has_tag_name("sequence")
        && let Some(host) = &scope.host
    {
        // Descendants use source time, but a host outside this sequence
        // supplies its contour at the enclosing timeline’s sample.
        ctx.rig
            .context("missing order scope")?
            .sequence_hosts
            .borrow_mut()
            .insert(parent.id(), Rc::clone(host));
    }
    let local = scope.context(ctx);
    let mut members = Vec::new();
    for member in order::members(parent) {
        let key = if order::has_order(member) {
            local.number(member, "order", Some(0.))?
        } else {
            0.
        };
        ensure!(key.is_finite(), "non-finite sampled order");
        members.push((key, member));
    }
    members.sort_by(|a, b| a.0.partial_cmp(&b.0).expect("finite orders"));
    Ok(members.into_iter().map(|(_, member)| member).collect())
}

/// Where the groups between a parent and a member of its order stand, from the
/// outermost in, or nothing if one of them shows nothing. They only carry
/// transforms.
pub(super) fn enclosing(
    ctx: &Moment,
    member: Node,
    parent: Node,
) -> Result<Option<Vec<skia_safe::Matrix>>> {
    let ancestors = member
        .ancestors()
        .skip(1)
        .take_while(|&n| n != parent)
        .filter(|n| n.has_tag_name("group"))
        .collect::<Vec<_>>();
    // One traversal visits each placement once. A reordered group can
    // enclose many members, all sharing its transform on this clock.
    let mut maps = ctx.rig.context("missing order scope")?.groups.borrow_mut();
    let mut matrices = Vec::with_capacity(ancestors.len());
    for ancestor in ancestors.into_iter().rev() {
        let entry = match maps.entry(ancestor.id()) {
            std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
            std::collections::hash_map::Entry::Vacant(e) => e.insert(transform(ctx, ancestor)?),
        };
        let Some(matrix) = entry else {
            return Ok(None);
        };
        matrices.push(*matrix);
    }
    Ok(Some(matrices))
}

/// A clip can read a hidden branch that paint traversal never visits. Resolve
/// the locator against that branch's host, not the clipped drawable's host.
fn placement(ctx: &Moment, sample: &Sample, node: Node) -> Result<Affine> {
    let local = sample
        .transform(node)
        .map_err(|e| ctx.motion_error(node, e))?;
    if !["u", "v", "along", "vertex"]
        .iter()
        .any(|name| node.has_unqualified_attribute(name))
    {
        return Ok(local);
    }
    let ancestor = node
        .ancestors()
        .skip(1)
        .find(|n| n.has_tag_name("shape") || n.has_tag_name("sequence"));
    let host = match ancestor {
        Some(shape) if shape.has_tag_name("shape") => {
            let geometry = geometry::resolve(ctx, geometry::element(shape)?, true)?;
            Rc::new(attach::Host::shape(&geometry))
        }
        _ => {
            let frame = ctx.rig.context("missing mesh frame")?;
            let inherited =
                ancestor.and_then(|seq| frame.sequence_hosts.borrow().get(&seq.id()).cloned());
            match inherited {
                Some(host) => host,
                None => Rc::new(attach::Host::scene(view_rect(ctx.viewport)?)),
            }
        }
    };
    let origin = attach::transform(
        &ctx.with_host(&host),
        node,
        skia_safe::Matrix::new_identity(),
    )?;
    Ok(Affine::new(
        [
            origin.scale_x(),
            origin.skew_y(),
            origin.skew_x(),
            origin.scale_y(),
            origin.translate_x(),
            origin.translate_y(),
        ]
        .map(f64::from),
    ) * local)
}

/// Skin in rest space, offset, then alternate group transforms and lattices
/// up to the outermost warp. What stands around the warp has its own places.
fn vertices(ctx: &Moment, node: Node) -> Result<Vec<[f64; 2]>> {
    let frame = ctx.rig.context("missing mesh frame")?;
    let sample = ctx.motion().context("missing mesh sample")?;
    let offset = sample
        .transform(node)
        .map_err(|e| ctx.motion_error(node, e))?;
    let mut positions: Vec<Point> = sample
        .points(node)
        .map_err(|e| ctx.motion_error(node, e))?
        .into_iter()
        .map(|xy| offset * Point::from(xy))
        .collect();
    if let Some(outer) = node.ancestors().filter(|n| n.has_tag_name("warp")).last() {
        let mut lattices = frame.lattices.borrow_mut();
        for ancestor in node.ancestors().skip(1) {
            if ancestor.has_tag_name("group") {
                let map = placement(ctx, &sample, ancestor)?;
                positions.iter_mut().for_each(|p| *p = map * *p);
            } else if ancestor.has_tag_name("warp") {
                let lattice = match lattices.entry(ancestor.id()) {
                    std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
                    std::collections::hash_map::Entry::Vacant(e) => e.insert(
                        painted::lattice(&sample, ancestor)
                            .map_err(|e| ctx.motion_error(ancestor, e))?,
                    ),
                };
                positions.iter_mut().for_each(|p| *p = lattice.map(*p));
            }
            if ancestor == outer {
                break;
            }
        }
    }
    Ok(positions.into_iter().map(|p| [p.x, p.y]).collect())
}

/// The grid of a mesh over the points it has now.
fn over(ctx: &Moment, node: Node, points: Vec<[f64; 2]>) -> Result<Mesh> {
    let grid = ctx
        .file
        .rig
        .as_ref()
        .and_then(|r| r.meshes.get(&node.id()))
        .context("missing mesh topology")?;
    mesh::over(grid, points)
}

/// The image of a mesh over the points it has now.
fn bent(ctx: &Moment, node: Node, points: Vec<[f64; 2]>) -> Result<Bent> {
    let href = node
        .unqualified_attribute("href")
        .context("missing mesh href")?;
    let image = ctx.file.images.get(href).context("missing mesh image")?;
    Ok(Bent {
        image: image.texture()?,
        mesh: over(ctx, node, points)?,
    })
}

/// What a mesh covers as a mask, whatever its image shows there.
pub(super) fn silhouette(ctx: &Moment, node: Node) -> Result<Mesh> {
    over(ctx, node, vertices(ctx, node)?)
}

/// A mesh, and the group that fades, blends or clips it if anything does.
pub(super) fn mesh(ctx: &Moment, node: Node) -> Result<Option<(Bent, Option<Group>)>> {
    let opacity = ctx.scalar(node, "opacity", 1.)?;
    ensure!((0. ..=1.).contains(&opacity), "mesh opacity outside [0,1]");
    if opacity == 0. {
        return Ok(None);
    }
    let blend = match ctx.string(node, "blend-mode", "normal")?.as_str() {
        "normal" => Blend::Normal,
        "multiply" => Blend::Multiply,
        "screen" => Blend::Screen,
        value => bail!("unsupported mesh blend mode {value}"),
    };
    let clip = child(node, "clip");
    let bent = bent(ctx, node, vertices(ctx, node)?)?;
    if clip.is_none() && opacity == 1. && blend == Blend::Normal {
        return Ok(Some((bent, None)));
    }
    if bent.mesh.bounds().is_empty() {
        return Ok(None);
    }
    let group = Group {
        merged: Some(Merged::new(blend)),
        opacity,
        clip: clip.map(|node| self::clip(ctx, node)).transpose()?,
        ..Group::default()
    };
    Ok(Some((bent, Some(group))))
}

/// Both meshes live on the same clock. The camera and enclosing placement
/// cancel in this relative transform, even when the lattices differ.
fn to_timeline(ctx: &Moment, node: Node) -> Result<Affine> {
    let sample = ctx.motion().context("missing clip sample")?;
    let start = node
        .ancestors()
        .filter(|n| n.has_tag_name("warp"))
        .last()
        .unwrap_or(node);
    let mut map = Affine::IDENTITY;
    for n in start
        .ancestors()
        .take_while(|n| !n.has_tag_name("sequence"))
    {
        if n.has_tag_name("group") || n.has_tag_name("shape") {
            map = placement(ctx, &sample, n)? * map;
        }
    }
    Ok(map)
}

/// Clip with the union of sampled texture alphas, ignoring the sources'
/// drawable opacity and their own clips. This also makes cycles harmless.
pub(super) fn clip(ctx: &Moment, clip: Node) -> Result<Clip> {
    let owner = clip.parent_element().context("missing clip owner")?;
    let map = to_timeline(ctx, owner)?;
    if map.determinant() == 0. {
        // A collapsed owner shows nothing, also with an inverted clip.
        return Ok(Clip {
            by: Vec::new(),
            inverted: false,
        });
    }
    let inverse = map.inverse();
    let mut by = Vec::new();
    for name in clip::names(clip) {
        let source = clip::source(clip, name).map_err(|e| ctx.motion_error(clip, e))?;
        let map = inverse * to_timeline(ctx, source)?;
        let mut points = vertices(ctx, source)?;
        for p in &mut points {
            let mapped = map * Point::new(p[0], p[1]);
            *p = [mapped.x, mapped.y];
        }
        by.push(bent(ctx, source, points)?);
    }
    Ok(Clip {
        by,
        inverted: clip.unqualified_attribute("invert") == Some("true"),
    })
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use super::*;
    use crate::render::ncf::Scene;
    use nothing_format::ncf::NcfDocument;

    #[test]
    fn rig_detection_is_local_to_each_referenced_document() -> Result<()> {
        let placement = r#"<scene width="8" height="8" frame-rate="24">
            <group><sequence href="child.nothing" begin="0f" dur="1s" source-start="0s"/></group>
        </scene>"#;
        let named = |src: &str| src.replace("<group>", "<group id='body'>");
        for (outer, child, expected) in [
            (placement.to_owned(), named(LAYERS), RED),
            (named(placement), LAYERS.to_owned(), BLUE),
        ] {
            let scene = Scene::prepare(
                Arc::new(NcfDocument::parse("outer.nothing", outer)?),
                Arc::default(),
                &mut |path| NcfDocument::parse(path, child.clone()).map(Arc::new),
                &mut |_| {},
            )?;
            assert_eq!(center_pixel(&scene, 0)?, expected);
        }
        Ok(())
    }

    #[test]
    fn rig_clips_follow_locators_and_collapse_with_their_owners() -> Result<()> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../ncf/conformance/clips/located.nothing");
        let mesh = r#"<mesh id="skin" href="half.png" opacity="0"
                points="0,0 20,0 20,20 0,20" triangles="0 1 2 0 2 3"/>"#;
        let owner = r##"<shape u="0.5">
              <rect width="20" height="20" anchor-u="0" anchor-v="0"/>
              <fill><paint><solid color="#0000FFFF"/></paint></fill>
              <clip by="skin"/>
            </shape>"##;
        // All three branches place the hidden mesh at x=20. The last one
        // measures the containing shape, whose width differs from the scene.
        let fixed = owner.replace("u=\"0.5\"", "translate-x=\"20\"");
        let direct = format!(r#"<group translate-x="20">{mesh}</group>{owner}"#);
        let hidden = format!(r#"<group u="0.5" opacity="0">{mesh}</group>{fixed}"#);
        let attached = format!(
            r#"<shape>
            <rect width="20" height="20" anchor-u="0" anchor-v="0"/>
            <sequence begin="0f" dur="2f" source-start="0s">
              <warp x="0" y="0" width="40" height="20" columns="1" rows="1">
                <group u="1">{mesh}</group>
              </warp>
              {fixed}
            </sequence>
        </shape>"#
        );
        let collapsed = format!(r#"<group scale-x="0">{direct}</group>"#);
        for (body, expected) in [
            (direct, BLUE),
            (hidden, BLUE),
            (attached, BLUE),
            (collapsed, [255; 4]),
        ] {
            let xml = format!(
                r##"<scene width="40" height="20" frame-rate="24"
                background="#FFFFFFFF">{body}</scene>"##
            );
            let scene = Scene::prepare(
                Arc::new(NcfDocument::parse(&path, xml)?),
                Arc::default(),
                &mut |_| unreachable!(),
                &mut |_| {},
            )?;
            assert_eq!(pixel(&scene.paint_own_size(0)?, 25, 5), expected, "{body}");
        }
        Ok(())
    }

    /// Films hold many drawings in one place and show one at a time. A scene
    /// with 708 textures in masks used to lose the graphics card.
    /// <https://github.com/gridaco/nothing/issues/212>
    #[test]
    fn a_card_holds_hundreds_of_masked_drawings() -> Result<()> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../ncf/conformance/clips/located.nothing");
        let mask = r#"<mask type="geometry"><shape>
              <path d="M1 0 L19 1 L20 19 L0 20 Z"/></shape></mask>"#;
        let drawing = |number: usize, opacity: f32| {
            let red = number % 256;
            format!(
                r##"<group opacity="{opacity}"><group>{mask}
                  <shape><rect width="20" height="20" anchor-u="0" anchor-v="0"/>
                    <fill><paint><solid color="#{red:02X}4060FF"/></paint></fill></shape>
                  <group>{mask}<mesh href="half.png" opacity="0.9"
                    points="0,0 20,0 20,20 0,20" triangles="0 1 2 0 2 3"/></group>
                  <group>{mask}<mesh href="half.png" opacity="0.3"
                    points="0,9 20,0 20,20 0,20" triangles="0 1 2 0 2 3"/></group>
                </group></group>"##
            )
        };
        let paint = |card: &dyn Fn(usize) -> String| {
            let cards = [0, 1, 2].map(|number| {
                let x = 20 * number;
                format!(r#"<group translate-x="{x}">{}</group>"#, card(number))
            });
            let xml = format!(
                r##"<scene width="60" height="20" background="#FFFFFFFF">{}</scene>"##,
                cards.concat()
            );
            let scene = Scene::prepare(
                Arc::new(NcfDocument::parse(&path, xml)?),
                Arc::default(),
                &mut |_| unreachable!(),
                &mut |_| {},
            )?;
            Ok::<_, anyhow::Error>(scene.paint_own_size(0)?.rgba)
        };
        let shown = |card: usize| 30 + 40 * card;
        let held = |card: usize| {
            let opacity = |number| f32::from(u8::from(number == shown(card)));
            (0..118)
                .map(|number| drawing(number, opacity(number)))
                .collect()
        };
        let one = |card: usize| drawing(shown(card), 1.);
        assert!(paint(&held)? == paint(&one)?);
        // All at once show the last one, except along the edges of the mask.
        let all = |_| (0..118).map(|number| drawing(number, 1.)).collect();
        let last = |_| drawing(117, 1.);
        let [all, last] = [paint(&all)?, paint(&last)?];
        let middle = (10 * 60 + 10) * 4..(10 * 60 + 15) * 4;
        assert_eq!(all[middle.clone()], last[middle]);
        Ok(())
    }

    #[test]
    fn rig_collapsed_backdrop_masks_preserve_sample_errors() -> Result<()> {
        for backdrop in [
            "",
            r#"<backdrop-filter><blur sigma="2"/></backdrop-filter>"#,
        ] {
            let xml = format!(
                r##"<scene width="8" height="8" frame-rate="24" background="#FFFFFFFF">
                  <group scale-x="0">
                    <morph id="lean" weight="1"/>
                    {backdrop}
                    <mask type="geometry"><shape><rect width="8" height="8"/></shape></mask>
                    <shape>
                      <morph-target morph="lean" skew-x="45"/>
                      <rect width="8" height="8"/>
                      <fill><paint><solid color="#000000FF"/></paint></fill>
                    </shape>
                  </group>
                </scene>"##
            );
            assert_eq!(center_pixel(&source(&xml)?, 0)?, [255; 4]);
            let invalid = source(&xml.replace("weight=\"1\"", "weight=\"2\""))?;
            let error = center_pixel(&invalid, 0).unwrap_err();
            assert!(format!("{error:#}").contains("skew-x reaches 90 at frame 0"));
        }
        Ok(())
    }

    #[test]
    fn rig_scatter_uses_the_deformed_contour() -> Result<()> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../ncf/conformance/brush-strokes/scatter.nothing");
        // The second copy is centered at x=30 and inks its leading half.
        // Moving the contour must also move the high-precision scatter path.
        for (kind, rest, target) in [
            ("line", "x1='10' y1='12' x2='50' y2='12'", "y1='48' y2='48'"),
            ("path", "d='M10 12L50 12'", "d='M10 48L50 48'"),
            ("polyline", "points='10,12 50,12'", "points='10,48 50,48'"),
            (
                "polygon",
                "points='10,12 50,12 50,24 10,24'",
                "points='10,48 50,48 50,60 10,60'",
            ),
        ] {
            let xml = format!(
                r##"<scene width="64" height="64" frame-rate="24" background="#FFFFFFFF">
                  <group>
                    <morph id="move" weight="1"/>
                    <shape>
                      <{kind} {rest}><morph-target morph="move" {target}/></{kind}>
                      <stroke stroke-width="10">
                        <brush type="scatter" href="./assets/tip.svg" spacing="20"/>
                        <paint><solid color="#000000FF"/></paint>
                      </stroke>
                    </shape>
                  </group>
                </scene>"##
            );
            let scene = Scene::prepare(
                Arc::new(NcfDocument::parse(&path, xml)?),
                Arc::default(),
                &mut |_| unreachable!(),
                &mut |_| {},
            )?;
            let raster = scene.paint_own_size(0)?;
            assert_eq!(pixel(&raster, 35, 12), [255; 4], "{kind}");
            assert_eq!(pixel(&raster, 35, 48), [0, 0, 0, 255], "{kind}");
        }
        Ok(())
    }
}
