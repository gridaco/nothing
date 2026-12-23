//! One scene file, parsed once, with the assets it links.
use super::{Element, brush, elements, media, paint, rig};
use nothing_format::ncf::{self, FrameRate as AuthoredRate, NcfDocument, UnqualifiedAttributes};
use roxmltree::{Document, Node};
use std::{
    collections::BTreeMap,
    hash::{Hash, Hasher},
    sync::Arc,
};
use yoke::{Yoke, Yokeable};

#[derive(Yokeable)]
pub(super) struct SceneTree<'a>(pub(super) Document<'a>);

pub(super) struct SceneFile {
    pub(super) rig: Option<rig::Rig>,
    pub(super) doc: Arc<NcfDocument>,
    /// The source of a prepared scene never changes, so one parse serves
    /// every frame and every pick.
    pub(super) tree: Yoke<SceneTree<'static>, Arc<NcfDocument>>,
    pub(super) picture_source: Vec<PictureToken>,
    pub(super) viewport: Option<[f64; 2]>,
    pub(super) rate: Option<AuthoredRate>,
    pub(super) placements: BTreeMap<usize, ncf::Placement>,
    pub(super) references: BTreeMap<String, Arc<SceneFile>>,
    pub(super) images: BTreeMap<String, paint::StillImage>,
    pub(super) brushes: BTreeMap<String, brush::Artwork>,
    pub(super) media: BTreeMap<String, Arc<media::Footage>>,
    pub(super) reads_backdrop: bool,
    pub(super) clip_independent: bool,
    pub(super) spatial: bool,
    pub(super) still: bool,
    pub(super) static_prefix: usize,
}

impl SceneFile {
    pub(super) fn xml(&self) -> &Document<'_> {
        &self.tree.get().0
    }
}

impl PartialEq for SceneFile {
    fn eq(&self, other: &Self) -> bool {
        self.doc.path() == other.doc.path()
            && self.picture_source == other.picture_source
            && self.references == other.references
            && self.images == other.images
            && self.brushes == other.brushes
            && self.media == other.media
    }
}

impl Eq for SceneFile {}

impl Hash for SceneFile {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.doc.path().hash(state);
        self.picture_source.hash(state);
        self.references.hash(state);
        self.images.hash(state);
        self.brushes.hash(state);
        self.media.hash(state);
    }
}

#[derive(PartialEq, Eq, Hash)]
pub(super) enum PictureToken {
    Open(Box<str>, Vec<(Box<str>, Box<str>)>),
    Text(String),
    Close,
}

/// Describe picture inputs independently of the revision's editable source bytes.
/// Ordering and literal copy are observable. XML trivia and host metadata are not.
pub(super) fn picture_tokens(root: Element<'_, '_>, rig: bool) -> Vec<PictureToken> {
    // A host's action label changes timing only in scenes declaring actions.
    let actions = rig
        && elements(root.document().root_element())
            .any(|n| n.tag_name().namespace().is_none() && n.has_tag_name("action"));
    let mut result = Vec::new();
    let mut pending = vec![Some(root)];
    while let Some(next) = pending.pop() {
        let Some(node) = next else {
            result.push(PictureToken::Close);
            continue;
        };
        if node.is_element() {
            let name = node.tag_name().name();
            let mut attributes: Vec<_> = node
                .attributes()
                .filter(|attr| {
                    if attr.namespace().is_some() {
                        return false;
                    }
                    if !rig && ncf::motion::rig_attribute(attr.name()) {
                        // Old documents may use these spellings as opaque metadata.
                        return false;
                    }
                    if name == "animate" && attr.name() == "action" {
                        return actions;
                    }
                    ncf::is_core_attribute(name, attr.name())
                        || name == "morph-target"
                            && node.parent_element().is_some_and(|owner| {
                                ncf::is_core_attribute(owner.tag_name().name(), attr.name())
                            })
                })
                .map(|attr| (attr.name().into(), attr.value().into()))
                .collect();
            attributes.sort_unstable();
            result.push(PictureToken::Open(name.into(), attributes));
            pending.push(None);
            pending.extend(node.children().rev().map(Some));
        } else if node.is_text()
            && node
                .parent_element()
                .is_some_and(|owner| owner.has_tag_name("text") || owner.has_tag_name("span"))
            && let Some(text) = node.text()
        {
            match result.last_mut() {
                Some(PictureToken::Text(previous)) => previous.push_str(text),
                _ => result.push(PictureToken::Text(text.to_owned())),
            }
        }
    }
    result
}

