//! Bind normalized viewport gestures to the sampled editor scene and its edit transactions.

use super::{
    EditResult, EditorError, EditorSession, Handle, HandleKind, Target, geometry, screen_pixel,
    selection::{self, Bookmark, TargetMode},
};
use n4_editor_hud::intent::{self, ControlHit, Drag, SceneHit, Select};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
#[serde(tag = "phase", rename_all = "camelCase")]
pub enum Input {
    Down {
        pointer: u32,
        point: [f64; 2],
        pixel: f64,
        time: f64,
        #[serde(default)]
        shift: bool,
        #[serde(default)]
        deep: bool,
        #[serde(default)]
        alt: bool,
        #[serde(default, rename = "skipTextEdit")]
        skip_text_edit: bool,
    },
    Move {
        pointer: u32,
        point: [f64; 2],
        travel: f64,
        #[serde(default)]
        shift: bool,
        #[serde(default)]
        alt: bool,
        #[serde(default)]
        samples: Vec<Sample>,
    },
    Up {
        pointer: u32,
        point: [f64; 2],
        travel: f64,
        time: f64,
        #[serde(default)]
        shift: bool,
        #[serde(default)]
        alt: bool,
        #[serde(default)]
        samples: Vec<Sample>,
    },
    Cancel {
        pointer: u32,
    },
    Hover {
        point: [f64; 2],
        pixel: f64,
        #[serde(default)]
        deep: bool,
        #[serde(default)]
        alt: bool,
    },
    Leave,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pointer: u32,
    kind: &'static str,
    marquee_on_drag: bool,
    drag_threshold: f64,
}

pub(super) struct Gesture {
    pointer: u32,
    frame: u32,
    revision: u64,
    pub(super) selection_before: Bookmark,
    mode: Mode,
}

enum Mode {
    Pending(Pending),
    Marquee { additive: bool },
    Transform { last: Sample },
    HeldSelection,
}

struct Pending {
    start: Sample,
    pixel: f64,
    raw: Option<Target>,
    target: Option<Target>,
    select_on_tap: bool,
    double: bool,
    skip_text_edit: bool,
    deep: bool,
    drag: PendingDrag,
}

enum PendingDrag {
    Move,
    Marquee,
    KeepSelection,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
pub struct Sample {
    point: [f64; 2],
    #[serde(default)]
    shift: bool,
    #[serde(default)]
    alt: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum MeasureTo {
    Hover(u32),
    Frame(u32),
}

pub(super) struct Tap {
    target: Target,
    revision: u64,
    frame: u32,
    point: [f64; 2],
    time: f64,
}

impl Gesture {
    pub(super) fn state(&self) -> State {
        let kind = match self.mode {
            Mode::Pending(_) | Mode::HeldSelection => "pending",
            Mode::Marquee { .. } => "marquee",
            Mode::Transform { .. } => "transform",
        };
        State {
            pointer: self.pointer,
            kind,
            drag_threshold: intent::DRAG_THRESHOLD,
            marquee_on_drag: matches!(
                self.mode,
                Mode::Pending(Pending {
                    drag: PendingDrag::Marquee,
                    ..
                }) | Mode::Marquee { .. }
            ),
        }
    }
}

impl EditorSession {
    pub(super) fn viewport_input(
        &mut self,
        revision: u64,
        frame: u32,
        input: Input,
    ) -> Result<EditResult, EditorError> {
        self.frame_in_project(frame)?;
        match input {
            Input::Down {
                pointer,
                point,
                pixel,
                time,
                shift,
                deep,
                alt,
                skip_text_edit,
            } => {
                check_point(point)?;
                screen_pixel(Some(pixel))?;
                check_nonnegative(time)?;
                self.viewport_down(
                    revision,
                    frame,
                    pointer,
                    point,
                    pixel,
                    time,
                    shift,
                    deep,
                    alt,
                    skip_text_edit,
                )?;
            }
            Input::Move {
                pointer,
                point,
                travel,
                shift,
                alt,
                samples,
            } => {
                check_point(point)?;
                check_samples(&samples)?;
                check_nonnegative(travel)?;
                return self.viewport_step(
                    revision,
                    frame,
                    pointer,
                    Sample { point, shift, alt },
                    &samples,
                    travel,
                    None,
                );
            }
            Input::Up {
                pointer,
                point,
                travel,
                time,
                shift,
                alt,
                samples,
            } => {
                check_point(point)?;
                check_samples(&samples)?;
                check_nonnegative(travel)?;
                check_nonnegative(time)?;
                return self.viewport_step(
                    revision,
                    frame,
                    pointer,
                    Sample { point, shift, alt },
                    &samples,
                    travel,
                    Some(time),
                );
            }
            Input::Cancel { pointer } => {
                if self.viewport_matches(revision, frame, pointer) {
                    let gesture = self
                        .viewport_gesture
                        .take()
                        .expect("matched viewport gesture");
                    self.discard_transform();
                    self.cancel_marquee();
                    self.hud_version += 1;
                    self.restore_selection(&gesture.selection_before);
                }
            }
            Input::Hover {
                point,
                pixel,
                deep,
                alt,
            } => {
                check_point(point)?;
                screen_pixel(Some(pixel))?;
                if self.viewport_gesture.is_none() {
                    self.viewport_hover(frame, point, pixel, deep, alt)?;
                }
            }
            Input::Leave => {
                if self.viewport_gesture.is_none() {
                    self.change_hover(None);
                    self.set_handle(None);
                    self.change_measurement(None);
                }
            }
        }
        Ok(self.result(None))
    }

