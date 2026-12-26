//! Map the inspector's film frame to the scalar owner's exact NCF clock.
use super::{NumberProperty, child_address, numeric_target};
use crate::{
    editor::{EditResult, EditorError, EditorSession, KeyState, LayerRef, Target},
    model::Easing,
};
use nothing_format::ncf::{
    ExactTime, FrameRate, Sample, ScalarAnimationEdit, UnqualifiedAttributes, frame_time, node_at,
    placement, scalar_keyframes, scene_rate,
};
use roxmltree::Node;
use serde_json::{Value, json};

pub(super) fn track_count(owner: Node, name: &str) -> usize {
    owner
        .children()
        .filter(|node| {
            node.has_tag_name("animate")
                && node.unqualified_attribute("attributeName") == Some(name)
        })
        .count()
}

pub(super) struct Clock {
    project_rate: FrameRate,
    rate: Option<FrameRate>,
    /// The local time seen at film frame zero.
    zero: ExactTime,
    /// The intersection of active cuts, in film seconds.
    range: [ExactTime; 2],
    enabled: bool,
}

impl Clock {
    fn film_time(&self, frame: i64) -> ExactTime {
        ExactTime::from_integer(frame.into()) / &self.project_rate
    }

    fn at(&self, frame: i64) -> ExactTime {
        &self.zero + self.film_time(frame)
    }

    fn film_frame(&self, time: &ExactTime) -> Option<i64> {
        let frame = (time - &self.zero) * &self.project_rate;
        // Only exact addresses that the host can round-trip identify keys.
        if !frame.is_integer() {
            return None;
        }
        let frame: i64 = frame.to_integer().try_into().ok()?;
        (frame.unsigned_abs() <= 9_007_199_254_740_991).then_some(frame)
    }

    pub(super) fn project_rate(&self) -> &FrameRate {
        &self.project_rate
    }

    pub(super) fn shows(&self, frame: u32) -> bool {
        let time = self.film_time(i64::from(frame));
        self.enabled && self.range[0] <= time && time < self.range[1]
    }

    pub(super) fn edit_time(&self, frame: u32) -> Result<ExactTime, EditorError> {
        if !self.shows(frame) {
            return Err(EditorError::new(
                "notEditable",
                format!("the layer does not show at frame {frame}"),
            ));
        }
        Ok(self.at(i64::from(frame)))
    }

    pub(super) fn guards(&self, frame: u32) -> [ExactTime; 2] {
        let frame = i64::from(frame);
        [self.at(frame - 1), self.at(frame + 1)]
    }

    pub(super) fn visible_end(&self) -> ExactTime {
        &self.range[1] + &self.zero
    }

    pub(super) fn covering_frames(&self, start: &ExactTime, end: &ExactTime) -> [u32; 2] {
        let first = (&self.range[0] * &self.project_rate).ceil();
        let last = (&self.range[1] * &self.project_rate).ceil();
        let start = ((start - &self.zero) * &self.project_rate)
            .floor()
            .clamp(first.clone(), last.clone());
        let end = (((end - &self.zero) * &self.project_rate).ceil()
            + ExactTime::from_integer(1.into()))
        .clamp(first, last);
        [start, end].map(|time| time.to_integer().try_into().unwrap_or(0))
    }

    pub(super) fn scalar_keys(
        &self,
        owner: Node,
        name: &str,
    ) -> Result<Vec<nothing_format::ncf::ScalarKeyframe>, EditorError> {
        let rate = self.rate.as_ref().unwrap_or(&self.project_rate);
        scalar_keyframes(owner, name, rate).map_err(EditorError::operation)
    }

    pub(super) fn sample_exact(
        &self,
        owner: Node,
        property: NumberProperty,
        time: &ExactTime,
    ) -> Result<f64, EditorError> {
        Sample {
            time: Some(time),
            rate: self.rate.as_ref(),
            tracks: None,
        }
        .scalar(owner, property.name, property.default)
        .map_err(EditorError::operation)
    }

