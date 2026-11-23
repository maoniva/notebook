use host_contract::{HostTime, PointerButton, PointerEvent, PointerKind, PointerPhase};

use super::{HeldRow, List, ListActivation, ListResponse};

impl List {
    /// Takes a pointer's event into `response`, answering whether it was the list's.
    pub(super) fn take_pointer(
        &mut self,
        pointer: &PointerEvent,
        time: HostTime,
        response: &mut ListResponse,
    ) -> bool {
        let over = self.row_at(pointer.position);
        let mouse = pointer.kind == PointerKind::Mouse;
        let primary = pointer.button == Some(PointerButton::Primary) || !mouse;
        if mouse
            && matches!(
                pointer.phase,
                PointerPhase::Enter | PointerPhase::Move | PointerPhase::Down
            )
        {
            self.hovered = over;
        }
        let action_over = over.and_then(|row| Some((row, self.action_at(row, pointer.position)?)));
        self.hovered_action = action_over.filter(|_| mouse);
        match pointer.phase {
            PointerPhase::Enter | PointerPhase::Move => {
                response.haptic = self.follow_swipe(pointer);
                if self.swipes() {
                    return true;
                }
                self.held.as_mut().is_some_and(|held| {
                    held.pointer_over = over == Some(held.row)
                        && action_over.map(|(_, action)| action) == held.action;
                    true
                })
            }
            PointerPhase::Down if primary => {
                self.held = over.map(|row| HeldRow {
                    row,
                    action: action_over.map(|(_, action)| action),
                    pointer_over: true,
                });
                self.swipe = None;
                if let Some(row) = over.filter(|_| action_over.is_none()) {
                    self.begin_swipe_at(row, pointer);
                }
                over.is_some()
            }
            PointerPhase::Down if pointer.button == Some(PointerButton::Secondary) => {
                self.held = None;
                response.activated = over.map(|row| ListActivation::MenuWanted {
                    row,
                    at: pointer.position,
                });
                over.is_some()
            }
            PointerPhase::Up if primary => {
                if self.swipes() {
                    response.activated = self.end_swipe(pointer, true, time);
                    return true;
                }
                self.swipe = None;
                let held = self.held.is_some();
                response.activated = self.release();
                held
            }
            PointerPhase::Cancel => {
                let swiped = self.swipes();
                let _ = self.end_swipe(pointer, false, time);
                self.swipe = None;
                self.held.take().is_some() || swiped
            }
            PointerPhase::Leave => {
                self.hovered = None;
                self.hovered_action = None;
                false
            }
            _ => false,
        }
    }

    fn release(&mut self) -> Option<ListActivation> {
        let held = self.held.take()?;
        held.pointer_over.then(|| {
            held.action.map_or(ListActivation::Row(held.row), |action| {
                ListActivation::Action {
                    row: held.row,
                    action,
                }
            })
        })
    }
}
