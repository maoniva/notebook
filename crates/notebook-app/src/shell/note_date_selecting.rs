use host_contract::{
    EventOutcome, HostTime, PointerButton, PointerEvent, PointerKind, PointerPhase,
};
use interface_kit::FocusCause;
use notebook_editor::Action;
use notebook_model::{BlockId, Selection, SelectionEnd};

use super::{NOTEBOOK_VIEW, NotebookShell};

impl NotebookShell {
    pub(super) fn note_date_takes_pointer(
        &mut self,
        pointer: &PointerEvent,
        time: HostTime,
    ) -> Option<EventOutcome> {
        if pointer.kind == PointerKind::Finger {
            self.follow_finger_holding_a_note_date(pointer, time);
        }
        if pointer.phase != PointerPhase::Down || !self.a_note_date_lies_at(pointer.position) {
            return None;
        }
        if pointer.kind == PointerKind::Mouse {
            match pointer.button {
                Some(PointerButton::Primary) => {
                    self.start_selecting(pointer.position, pointer.modifiers, time);
                }
                Some(PointerButton::Secondary) => {
                    self.show_toolbar_on_right_click(pointer.position, time);
                }
                _ => {}
            }
        }
        Some(EventOutcome::Handled)
    }

    fn follow_finger_holding_a_note_date(&mut self, pointer: &PointerEvent, time: HostTime) {
        match pointer.phase {
            PointerPhase::Down => {
                let held = self
                    .placing_caret()
                    .and_then(|placing| placing.note_date_at(pointer.position));
                self.note_date_hold
                    .press(held, pointer.pointer, pointer.position, time);
            }
            PointerPhase::Enter | PointerPhase::Move => {
                self.note_date_hold
                    .follow(pointer.pointer, pointer.position);
            }
            PointerPhase::Up | PointerPhase::Cancel | PointerPhase::Leave => {
                self.note_date_hold.let_go();
            }
        }
        self.wakes.note_date_hold = self.note_date_hold.ends_at();
    }

    pub(super) fn select_held_note_date(&mut self, time: HostTime) -> bool {
        let Some(selects) = self.note_date_hold.select_when_held(time) else {
            return false;
        };
        self.end_composition_for_own_change();
        self.ask_for_focus(NOTEBOOK_VIEW, FocusCause::Pointer);
        self.apply_action(selects, time);
        self.apply_action(Action::ShowToolbar, time);
        true
    }

    pub(super) fn focus_follows_a_note_date_selected(&mut self) {
        let holds_a_note_date_alone = self
            .selection()
            .is_some_and(|selection| selection.holds_a_note_date_alone());
        if holds_a_note_date_alone && !self.model.notebook_view_focused() {
            self.ask_for_focus(NOTEBOOK_VIEW, FocusCause::Pointer);
        }
    }

    pub(super) fn keep_note_date_ends_at_their_notes_first_blocks(&mut self, time: HostTime) {
        let Some(selection) = self.model.selection() else {
            return;
        };
        let run = self.library.loaded_run();
        let first_of_its_note = |block: BlockId| {
            let first = run.blocks_of(run.note_of(block)?).next()?;
            Some(first.block.id())
        };
        let kept_end = |end: SelectionEnd| match end {
            SelectionEnd::NoteDateStart(block) => {
                SelectionEnd::NoteDateStart(first_of_its_note(block).unwrap_or(block))
            }
            SelectionEnd::Text(_) => end,
        };
        let kept = match selection.anchor {
            SelectionEnd::NoteDateStart(block) if selection.holds_a_note_date_alone() => {
                Selection::of_note_date(first_of_its_note(block).unwrap_or(block))
            }
            _ => Selection {
                anchor: kept_end(selection.anchor),
                head: kept_end(selection.head),
            },
        };
        if kept != selection {
            self.apply_action(Action::DragSelection(kept), time);
            self.report_own_change(false);
        }
    }
}
