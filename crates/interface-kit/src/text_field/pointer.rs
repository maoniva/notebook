use std::time::Duration;

use geometry::Point;
use host_contract::{
    HitKind, HostTime, InputOffset, InputSelection, PointerEvent, PointerKind, PointerPhase,
};

use crate::second_press::{CLICK_DISTANCE, PressAt};

use super::{
    Press, SelectingBy, TextField, TextFieldResponse, changed_by_the_field, editing, taken,
};

impl TextField {
    pub(super) fn take_pointer(
        &mut self,
        pointer: &PointerEvent,
        time: HostTime,
        double_click_interval: Duration,
    ) -> TextFieldResponse {
        match pointer.phase {
            PointerPhase::Down => {
                if !self.contains(pointer.position) {
                    return TextFieldResponse::default();
                }
                if self
                    .clear_rect()
                    .is_some_and(|clear| clear.contains(pointer.position))
                {
                    self.clear_held = true;
                    return taken();
                }
                if self.leaves_finger_to_platform(pointer) {
                    return taken();
                }
                let shift = pointer
                    .modifiers
                    .contains(host_contract::ModifierKey::Shift);
                self.press_text(pointer.position, (time, double_click_interval), shift)
            }
            PointerPhase::Move if self.dragging.is_some() => self.drag_to(pointer.position),
            PointerPhase::Up | PointerPhase::Cancel => {
                self.dragging = None;
                if std::mem::take(&mut self.clear_held) {
                    if self
                        .clear_rect()
                        .is_some_and(|clear| clear.contains(pointer.position))
                    {
                        self.set_text("", false);
                        return changed_by_the_field(true);
                    }
                    return taken();
                }
                TextFieldResponse::default()
            }
            PointerPhase::Move | PointerPhase::Enter | PointerPhase::Leave => {
                TextFieldResponse::default()
            }
        }
    }

    /// Whether `pointer` is a finger where the platform's selection gestures may take it, which the field then leaves the
    /// selection to.
    pub fn leaves_finger_to_platform(&self, pointer: &PointerEvent) -> bool {
        pointer.kind == PointerKind::Finger
            && self.platform_runs_selection_gestures()
            && self
                .hit_kind(pointer.position)
                .is_some_and(HitKind::lets_text_gestures_begin)
    }

    pub(super) fn press_text(
        &mut self,
        point: Point,
        (time, double_click_interval): (HostTime, Duration),
        shift: bool,
    ) -> TextFieldResponse {
        let at = PressAt { time, point };
        let follows = self
            .last_press
            .filter(|last| at.follows(last.at, double_click_interval, CLICK_DISTANCE));
        let selecting_by = match follows.map(|last| last.selecting_by) {
            None => SelectingBy::Character,
            Some(SelectingBy::Character) => SelectingBy::Word,
            Some(SelectingBy::Word | SelectingBy::Everything) => SelectingBy::Everything,
        };
        self.last_press = Some(Press { at, selecting_by });
        self.composing = None;
        let offset = self.offset_at_x(point.x);
        self.selection = match selecting_by {
            SelectingBy::Character if shift => InputSelection {
                anchor: self.selection.anchor,
                head: offset,
            },
            SelectingBy::Character => InputSelection {
                anchor: offset,
                head: offset,
            },
            SelectingBy::Word => {
                let word = editing::word_around(&self.text, offset.0);
                InputSelection {
                    anchor: InputOffset(word.start),
                    head: InputOffset(word.end),
                }
            }
            SelectingBy::Everything => InputSelection {
                anchor: InputOffset(0),
                head: InputOffset(self.text.len()),
            },
        };
        self.dragging = Some(selecting_by);
        changed_by_the_field(false)
    }

    fn drag_to(&mut self, point: Point) -> TextFieldResponse {
        if self.dragging != Some(SelectingBy::Character) {
            return taken();
        }
        let head = self.offset_at_x(point.x);
        if head == self.selection.head {
            return taken();
        }
        self.selection.head = head;
        changed_by_the_field(false)
    }
}