    pub(super) fn sample(
        &self,
        owner: Node,
        property: NumberProperty,
        frame: u32,
    ) -> Result<f64, EditorError> {
        let first = (&self.range[0] * &self.project_rate).ceil();
        let last = (&self.range[1] * &self.project_rate).ceil() - ExactTime::from_integer(1.into());
        let time = (first <= last).then(|| {
            let film = ExactTime::from_integer(frame.into()).clamp(first, last);
            &self.zero + film / &self.project_rate
        });
        Sample {
            time: time.as_ref(),
            rate: self.rate.as_ref(),
            tracks: None,
        }
        .scalar(owner, property.name, property.default)
        .map_err(EditorError::operation)
    }

    pub(super) fn keys(&self, owner: Node, name: &str) -> Result<Vec<KeyState>, EditorError> {
        let rate = self.rate.as_ref().unwrap_or(&self.project_rate);
        let keys = scalar_keyframes(owner, name, rate).map_err(EditorError::operation)?;
        Ok(keys
            .into_iter()
            .filter_map(|key| {
                Some(KeyState {
                    frame: self.film_frame(&key.time)?,
                    value: json!(key.value),
                    easing: key.easing.unwrap_or(Easing::Hold).wire(),
                })
            })
            .collect())
    }

    pub(super) fn outgoing_key_frame(
        &self,
        owner: Node,
        name: &str,
        frame: u32,
    ) -> Result<Option<i64>, EditorError> {
        if !self.shows(frame) {
            return Ok(None);
        }
        let time = self.at(i64::from(frame));
        Sample {
            time: Some(&time),
            rate: self.rate.as_ref(),
            tracks: None,
        }
        .outgoing_key(owner, name)
        .map(|key| key.and_then(|time| self.film_frame(&time)))
        .map_err(EditorError::operation)
    }
}

impl EditorSession {
    pub(super) fn ncf_clock(&self, layer: &LayerRef, owner: Node) -> Result<Clock, EditorError> {
        let inspection = self.inspection();
        let row = inspection
            .placement(&layer.occurrence)
            .ok_or_else(|| EditorError::new("invalidTarget", "unknown scene placement"))?;
        let fps = inspection.fps;
        let film = |frame| frame_time(frame, fps.0, fps.1);
        let mut zero = film(row.inpoint) - film(row.project[0]);
        let mut range = row.project.map(film);
        let rate = scene_rate(owner.document().root_element()).map_err(EditorError::operation)?;
        let sequences: Vec<_> = owner
            .ancestors()
            .filter(|node| node.has_tag_name("sequence"))
            .collect();
        for sequence in sequences.into_iter().rev() {
            let rate = rate.as_ref().ok_or_else(|| {
                EditorError::new("operationFailed", "NCF sequence needs a frame-rate")
            })?;
            let cut = placement(sequence, rate).map_err(EditorError::operation)?;
            let begin = &cut.begin - &zero;
            let end = &begin + &cut.duration;
            let [outer_start, outer_end] = range;
            range = [outer_start.max(begin), outer_end.min(end)];
            // The sequence contributes only inside its aperture. Its own
            // properties still use the parent clock, unlike its children.
            if sequence != owner {
                zero += cut.source_start - cut.begin;
            }
        }
        Ok(Clock {
            project_rate: frame_time(1, fps.1, fps.0),
            rate,
            zero,
            range,
            enabled: row.enabled,
        })
    }

    pub(in crate::editor) fn set_keyed(
        &mut self,
        layer: LayerRef,
        name: &str,
        keyed: bool,
        frame: u32,
    ) -> Result<EditResult, EditorError> {
        self.frame_in_project(frame)?;
        self.change_animation(&layer, name, |clock, owner, property| {
            let tracks = track_count(owner, name);
            if keyed == (tracks == 1) {
                return Ok(None);
            }
            let value = clock.sample(owner, property, frame)?;
            if !keyed {
                return Ok(Some(ScalarAnimationEdit::Disable(value)));
            }
            let at = clock.edit_time(frame)?;
            // The Level 1 minimum is two distinct keys. The companion keeps
            // the value constant and avoids extending an existing cut when
            // the playhead is already on that cut's final visible frame.
            let next = i64::from(frame) + 1;
            let companion = match (
                u32::try_from(next)
                    .ok()
                    .is_some_and(|next| clock.shows(next)),
                frame.checked_sub(1),
            ) {
                (false, Some(before)) if clock.shows(before) => i64::from(before),
                _ => next,
            };
            Ok(Some(ScalarAnimationEdit::Enable {
                at,
                companion: clock.at(companion),
                value,
            }))
        })
    }

