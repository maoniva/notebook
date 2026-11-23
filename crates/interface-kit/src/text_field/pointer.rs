use std::time::Duration;

use geometry::Point;
use host_contract::{HostTime, InputOffset, InputSelection, PointerEvent, PointerPhase};

use super::{
    CLICK_DISTANCE, Press, SelectingBy, TextField, TextFieldResponse, changed_by_the_field,
    editing, taken,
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

    pub(super) fn press_text(
        &mut self,
        point: Point,
        (time, double_click_interval): (HostTime, Duration),
        shift: bool,
    ) -> TextFieldResponse {
        let follows = self.last_press.filter(|last| {
            time.0.saturating_sub(last.time.0) <= double_click_interval
                && (point.x - last.point.x).abs() <= CLICK_DISTANCE
                && (point.y - last.point.y).abs() <= CLICK_DISTANCE
        });
        let selecting_by = match follows.map(|last| last.selecting_by) {
            None => SelectingBy::Character,
            Some(SelectingBy::Character) => SelectingBy::Word,
            Some(SelectingBy::Word | SelectingBy::Everything) => SelectingBy::Everything,
        };
        self.last_press = Some(Press {
            time,
            point,
            selecting_by,
        });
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
