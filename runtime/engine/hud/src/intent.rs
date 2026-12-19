//! Pointer-down decisions. The session supplies the resolved hit and applies the result.

/// Travel in logical screen pixels. The presenter preserves the peak when it coalesces input.
pub const DRAG_THRESHOLD: f64 = 4.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SceneHit {
    Empty,
    Selected,
    Other,
    Blocked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlHit {
    None,
    Body,
    Handle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Select {
    Keep,
    OnPress,
    OnTap,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drag {
    Handle,
    Move,
    MoveOrMarquee,
    Marquee,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Press {
    pub select: Select,
    pub drag: Drag,
}

pub fn press(control: ControlHit, scene: SceneHit, shift: bool, deep: bool, double: bool) -> Press {
    use ControlHit as C;
    use SceneHit as S;
    let (select, drag) = match (control, scene) {
        (C::Handle, _) => (Select::Keep, Drag::Handle),
        (_, S::Selected | S::Other) if deep => (Select::OnTap, Drag::Marquee),
        (_, S::Empty | S::Blocked) if deep => (Select::Keep, Drag::Marquee),
        (C::Body, S::Empty | S::Blocked) => (Select::Keep, Drag::Move),
        (C::Body, _) | (_, S::Selected) => (Select::OnTap, Drag::Move),
        (_, S::Other) if double => (Select::OnTap, Drag::Move),
        (_, S::Other) if shift => (Select::OnPress, Drag::Move),
        (_, S::Other) => (Select::OnPress, Drag::MoveOrMarquee),
        (_, S::Empty) if !shift => (Select::OnTap, Drag::Marquee),
        (_, S::Empty | S::Blocked) => (Select::Keep, Drag::Marquee),
    };
    Press { select, drag }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_real_handle_claims_the_press_even_when_deep_is_held() {
        assert_eq!(
            press(ControlHit::Handle, SceneHit::Other, false, true, false),
            Press {
                select: Select::Keep,
                drag: Drag::Handle
            }
        );
    }

    #[test]
    fn a_selected_target_can_toggle_or_narrow_only_if_the_press_stays_a_tap() {
        for shift in [false, true] {
            assert_eq!(
                press(ControlHit::None, SceneHit::Selected, shift, false, false),
                Press {
                    select: Select::OnTap,
                    drag: Drag::Move
                }
            );
        }
    }

    #[test]
    fn the_body_of_a_selection_can_move_even_when_another_layer_is_under_it() {
        assert_eq!(
            press(ControlHit::Body, SceneHit::Other, false, false, false),
            Press {
                select: Select::OnTap,
                drag: Drag::Move
            }
        );
    }

    #[test]
    fn deep_press_over_content_taps_or_marquees() {
        assert_eq!(
            press(ControlHit::Body, SceneHit::Selected, false, true, false),
            Press {
                select: Select::OnTap,
                drag: Drag::Marquee
            }
        );
    }

    #[test]
    fn a_new_target_selects_on_press_and_can_turn_into_a_drag() {
        assert_eq!(
            press(ControlHit::None, SceneHit::Other, false, false, false),
            Press {
                select: Select::OnPress,
                drag: Drag::MoveOrMarquee
            }
        );
    }

    #[test]
    fn empty_shift_press_preserves_the_baseline_for_an_additive_marquee() {
        assert_eq!(
            press(ControlHit::None, SceneHit::Empty, true, false, false),
            Press {
                select: Select::Keep,
                drag: Drag::Marquee
            }
        );
    }
}
