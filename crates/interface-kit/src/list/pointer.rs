use host_contract::{PointerButton, PointerEvent, PointerKind, PointerPhase};

use super::{HeldRow, List, ListActivation};

impl List {
    pub(super) fn take_pointer(
        &mut self,
        pointer: &PointerEvent,
        taken: &mut bool,
    ) -> Option<ListActivation> {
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
                if let Some(held) = self.held.as_mut() {
                    held.pointer_over = over == Some(held.row)
                        && action_over.map(|(_, action)| action) == held.action;
                    *taken = true;
                }
                None
            }
            PointerPhase::Down if primary => {
                self.held = over.map(|row| HeldRow {
                    row,
                    action: action_over.map(|(_, action)| action),
                    pointer_over: true,
                });
                *taken |= over.is_some();
                None
            }
            PointerPhase::Down if pointer.button == Some(PointerButton::Secondary) => {
                self.held = None;
                *taken |= over.is_some();
                over.map(|row| ListActivation::MenuWanted {
                    row,
                    at: pointer.position,
                })
            }
            PointerPhase::Up if primary => self.release(taken),
            PointerPhase::Cancel => {
                *taken |= self.held.take().is_some();
                None
            }
            PointerPhase::Leave => {
                self.hovered = None;
                self.hovered_action = None;
                None
            }
            _ => None,
        }
    }

    fn release(&mut self, taken: &mut bool) -> Option<ListActivation> {
        let held = self.held.take()?;
        *taken = true;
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
