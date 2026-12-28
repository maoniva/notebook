use geometry::Point;
use host_contract::{
    HostEvent, HostEventKind, HostRequest, PointerButton, PointerEvent, PointerId, PointerPhase,
    TextInputRequest,
};

use crate::describing::ControlId;
use crate::kit_scroller::FINGER_DRAG_DISTANCE;
use crate::view_tree::kit_app::KitApp;

/// The platform's on-screen keyboard for the control that takes the text input: as the platform has it, since text
/// input started or the kit last asked for it, or put away with the text input the platform ended, which a tap on the
/// control brings back. A press on it is such a tap until it moves away.
#[derive(Clone, Copy)]
pub enum TakersKeyboard {
    AsThePlatformHasIt,
    PutAway,
    PutAwayAndPressed { pointer: PointerId, at: Point },
}

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) fn follow_takers_keyboard(&mut self, event: &HostEvent) {
        match &event.kind {
            HostEventKind::TextInputEnded => self.note_platform_ended_text_input(),
            HostEventKind::Pointer(pointer) => {
                self.raise_keyboard_after_a_tap_on_the_field(pointer);
            }
            _ => {}
        }
    }

    const fn note_platform_ended_text_input(&mut self) {
        if let Some(taker) = &mut self.text_input_taker {
            taker.keyboard = TakersKeyboard::PutAway;
        }
    }

    pub(super) fn note_press_on_field_without_keyboard(
        &mut self,
        pressed: ControlId,
        pointer: &PointerEvent,
    ) {
        if let Some(taker) = &mut self.text_input_taker
            && taker.control == pressed
            && !matches!(taker.keyboard, TakersKeyboard::AsThePlatformHasIt)
        {
            taker.keyboard = TakersKeyboard::PutAwayAndPressed {
                pointer: pointer.pointer,
                at: pointer.position,
            };
        }
    }

    fn raise_keyboard_after_a_tap_on_the_field(&mut self, pointer: &PointerEvent) {
        let Some(taker) = &mut self.text_input_taker else {
            return;
        };
        let TakersKeyboard::PutAwayAndPressed { pointer: held, at } = taker.keyboard else {
            return;
        };
        if held != pointer.pointer {
            return;
        }
        let moved_away = [pointer.position.x - at.x, pointer.position.y - at.y]
            .into_iter()
            .any(|moved| moved.abs() >= FINGER_DRAG_DISTANCE);
        match pointer.phase {
            PointerPhase::Up if !moved_away && pointer.button == Some(PointerButton::Primary) => {
                taker.keyboard = TakersKeyboard::AsThePlatformHasIt;
                self.requests
                    .request(HostRequest::TextInput(TextInputRequest::RaiseKeyboard));
            }
            PointerPhase::Up | PointerPhase::Cancel => taker.keyboard = TakersKeyboard::PutAway,
            _ if moved_away => taker.keyboard = TakersKeyboard::PutAway,
            _ => {}
        }
    }
}
