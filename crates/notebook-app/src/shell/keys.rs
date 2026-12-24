use host_contract::{EventOutcome, HostEvent, HostEventKind, HostTime, KeyEvent, TextCommand};
use notebook_editor::{
    Action, CaretBlock, NamedAction, ReadFirst, action_for_key, action_for_text_command,
};
use notebook_model::{NoteBlock, TextPosition};
use notebook_store::Direction;

use super::applying::caret_blocks;
use super::{NOTEBOOK_VIEW, NotebookShell};

impl NotebookShell {
    pub(super) fn handle_key(&mut self, key: &KeyEvent, time: HostTime) -> EventOutcome {
        if Self::leaves_key_to_kit(key) {
            return EventOutcome::Ignored;
        }
        self.action_of_key(key)
            .filter(|action| self.key_names_action_here(*action))
            .map_or(EventOutcome::Ignored, |action| {
                self.run_action_named_by_input(action, time)
            })
    }

    pub(super) fn action_of_key(&self, key: &KeyEvent) -> Option<NamedAction> {
        action_for_key(key, self.host_state.as_ref()?.abilities.key_conventions)
    }

    pub(crate) fn action_of_key_off_the_notebook_view(
        &self,
        event: &HostEvent,
    ) -> Option<NamedAction> {
        let HostEventKind::Key(key) = &event.kind else {
            return None;
        };
        self.action_of_key(key).filter(|action| {
            !self.focus_is_on(NOTEBOOK_VIEW) && self.applies_off_the_notebook_view(*action)
        })
    }

    pub(crate) fn run_action_off_the_notebook_view(&mut self, action: NamedAction, time: HostTime) {
        let _ = self.run_action_named_by_input(action, time);
        self.remember_selection_head_note();
    }

    pub(super) fn run_action_named_by_input(
        &mut self,
        action: NamedAction,
        time: HostTime,
    ) -> EventOutcome {
        self.run_named_action(action, Action::NamedByKey(action), time)
    }

    pub(super) fn handle_text_command(
        &mut self,
        command: TextCommand,
        time: HostTime,
    ) -> EventOutcome {
        action_for_text_command(command).map_or(EventOutcome::Ignored, |action| {
            self.run_action_named_by_input(action, time)
        })
    }

    pub(super) fn run_action(&mut self, action: NamedAction, time: HostTime) -> EventOutcome {
        self.run_named_action(action, Action::Named(action), time)
    }

    fn run_named_action(
        &mut self,
        action: NamedAction,
        applied: Action,
        time: HostTime,
    ) -> EventOutcome {
        if action == NamedAction::Cancel && self.cancel_list_drag(time) == EventOutcome::Handled {
            return EventOutcome::Handled;
        }
        let reads = self
            .model
            .reads_before_named(action, self.library.loaded_run());
        let mut reads_made = Vec::new();
        if reads.selection_back {
            if self.read_selection_back() {
                self.report_own_change(false);
            }
            reads_made.push(ReadFirst::Selection);
        }
        self.bring_view_up_to_date();
        self.end_composition_for_own_change();
        if reads.beside_selection.is_some() {
            self.wait_for_storage();
        }
        if action == NamedAction::ToggleSettingsPane {
            self.cancel_list_drag(time);
        }
        self.apply_action_after(applied, reads_made, time)
    }

    pub(super) fn load_blocks_beside(&mut self, position: TextPosition) {
        let blocks_per_screen = self.blocks_per_screen();
        loop {
            let ends = self.ends_without_a_block_beside(position);
            for direction in &ends {
                self.library.read_more(*direction, blocks_per_screen);
            }
            self.wait_for_storage();
            if ends.is_empty() || self.library.failure().is_some() {
                return;
            }
        }
    }

    fn ends_without_a_block_beside(&self, position: TextPosition) -> Vec<Direction> {
        let loaded = self.library.loaded_blocks();
        let is_at = |edge: Option<&NoteBlock>| {
            edge.is_some_and(|note_block| note_block.block.id() == position.block)
        };
        let mut ends = Vec::new();
        if is_at(loaded.first()) && !self.library.reaches_start() {
            ends.push(Direction::Backward);
        }
        if is_at(loaded.last()) && !self.library.reaches_end() {
            ends.push(Direction::Forward);
        }
        ends
    }

    pub(super) fn with_caret_blocks<T>(
        &self,
        use_blocks: impl FnOnce(&[CaretBlock<'_>]) -> T,
    ) -> Option<T> {
        let text_left =
            geometry::pixels_from_whole(self.picture(self.host_state.as_ref()?).text_left);
        let blocks = caret_blocks(&self.library, &self.layouts, text_left);
        Some(use_blocks(&blocks))
    }
}
