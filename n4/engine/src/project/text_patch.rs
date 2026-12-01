//! A draft title replaces the runtime paragraph for one private picture.
use super::{Project, transform_patch::LayerTarget};
use crate::{
    graphics::{Content, LabelText, TextAnimator, text_anchor_position},
    render::text::ShapedLabel,
};
use anyhow::{Context, Result, ensure};
use std::sync::Arc;

pub(crate) struct TextPreview {
    pub targets: Arc<[LayerTarget]>,
    pub text: String,
    pub shape: Arc<ShapedLabel>,
}

struct Copy {
    target: LayerTarget,
    text: LabelText,
    type_on: Option<Vec<(u32, Option<u32>)>>,
    animators: Vec<TextAnimator>,
}

pub(crate) struct TextPatch {
    copies: Vec<Copy>,
    anchors: Vec<(LayerTarget, [i32; 2])>,
}

impl TextPreview {
    pub(crate) fn prepare(&self, project: &Project) -> Result<TextPatch> {
        let mut copies = Vec::new();
        let mut anchors = Vec::new();
        for target in &*self.targets {
            let (siblings, index) = target.siblings(project).context("unknown text scope")?;
            let label = siblings.get(index).context("unknown text layer")?;
            ensure!(
                matches!(label.content, Content::Label { .. }),
                "unknown text layer"
            );
            copies.push(Copy {
                target: target.clone(),
                text: LabelText::Plain(self.text.clone()),
                type_on: None,
                animators: Vec::new(),
            });
            for (index, sibling) in siblings.iter().enumerate() {
                let Some(anchor) = sibling
                    .text_anchor
                    .as_ref()
                    .filter(|anchor| label.name.as_deref() == Some(anchor.target.as_str()))
                else {
                    continue;
                };
                ensure!(
                    anchor.resolved_position().is_some(),
                    "unprepared text anchor"
                );
                let mut target = target.clone();
                *target
                    .address
                    .last_mut()
                    .expect("a text layer has an index") = index;
                let position = text_anchor_position(
                    label.position,
                    sibling.position,
                    anchor.point,
                    &self.shape.metrics,
                )?;
                anchors.push((target, position));
            }
        }
        Ok(TextPatch { copies, anchors })
    }
}

impl TextPatch {
    pub(crate) fn swap(&mut self, project: &mut Project) {
        for copy in &mut self.copies {
            let graphic = copy
                .target
                .graphic_mut(project)
                .expect("prepared text target");
            let Content::Label { text, .. } = &mut graphic.content else {
                unreachable!("prepared text layer")
            };
            std::mem::swap(text, &mut copy.text);
            std::mem::swap(&mut graphic.type_on, &mut copy.type_on);
            std::mem::swap(&mut graphic.text_animators, &mut copy.animators);
        }
        for (target, position) in &mut self.anchors {
            let anchor = target
                .graphic_mut(project)
                .and_then(|graphic| graphic.text_anchor.as_mut())
                .and_then(|anchor| anchor.resolved_position_mut())
                .expect("prepared text anchor");
            std::mem::swap(anchor, position);
        }
    }
}