    pub(super) fn reset_viewport_input(&mut self) {
        self.change_measurement(None);
        self.discard_transform();
        self.set_handle(None);
        if let Some(gesture) = self.viewport_gesture.take() {
            self.hud_version += 1;
            self.restore_selection(&gesture.selection_before);
        }
        self.viewport_tap = None;
    }

    fn viewport_matches(&self, revision: u64, frame: u32, pointer: u32) -> bool {
        self.viewport_gesture.as_ref().is_some_and(|held| {
            held.revision == revision && held.frame == frame && held.pointer == pointer
        })
    }

    fn viewport_pick(
        &self,
        frame: u32,
        point: [f64; 2],
        pixel: f64,
    ) -> Result<(Option<Target>, bool), EditorError> {
        let hit = geometry::viewport_hit(
            self.project(),
            self.inspection(),
            self.geometry_assets(),
            frame,
            point,
            pixel,
        )
        .map_err(EditorError::operation)?;
        let target = hit
            .hits
            .into_iter()
            .next()
            .map(|layer| Target::Layer { layer })
            .or_else(|| {
                hit.fallback_placement
                    .map(|occurrence| Target::Placement { occurrence })
            });
        Ok((target, hit.indeterminate))
    }

    fn viewport_target(&self, raw: &Option<Target>, mode: TargetMode) -> Option<Target> {
        match raw {
            Some(Target::Layer { layer }) => Some(Target::Layer {
                layer: selection::resolve_layer(layer.clone(), &self.selections, mode),
            }),
            _ => raw.clone(),
        }
    }

