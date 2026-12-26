use geometry::{WHOLE_SHARE, whole_count_nearest};
use host_contract::{HostRequest, HostTime, PointerEvent, PointerId, PointerKind, PointerPhase};
use interface_kit::Eased;

use super::NotebookShell;
use crate::theme::TEXT_FOLLOWS_KEYBOARD;

/// How far the text still is from where it goes once the on-screen keyboard is gone: what is left of the margins held
/// while it was up and of the room past the notebook view's end that keeps the viewport where it was.
///
/// A finger on the screen stops it where it is, and it goes on once the finger has let go.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct EasingText {
    margins: LeftToEase,
    room_past_end: LeftToEase,
    finger: Option<PointerId>,
}

impl EasingText {
    const fn is_over(&self) -> bool {
        self.margins.is_none() && self.room_past_end.is_none()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct LeftToEase {
    left: f64,
    easing: Option<Eased>,
}

impl LeftToEase {
    fn start(left: f64, time: HostTime) -> Self {
        Self {
            left,
            easing: Some(Eased::start(left, 0.0, time, TEXT_FOLLOWS_KEYBOARD)),
        }
    }

    const fn is_none(&self) -> bool {
        self.left <= 0.0
    }

    fn advance(&mut self, time: HostTime) {
        if self.is_none() {
            return;
        }
        match self.easing {
            Some(easing) => self.left = easing.value(time),
            None => *self = Self::start(self.left, time),
        }
    }
}

impl NotebookShell {
    pub(super) fn change_room_below_last_note(&mut self, time: HostTime) {
        let room = self.room_below_last_note();
        if let Some(view) = self.view.as_mut() {
            let past_end = view.set_room_below_last_note_keeping_viewport(room);
            self.easing_text.room_past_end = LeftToEase::start(f64::from(past_end), time);
        }
    }

    pub(super) fn hold_margins_while_keyboard_is_up(&mut self, keyboard_up: bool, time: HostTime) {
        let Some(view) = self.view.as_mut() else {
            return;
        };
        self.easing_text.margins = LeftToEase::default();
        if keyboard_up {
            view.hold_margins();
        } else {
            view.keep_share_of_held_margins(WHOLE_SHARE);
            if view.has_held_margins() {
                self.easing_text.margins = LeftToEase::start(1.0, time);
            }
        }
    }

    pub(super) fn ease_text(&mut self, time: HostTime) {
        let held_by_finger = self.easing_text.finger.is_some() || self.notebook_is_dragged();
        let Some(view) = self.view.as_mut().filter(|_| !self.easing_text.is_over()) else {
            return;
        };
        let EasingText {
            margins,
            room_past_end,
            ..
        } = &mut self.easing_text;
        if held_by_finger {
            margins.easing = None;
            room_past_end.easing = None;
            return;
        }
        if !margins.is_none() {
            margins.advance(time);
            view.keep_share_of_held_margins(whole_number(margins.left * f64::from(WHOLE_SHARE)));
        }
        if !room_past_end.is_none() {
            room_past_end.advance(time);
            view.set_room_past_end(whole_number(room_past_end.left));
        }
        self.ask_for_a_frame_while_text_eases();
    }

    pub(super) fn ask_for_a_frame_while_text_eases(&mut self) {
        if !self.easing_text.is_over() {
            self.requests.push(HostRequest::Frame);
        }
    }

    pub(super) fn follow_finger_with_easing_text(&mut self, pointer: &PointerEvent) {
        if pointer.kind != PointerKind::Finger {
            return;
        }
        let finger = &mut self.easing_text.finger;
        match pointer.phase {
            PointerPhase::Down => *finger = Some(pointer.pointer),
            PointerPhase::Up | PointerPhase::Cancel if *finger == Some(pointer.pointer) => {
                *finger = None;
            }
            _ => return,
        }
        self.ask_for_a_frame_while_text_eases();
    }
}

fn whole_number(left: f64) -> u32 {
    u32::try_from(whole_count_nearest(left)).unwrap_or(u32::MAX)
}
