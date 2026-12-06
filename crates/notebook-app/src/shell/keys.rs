use host_contract::{EventOutcome, HostTime, KeyEvent, TextCommand};
use notebook_editor::{
    Action, CaretBlock, NamedAction, ReadFirst, action_for_key, action_for_text_command,
};
use notebook_model::TextPosition;
use notebook_store::Direction;

use super::NotebookShell;
use super::applying::caret_blocks;

impl NotebookShell {
    pub(super) fn handle_key(&mut self, key: &KeyEvent, time: HostTime) -> EventOutcome {
        let Some(state) = self.host_state else {
            return EventOutcome::Ignored;
        };
        if let Some(outcome) = self.focus_takes_key(key, time) {
            return outcome;
        }
        action_for_key(key, state.abilities.key_conventions)
            .filter(|action| self.key_names_action_here(*action))
            .map_or(EventOutcome::Ignored, |action| {
                self.run_named_action(action, Action::NamedByKey(action), time)
            })
    }

    pub(super) fn handle_text_command(
        &mut self,
        command: TextCommand,
        time: HostTime,
    ) -> EventOutcome {
        if self.search_field_has_focus() {
            return EventOutcome::Ignored;
        }
        action_for_text_command(command).map_or(EventOutcome::Ignored, |action| {
            self.run_named_action(action, Action::NamedByKey(action), time)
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
        self.apply_action_after(applied, reads_made, time)
    }

    pub(super) fn load_blocks_beside(&mut self, position: TextPosition) {
        let loaded = self.library.loaded_blocks();
        let first = loaded.first().map(|note_block| note_block.block.id());
        let last = loaded.last().map(|note_block| note_block.block.id());
        let blocks_per_screen = self.blocks_per_screen();
        if first == Some(position.block) && !self.library.reaches_start() {
            self.library
                .read_more(Direction::Backward, blocks_per_screen);
        }
        if last == Some(position.block) && !self.library.reaches_end() {
            self.library
                .read_more(Direction::Forward, blocks_per_screen);
        }
        self.wait_for_storage();
    }

    pub(super) fn with_caret_blocks<T>(
        &self,
        use_blocks: impl FnOnce(&[CaretBlock<'_>]) -> T,
    ) -> Option<T> {
        let text_left = geometry::pixels_from_whole(self.picture(self.host_state?).text_left);
        let blocks = caret_blocks(&self.library, &self.layouts, text_left);
        Some(use_blocks(&blocks))
    }
}