    fn viewport_hover(
        &mut self,
        frame: u32,
        point: [f64; 2],
        pixel: f64,
        deep: bool,
        alt: bool,
    ) -> Result<(), EditorError> {
        let handle = self
            .handle_at(frame, point, Some(pixel))?
            .filter(|handle| !deep || handle.kind != HandleKind::Move);
        self.set_handle(handle);
        let (raw, blocked) = self.viewport_pick(frame, point, pixel)?;
        let mode = if deep {
            TargetMode::Deepest
        } else {
            TargetMode::Focus
        };
        let target = self.viewport_target(&raw, mode);
        let in_picture = point
            .into_iter()
            .zip(self.project().size)
            .all(|(p, span)| (0. ..f64::from(span)).contains(&p));
        let measure = if alt {
            match &target {
                Some(Target::Layer { layer }) if !self.layer_selected(layer) => {
                    Some(MeasureTo::Hover(frame))
                }
                Some(Target::Layer { .. }) => None,
                _ if in_picture && !blocked => Some(MeasureTo::Frame(frame)),
                _ => None,
            }
        } else {
            None
        };
        let hovered = match target {
            Some(Target::Layer { layer }) if !self.layer_selected(&layer) => Some((frame, layer)),
            _ => None,
        };
        self.change_hover(hovered);
        self.change_measurement(measure);
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn viewport_down(
        &mut self,
        revision: u64,
        frame: u32,
        pointer: u32,
        point: [f64; 2],
        pixel: f64,
        time: f64,
        shift: bool,
        deep: bool,
        alt: bool,
        skip_text_edit: bool,
    ) -> Result<(), EditorError> {
        if self.viewport_gesture.is_some() {
            return Ok(());
        }
        self.no_placement_move()?;
        self.set_playhead(frame)?;
        self.discard_transform();
        self.cancel_marquee();
        self.change_measurement(None);
        let selection_before = self.selection_bookmark();
        let previous_tap = self.viewport_tap.take();
        let start = Sample { point, shift, alt };
        let handle = self.handle_at(frame, point, Some(pixel))?;
        let mode = match handle {
            Some(handle) if handle.kind != HandleKind::Move => {
                // A resolved resize or rotate control owns the press immediately.
                // Artwork picking and the drag threshold apply to the body instead.
                if self.begin_held_transform(
                    frame,
                    point,
                    handle,
                    selection_before.clone(),
                    Some(pixel),
                ) {
                    Mode::Transform { last: start }
                } else {
                    Mode::HeldSelection
                }
            }
            handle => {
                let control = if handle.is_some() {
                    ControlHit::Body
                } else {
                    ControlHit::None
                };
                self.viewport_pending(
                    frame,
                    revision,
                    pixel,
                    time,
                    deep,
                    skip_text_edit,
                    start,
                    previous_tap,
                    control,
                )?
            }
        };
        self.change_hover(None);
        self.viewport_gesture = Some(Gesture {
            pointer,
            frame,
            revision,
            selection_before,
            mode,
        });
        self.hud_version += 1;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn viewport_pending(
        &mut self,
        frame: u32,
        revision: u64,
        pixel: f64,
        time: f64,
        deep: bool,
        skip_text_edit: bool,
        start: Sample,
        previous_tap: Option<Tap>,
        control: ControlHit,
    ) -> Result<Mode, EditorError> {
        let Sample { point, shift, .. } = start;
        let (raw, blocked) = self.viewport_pick(frame, point, pixel)?;
        let target_mode = if deep {
            TargetMode::Deepest
        } else {
            TargetMode::Focus
        };
        let target = self.viewport_target(&raw, target_mode);
        let double = !shift
            && !deep
            && raw.as_ref().is_some_and(|raw| {
                previous_tap.is_some_and(|tap| {
                    tap.target == *raw
                        && tap.revision == revision
                        && tap.frame == frame
                        && (0. ..=350.).contains(&(time - tap.time))
                        && (point[0] - tap.point[0]).hypot(point[1] - tap.point[1])
                            <= intent::DRAG_THRESHOLD * pixel
                })
            });
        let scene = match &target {
            Some(target) if self.selections.contains(target) => SceneHit::Selected,
            Some(_) => SceneHit::Other,
            None if blocked => SceneHit::Blocked,
            None => SceneHit::Empty,
        };
        let decision = intent::press(control, scene, shift, deep, double);
        if decision.select == Select::OnPress {
            self.change_selection(selection::tap_selection(
                &self.selections,
                target.clone(),
                shift,
            ));
        }
        let drag = match decision.drag {
            Drag::Move | Drag::MoveOrMarquee if self.can_move_selection(frame) => PendingDrag::Move,
            Drag::Move => PendingDrag::KeepSelection,
            Drag::Marquee | Drag::MoveOrMarquee => PendingDrag::Marquee,
            Drag::Handle => unreachable!("transform handles claim the press before picking"),
        };
        Ok(Mode::Pending(Pending {
            start,
            pixel,
            raw,
            target,
            select_on_tap: decision.select == Select::OnTap,
            double,
            skip_text_edit,
            deep,
            drag,
        }))
    }

    fn viewport_step(
        &mut self,
        revision: u64,
        frame: u32,
        pointer: u32,
        sample: Sample,
        samples: &[Sample],
        travel: f64,
        released: Option<f64>,
    ) -> Result<EditResult, EditorError> {
        if !self.viewport_matches(revision, frame, pointer) {
            return Ok(self.result(None));
        }
        let mut gesture = self
            .viewport_gesture
            .take()
            .expect("matched viewport gesture");
        let before = gesture.state().kind;
        if let Mode::Pending(pending) = gesture.mode {
            if travel < intent::DRAG_THRESHOLD {
                let feedback = if let Some(time) = released {
                    let feedback = self.viewport_click(pending, revision, frame, time);
                    if self.text_edit.is_none() {
                        self.remember_selection(gesture.selection_before);
                    }
                    self.hud_version += 1;
                    feedback
                } else {
                    gesture.mode = Mode::Pending(pending);
                    self.viewport_gesture = Some(gesture);
                    None
                };
                let mut result = self.result(None);
                result.feedback = feedback;
                return Ok(result);
            }
            gesture.mode = match pending.drag {
                PendingDrag::Marquee => {
                    self.begin_marquee(frame, pending.start.point, Some(0.), None)?;
                    Mode::Marquee {
                        additive: pending.start.shift,
                    }
                }
                PendingDrag::Move => {
                    let handle = Handle {
                        kind: HandleKind::Move,
                        edge: [0; 2],
                        angle: 0.,
                    };
                    if self.begin_held_transform(
                        frame,
                        pending.start.point,
                        handle,
                        gesture.selection_before.clone(),
                        Some(pending.pixel),
                    ) {
                        Mode::Transform {
                            last: pending.start,
                        }
                    } else {
                        Mode::HeldSelection
                    }
                }
                PendingDrag::KeepSelection => Mode::HeldSelection,
            };
        }
        if let Mode::Transform { last } = &mut gesture.mode {
            let mut apply = |sample: Sample| {
                if *last != sample {
                    self.apply_transform_step(sample.point, sample.shift, sample.alt)?;
                    *last = sample;
                }
                Ok(())
            };
            for &sample in samples {
                // Preserve an ordered turn through a transiently invalid pose.
                let _ = apply(sample);
            }
            let step = apply(sample);
            if released.is_some() {
                if let Err(error) = step {
                    self.discard_transform();
                    return Err(error);
                }
                return self.finish_transform();
            }
            self.viewport_gesture = Some(gesture);
            step?;
            self.poll_transform_preview();
            return Ok(self.result(None));
        }
        let step = match &mut gesture.mode {
            Mode::Marquee { additive } => {
                self.viewport_marquee(sample.point, &gesture.selection_before.targets, *additive)
            }
            _ => Ok(()),
        };

        if released.is_some() {
            match gesture.mode {
                Mode::Marquee { .. } => {
                    self.cancel_marquee();
                    if let Err(error) = step {
                        self.restore_selection(&gesture.selection_before);
                        return Err(error);
                    }
                }
                _ => {}
            }
            self.remember_selection(gesture.selection_before);
            self.hud_version += 1;
        } else {
            if gesture.state().kind != before {
                self.hud_version += 1;
            }
            self.viewport_gesture = Some(gesture);
            step?;
        }
        Ok(self.result(None))
    }

    fn viewport_click(
        &mut self,
        pending: Pending,
        revision: u64,
        frame: u32,
        time: f64,
    ) -> Option<super::EditorFeedback> {
        if pending.double
            && !pending.skip_text_edit
            && let Some(Target::Layer { layer }) = &pending.raw
            && self.selections.as_slice()
                == [Target::Layer {
                    layer: layer.clone(),
                }]
            && let Ok(result) = self.begin_text_edit(frame, Some(layer.clone()))
        {
            return result.feedback;
        }
        if pending.select_on_tap {
            let target = if pending.double {
                self.viewport_target(&pending.raw, TargetMode::Drill)
            } else {
                pending.target
            };
            self.change_selection(selection::tap_selection(
                &self.selections,
                target,
                pending.start.shift,
            ));
        }
        if !pending.start.shift && !pending.deep && !pending.double {
            self.viewport_tap = pending.raw.map(|target| Tap {
                target,
                revision,
                frame,
                point: pending.start.point,
                time,
            });
        }
        None
    }

    fn viewport_marquee(
        &mut self,
        point: [f64; 2],
        baseline: &[Target],
        additive: bool,
    ) -> Result<(), EditorError> {
        let previous = self.marquee.and_then(super::Marquee::bounds);
        self.update_marquee(point)?;
        let Some(gesture) = self.marquee else {
            return Ok(());
        };
        let Some(area) = gesture.bounds().filter(|area| Some(*area) != previous) else {
            return Ok(());
        };
        let layers = geometry::marquee_hits(
            self.project(),
            self.inspection(),
            self.geometry_assets(),
            gesture.frame,
            area,
        )
        .map_err(EditorError::operation)?;
        self.replace_selection(selection::marquee_selection(layers, baseline, additive));
        Ok(())
    }
}

fn check_point(point: [f64; 2]) -> Result<(), EditorError> {
    if point.into_iter().all(f64::is_finite) {
        Ok(())
    } else {
        Err(EditorError::new(
            "invalidRequest",
            "pointer coordinates must be finite",
        ))
    }
}

fn check_samples(samples: &[Sample]) -> Result<(), EditorError> {
    if samples.len() > 128 {
        return Err(EditorError::new(
            "invalidRequest",
            "a pointer batch holds up to 128 samples",
        ));
    }
    samples
        .iter()
        .try_for_each(|sample| check_point(sample.point))
}

fn check_nonnegative(value: f64) -> Result<(), EditorError> {
    if value.is_finite() && value >= 0. {
        Ok(())
    } else {
        Err(EditorError::new(
            "invalidRequest",
            "pointer travel and time must be finite and nonnegative",
        ))
    }
}