    pub(in crate::editor) fn move_key(
        &mut self,
        layer: LayerRef,
        name: &str,
        frame: i64,
        to: i64,
    ) -> Result<EditResult, EditorError> {
        self.change_animation(&layer, name, |clock, owner, _| {
            last_key(clock, owner, name, frame)?;
            Ok(Some(ScalarAnimationEdit::Move {
                from: clock.at(frame),
                to: clock.at(to),
            }))
        })
    }

    pub(in crate::editor) fn remove_key(
        &mut self,
        layer: LayerRef,
        name: &str,
        frame: i64,
    ) -> Result<EditResult, EditorError> {
        self.change_animation(&layer, name, |clock, owner, _| {
            last_key(clock, owner, name, frame)?;
            Ok(Some(ScalarAnimationEdit::Remove(clock.at(frame))))
        })
    }

    pub(in crate::editor) fn set_easing(
        &mut self,
        layer: LayerRef,
        name: &str,
        frame: i64,
        wire: &Value,
    ) -> Result<EditResult, EditorError> {
        let easing = Easing::from_wire(wire).ok_or_else(|| {
            EditorError::new(
                "invalidValue",
                "Expected a named easing or a cubic of four numbers.",
            )
        })?;
        easing
            .check()
            .map_err(|error| EditorError::new("invalidValue", error))?;
        self.change_animation(&layer, name, |clock, owner, _| {
            if last_key(clock, owner, name, frame)? {
                return Err(EditorError::new(
                    "notEditable",
                    "The last key has no outgoing segment.",
                ));
            }
            Ok(Some(ScalarAnimationEdit::Ease {
                at: clock.at(frame),
                easing,
            }))
        })
    }

    fn change_animation(
        &mut self,
        layer: &LayerRef,
        name: &str,
        edit: impl FnOnce(
            &Clock,
            Node,
            NumberProperty,
        ) -> Result<Option<ScalarAnimationEdit>, EditorError>,
    ) -> Result<EditResult, EditorError> {
        if !self.valid_target(&Target::Layer {
            layer: layer.clone(),
        }) {
            return Err(EditorError::new("invalidTarget", "unknown target"));
        }
        let document = self.ncf_document(&layer.occurrence).ok_or_else(|| {
            EditorError::new("notEditable", "the occurrence does not place an NCF scene")
        })?;
        let xml = document.xml();
        let owner = node_at(&xml, &layer.layers).map_err(EditorError::operation)?;
        let (target, property) = numeric_target(owner, name, self.ncf_viewport(document)?)?;
        if track_count(target, name) > 1 {
            return Err(EditorError::new(
                "notEditable",
                "This property has multiple NCF animation tracks.",
            ));
        }
        let clock = self.ncf_clock(layer, owner)?;
        let Some(edit) = edit(&clock, target, property)? else {
            return Ok(self.result(None));
        };
        let elements = if owner == target {
            layer.layers.clone()
        } else {
            child_address(&layer.layers, target)
        };
        let patched = document
            .edit_scalar_animation(&elements, name, clock.project_rate(), edit)
            .map_err(EditorError::operation)?;
        if patched.source() == document.source() {
            return Ok(self.result(None));
        }
        self.commit_ncf_document(patched)
    }
}

fn last_key(clock: &Clock, owner: Node, name: &str, frame: i64) -> Result<bool, EditorError> {
    let rate = clock.rate.as_ref().unwrap_or(&clock.project_rate);
    let keys = scalar_keyframes(owner, name, rate).map_err(EditorError::operation)?;
    let at = clock.at(frame);
    keys.iter()
        .find(|key| key.time == at)
        .map(|key| key.easing.is_none())
        .ok_or_else(|| {
            EditorError::new("unknownKey", format!("{name} has no key at frame {frame}"))
        })
}
