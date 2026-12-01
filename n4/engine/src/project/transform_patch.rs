//! A resolved transform patch changes only pose fields, so a render worker can
//! sample it with the normal compositor and restore its accepted project.

use super::Project;
use crate::{
    graphics::{Content, Graphic},
    project_watch::InputOwner,
    render::{LayerTransform, affine::Transform, channels::PropertyChannels},
};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct LayerTarget {
    pub owner: InputOwner,
    pub address: Vec<usize>,
}

impl LayerTarget {
    pub(super) fn siblings<'a>(&self, project: &'a Project) -> Option<(&'a [Graphic], usize)> {
        let (last, parents) = self.address.split_last()?;
        let mut siblings = scopes(project, self.owner)?;
        for &index in parents {
            siblings = match &siblings.get(index)?.content {
                Content::Group { children } | Content::TransformGroup { children } => children,
                _ => return None,
            };
        }
        Some((siblings, *last))
    }

    pub fn graphic<'a>(&self, project: &'a Project) -> Option<&'a Graphic> {
        let (siblings, index) = self.siblings(project)?;
        siblings.get(index)
    }

    pub(super) fn graphic_mut<'a>(&self, project: &'a mut Project) -> Option<&'a mut Graphic> {
        let mut siblings = match self.owner {
            InputOwner::Shot(index) => &mut project.shots.get_mut(index)?.graphics,
            InputOwner::Overlay(index) => &mut project.overlays.get_mut(index)?.graphics,
            InputOwner::ProjectPicture => &mut project.graphics,
            _ => return None,
        };
        let (last, parents) = self.address.split_last()?;
        for &index in parents {
            siblings = match &mut siblings.get_mut(index)?.content {
                Content::Group { children } | Content::TransformGroup { children } => children,
                _ => return None,
            };
        }
        siblings.get_mut(*last)
    }
}

fn scopes(project: &Project, owner: InputOwner) -> Option<&[Graphic]> {
    Some(match owner {
        InputOwner::Shot(index) => &project.shots.get(index)?.graphics,
        InputOwner::Overlay(index) => &project.overlays.get(index)?.graphics,
        InputOwner::ProjectPicture => &project.graphics,
        _ => return None,
    })
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub(crate) struct LayerPose {
    #[serde(default)]
    pub position: [i32; 2],
    pub transform: Option<Transform>,
    pub channels: Option<PropertyChannels>,
}

impl LayerPose {
    pub fn from_authored(layer: &serde_json::Value) -> Result<Self> {
        Ok(Self::deserialize(layer)?)
    }

    pub fn of(layer: &Graphic) -> Self {
        Self {
            position: layer.position,
            transform: layer.transform,
            channels: layer.channels.clone(),
        }
    }

    pub fn put(&self, layer: &mut Graphic) {
        layer.position = self.position;
        layer.transform = self.transform;
        layer.channels.clone_from(&self.channels);
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct TransformPatch {
    poses: Vec<(LayerTarget, LayerPose)>,
    anchors: Vec<(LayerTarget, [i32; 2])>,
}

impl TransformPatch {
    pub fn new(mut targets: Vec<(LayerTarget, LayerPose)>) -> Self {
        targets.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        debug_assert!(targets.windows(2).all(|pair| pair[0].0 != pair[1].0));
        Self {
            poses: targets,
            anchors: Vec::new(),
        }
    }

    /// Text anchors use the label's whole-pixel position and retain their
    /// already prepared layout. Carry the same dependent placement as commit.
    pub fn with_anchors(mut self, project: &Project) -> Result<Self> {
        for (target, pose) in &self.poses {
            let (siblings, index) = target
                .siblings(project)
                .context("unknown transform scope")?;
            let layer = siblings.get(index).context("unknown transform layer")?;
            let delta: [i64; 2] = std::array::from_fn(|axis| {
                i64::from(pose.position[axis]) - i64::from(layer.position[axis])
            });
            if !matches!(layer.content, Content::Label { .. }) {
                continue;
            }
            let Some(name) = &layer.name else {
                continue;
            };
            let mut anchors = siblings
                .iter()
                .enumerate()
                .filter_map(|(index, sibling)| {
                    let anchor = sibling.text_anchor.as_ref()?;
                    (&anchor.target == name).then_some((index, anchor))
                })
                .peekable();
            if anchors.peek().is_none() {
                continue;
            }
            let mut label = layer.clone();
            pose.put(&mut label);
            ensure!(
                label.has_fixed_anchor_layout(),
                "text anchor target {name} needs a fixed local layout; place shared motion on its parent"
            );
            if delta == [0; 2] {
                continue;
            }
            for (index, anchor) in anchors {
                let old = anchor
                    .resolved_position()
                    .context("text anchor was not prepared")?;
                let mut next = old;
                for axis in 0..2 {
                    next[axis] = i32::try_from(i64::from(old[axis]) + delta[axis])
                        .context("text anchor exceeds coordinate range")?;
                }
                let mut target = target.clone();
                *target.address.last_mut().expect("a layer has an index") = index;
                self.anchors.push((target, next));
            }
        }
        self.anchors.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        Ok(self)
    }

    pub fn layer_transform<'a>(
        &'a self,
        layer: &'a Graphic,
        owner: InputOwner,
        address: &[usize],
    ) -> Option<LayerTransform<'a>> {
        fn field<'a, T>(
            entries: &'a [(LayerTarget, T)],
            owner: InputOwner,
            address: &[usize],
        ) -> Option<&'a T> {
            let index = entries
                .binary_search_by(|(target, _)| {
                    (target.owner, target.address.as_slice()).cmp(&(owner, address))
                })
                .ok()?;
            Some(&entries[index].1)
        }
        let pose = field(&self.poses, owner, address);
        let anchor = field(&self.anchors, owner, address);
        if pose.is_none() && anchor.is_none() {
            return None;
        }
        let (position, transform, channels) = match pose {
            Some(pose) => (pose.position, pose.transform, pose.channels.as_ref()),
            None => (layer.position, layer.transform, layer.channels.as_ref()),
        };
        let position = anchor
            .copied()
            .or_else(|| {
                layer
                    .text_anchor
                    .as_ref()
                    .and_then(|anchor| anchor.resolved_position())
            })
            .unwrap_or(position);
        Some(LayerTransform {
            position,
            transform,
            channels,
        })
    }

    /// Swap every pose with the project. Applying again restores the previous
    /// state, including the precise representation of unchanged channels.
    pub fn apply(&mut self, project: &mut Project) -> Result<()> {
        ensure!(
            self.poses
                .iter()
                .all(|(target, _)| target.graphic(project).is_some())
                && self.anchors.iter().all(|(target, _)| target
                    .graphic(project)
                    .and_then(|layer| layer.text_anchor.as_ref())
                    .and_then(|anchor| anchor.resolved_position())
                    .is_some()),
            "the artwork transform targets no longer match the running project"
        );
        for (target, pose) in &mut self.poses {
            let layer = target
                .graphic_mut(project)
                .expect("checked transform target");
            std::mem::swap(&mut layer.position, &mut pose.position);
            std::mem::swap(&mut layer.transform, &mut pose.transform);
            std::mem::swap(&mut layer.channels, &mut pose.channels);
        }
        for (target, position) in &mut self.anchors {
            let anchor = target
                .graphic_mut(project)
                .and_then(|layer| layer.text_anchor.as_mut())
                .and_then(|anchor| anchor.resolved_position_mut())
                .expect("checked prepared anchor");
            std::mem::swap(anchor, position);
        }
        Ok(())
    }
}