// A zero-opacity group still samples every descendant. Keep its device
// clip if a mask, effect, mesh, or scatter budget can observe it. Follow
// references prepared for this revision and leave media on its usual path.
pub(super) fn can_sample_without_pixels(
    root: Element<'_, '_>,
    references: &BTreeMap<String, Arc<SceneFile>>,
) -> bool {
    root.descendants()
        .filter(Node::is_element)
        .all(|node| match node.tag_name().name() {
            "mask" | "clip" | "filter" | "backdrop-filter" | "box-shadow" | "plane" | "mesh"
            | "warp" | "image" | "text" => false,
            // Only a fixed stretch. An animated brush can require a different
            // device-dependent work check at the current sample.
            "brush" => {
                matches!(
                    node.unqualified_attribute("type"),
                    Some("stretch" | "stretch-progressive")
                ) && elements(node).next().is_none()
            }
            "sequence" => node.unqualified_attribute("href").is_none_or(|href| {
                references
                    .get(href)
                    .is_some_and(|file| file.clip_independent)
            }),
            _ => true,
        })
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use crate::render::ncf::Scene;
    use anyhow::Result;

    #[test]
    fn rig_order_is_a_picture_input_only_in_documents_using_motion() -> Result<()> {
        let legacy = source(LAYERS)?;
        let metadata = source(
            &LAYERS
                .replace("order=", "h:id='tag' weight='heavy' order=")
                .replace("order=\"1\"", "order='first'"),
        )?;
        assert_eq!(legacy, metadata);
        assert_eq!(center_pixel(&legacy, 0)?, BLUE);
        assert_eq!(center_pixel(&metadata, 0)?, BLUE);

        let named = LAYERS.replace("<group>", "<group id='body'>");
        let front = source(&named)?;
        let back = source(&named.replace("order=\"1\"", "order='-1'"))?;
        assert_ne!(front, back);
        assert_eq!(center_pixel(&front, 0)?, RED);
        assert_eq!(center_pixel(&back, 0)?, BLUE);
        let namespaced = source(&named.replace("order=", "h:order="))?;
        assert_eq!(center_pixel(&namespaced, 0)?, BLUE);

        let keyed = source(&LAYERS.replace(
            "<shape order=\"1\">",
            r#"<shape><animate attributeName="order" fill="freeze">
                 <key frame="0" value="-1" ease="linear"/>
                 <key frame="2" value="1"/>
               </animate>"#,
        ))?;
        assert_eq!(center_pixel(&keyed, 0)?, BLUE);
        assert_eq!(center_pixel(&keyed, 1)?, BLUE);
        assert_eq!(center_pixel(&keyed, 2)?, RED);
        Ok(())
    }

    #[test]
    fn rig_performance_names_preserve_legacy_picture_identity() -> Result<()> {
        let fields =
            r#"action="menu" inputs="label" rate="fast" fade-in="yes" fade-out="no" axis="z""#;
        for group in ["<group>", "<group id='body'>"] {
            let plain = LAYERS.replace("<group>", group);
            let labeled = plain.replace("<shape ", &format!("<shape {fields} "));
            assert_eq!(source(&plain)?, source(&labeled)?);

            let animated = plain.replace(
                group,
                &format!(
                    r#"{group}<animate attributeName="translate-x">
                    <key frame="0" value="0" ease="linear"/><key frame="2" value="4"/>
                </animate>"#
                ),
            );
            let labeled = animated.replace("<animate ", r#"<animate action="menu" "#);
            assert_eq!(source(&animated)?, source(&labeled)?);
        }
        Ok(())
    }

    #[test]
    fn picture_identity_preserves_order_and_copy_and_ignores_xml_trivia() -> Result<()> {
        use std::hash::{DefaultHasher, Hash, Hasher};

        let a = source(
            r#"<scene width="20" height="20" xmlns:host="urn:host">
            <shape host:label="A" local-note="old">
              <text font-family="Bound" font-size="12">one two</text>
            </shape></scene>"#,
        )?;
        let b = source(
            r#"<!-- draft -->
          <scene height='20' width='20' xmlns:team='urn:host'>
            <shape local-note='new' team:label='B'><text font-size='12' font-family='Bound'>one<!-- comment -->&#32;two</text></shape>
          </scene>"#,
        )?;
        let changed_copy = source(
            r#"<scene width="20" height="20">
            <shape><text font-family="Bound" font-size="12">one  two</text></shape></scene>"#,
        )?;
        assert_ne!(a.document().source(), b.document().source());
        assert_eq!(a, b);
        let hash = |scene: &Scene| {
            let mut state = DefaultHasher::new();
            scene.hash(&mut state);
            state.finish()
        };
        assert_eq!(hash(&a), hash(&b));
        assert_ne!(a, changed_copy);
        let ordered = source(
            r#"<scene><shape><rect width="2" height="3"/></shape><shape><rect width="4" height="3"/></shape></scene>"#,
        )?;
        let swapped = source(
            r#"<scene><shape><rect width="4" height="3"/></shape><shape><rect width="2" height="3"/></shape></scene>"#,
        )?;
        assert_ne!(ordered, swapped);
        Ok(())
    }
}
