use host_contract::{
    EventOutcome, HostTime, PointerButton, PointerEvent, PointerKind, PointerPhase,
};
use interface_kit::FocusCause;
use notebook_editor::Action;
use notebook_model::{BlockId, NoteId, Selection, SelectionEnd};

use super::{NOTEBOOK_VIEW, NotebookShell};

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct NotesOfNoteDateEnds {
    anchor: Option<NoteId>,
    head: Option<NoteId>,
}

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
                Some(PointerButton::Secondary) if !self.platform_runs_selection_gestures() => {
                    self.open_context_menu_on_right_click(pointer.position, time);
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

    pub(super) fn focus_the_notebook_view_by_pointer(&mut self) {
        if !self.model.notebook_view_focused() {
            self.ask_for_focus(NOTEBOOK_VIEW, FocusCause::Pointer);
        }
    }

    pub(super) fn let_go_of_note_dates_pressed_above_moved_blocks(&mut self) {
        let run = self.library.loaded_run();
        let no_longer_first_in_its_note =
            |block: BlockId| run.first_block_beside(block) != Some(block);
        let drag_ends = self
            .pointer_selecting
            .first_block_under_the_note_date_dragged_from()
            .is_some_and(no_longer_first_in_its_note);
        let hold_ends = self
            .note_date_hold
            .first_block_under_the_note_date_held()
            .is_some_and(no_longer_first_in_its_note);
        if drag_ends {
            self.cancel_selecting();
            self.pointers_down
                .mouse_buttons
                .follow_drag_ended_by_remote_change();
        }
        if hold_ends {
            self.note_date_hold.let_go();
            self.wakes.note_date_hold = None;
        }
    }

    pub(super) fn notes_of_note_date_ends(&self) -> NotesOfNoteDateEnds {
        let run = self.library.loaded_run();
        let note_of = |end: SelectionEnd| match end {
            SelectionEnd::NoteDateStart(first_block) => run.note_of(first_block),
            SelectionEnd::Text(_) => None,
        };
        self.model
            .selection()
            .map_or_else(NotesOfNoteDateEnds::default, |selection| {
                NotesOfNoteDateEnds {
                    anchor: note_of(selection.anchor),
                    head: note_of(selection.head),
                }
            })
    }

    pub(super) fn move_note_date_ends_to_their_notes_first_blocks(
        &mut self,
        notes: NotesOfNoteDateEnds,
        time: HostTime,
    ) {
        let Some(selection) = self.model.selection() else {
            return;
        };
        let run = self.library.loaded_run();
        let anchor_at = notes.anchor.and_then(|note| run.first_block_of(note));
        let head_at = notes.head.and_then(|note| run.first_block_of(note));
        let alone_above = anchor_at
            .or(head_at)
            .filter(|_| selection.holds_a_note_date_alone());
        let moved = alone_above.map_or_else(
            || Selection {
                anchor: anchor_at.map_or(selection.anchor, SelectionEnd::NoteDateStart),
                head: head_at.map_or(selection.head, SelectionEnd::NoteDateStart),
            },
            |first_block| selection.with_note_date_above(first_block),
        );
        if moved != selection {
            self.apply_action(Action::MoveNoteDateEnds(moved), time);
        }
    }
}
