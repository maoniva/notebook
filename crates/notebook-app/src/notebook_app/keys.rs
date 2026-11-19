use host_contract::{EventOutcome, HostRequest, HostTime, KeyEvent, ScrollReason, TextCommand};
use notebook_editor::{
    Action, CaretBlock, TypedPiece, action_for_key, action_for_text_command, move_selection,
};
use notebook_model::TextPosition;
use notebook_store::Direction;

use super::NotebookApp;
use crate::environment::picture;

impl NotebookApp {
    pub(super) fn handle_key(&mut self, key: &KeyEvent, time: HostTime) -> EventOutcome {
        let Some(state) = self.host_state else {
            return EventOutcome::Ignored;
        };
        action_for_key(key, state.abilities.key_conventions).map_or(
            EventOutcome::Ignored,
            |action| {
                self.withdraw_toolbar_for_key(action);
                self.run_action(action, time)
            },
        )
    }

    pub(super) fn handle_text_command(
        &mut self,
        command: TextCommand,
        time: HostTime,
    ) -> EventOutcome {
        action_for_text_command(command).map_or(EventOutcome::Ignored, |action| {
            self.withdraw_toolbar_for_key(action);
            self.run_action(action, time)
        })
    }

    pub(super) fn run_action(&mut self, action: Action, time: HostTime) -> EventOutcome {
        self.bring_view_up_to_date();
        self.end_composition_for_own_change();
        if !matches!(action, Action::ToggleFormat(_)) {
            self.held_typing_format = None;
        }
        match action {
            Action::Move(_) | Action::Extend(_) | Action::SplitBlock | Action::Delete(_) => {
                self.move_selection_for(action, time)
            }
            Action::MoveToNotebookEnd(end) => self.move_to_notebook_end(end, time),
            Action::SelectAll => self.select_note(time),
            Action::Cut => self.copy_selection(true, time),
            Action::Copy => self.copy_selection(false, time),
            Action::Paste => self.ask_to_paste(),
            Action::Undo => self.undo(time),
            Action::Redo => self.redo(time),
            Action::ToggleFormat(format) => self.toggle_format(format, time),
            Action::SetKind(_)
            | Action::ToggleListKind(_)
            | Action::ToggleChecked
            | Action::Indent
            | Action::Outdent
            | Action::MoveBlocks(_) => self.run_kind_action(action, time),
            Action::NewNote => self.new_note(time),
            Action::ChangeTextSize(change) => self.change_text_size(change, time),
            Action::Cancel => self.cancel_list_drag(time),
        }
    }

    fn move_selection_for(&mut self, action: Action, time: HostTime) -> EventOutcome {
        let Some(selection) = self.selection else {
            return EventOutcome::Ignored;
        };
        self.load_blocks_beside(selection.head);
        self.load_blocks_beside(selection.anchor);
        let edited = match action {
            Action::SplitBlock => self.type_pieces(&[TypedPiece::LineBreak]),
            Action::Delete(movement) => self.delete_towards(movement),
            _ => return self.move_selection_by(action, time),
        };
        if !edited {
            return EventOutcome::Ignored;
        }
        self.show_selection_moved(time, true);
        EventOutcome::Handled
    }

    pub(super) fn show_selection_moved(&mut self, time: HostTime, text_changed: bool) {
        self.caret_blink.restart(time);
        if let Some(selection) = self.selection {
            self.reveal(selection.head);
        }
        self.requests.push(HostRequest::Frame);
        self.report_own_change(text_changed);
    }

    fn move_selection_by(&mut self, action: Action, time: HostTime) -> EventOutcome {
        let Some(selection) = self.selection else {
            return EventOutcome::Ignored;
        };
        let Some(moved) = self
            .with_caret_blocks(|blocks| move_selection(blocks, selection, self.caret_goal, action))
            .flatten()
        else {
            return EventOutcome::Ignored;
        };
        self.selection = Some(moved.selection);
        self.caret_goal = moved.caret_goal;
        self.show_selection_moved(time, false);
        EventOutcome::Handled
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
        self.bring_view_up_to_date();
    }

    pub(super) fn with_caret_blocks<T>(
        &self,
        use_blocks: impl FnOnce(&[CaretBlock<'_>]) -> T,
    ) -> Option<T> {
        let text_left = f32::from(picture(self.host_state?).text_left);
        let blocks: Vec<CaretBlock<'_>> = self
            .library
            .loaded_blocks()
            .iter()
            .filter_map(|note_block| {
                let block = note_block.block.id();
                let layout = self.layouts.get(&block)?;
                Some(CaretBlock {
                    block,
                    text: note_block.block.text(),
                    paragraph: layout.paragraph(),
                    paragraph_left: text_left + f32::from(layout.text_left()),
                })
            })
            .collect();
        Some(use_blocks(&blocks))
    }

    pub(super) fn reveal(&mut self, position: TextPosition) {
        let Some(view) = self.view.as_mut() else {
            return;
        };
        let Some(placed) = view
            .laid_out_blocks()
            .iter()
            .find(|placed| placed.block == position.block)
            .copied()
        else {
            return;
        };
        let Some(layout) = self.layouts.get(&position.block) else {
            return;
        };
        let caret = layout.caret_rect(position.offset.get());
        let caret_top = placed.block_top + whole_pixels(caret.origin.y);
        let caret_bottom = caret_top + whole_pixels(caret.size.height);
        let viewport_offset = view.viewport_offset();
        let revealed_offset = if caret_top < viewport_offset {
            caret_top
        } else if caret_bottom > view.viewport_bottom() {
            caret_bottom - u64::from(view.viewport_height())
        } else {
            return;
        };
        view.scroll_to(revealed_offset);
        if view.viewport_offset() != viewport_offset {
            self.scroller_move_reason = Some(ScrollReason::Reveal);
        }
    }
}

fn whole_pixels(pixels: f32) -> u64 {
    u64::try_from(geometry::whole_pixels_at_most(pixels)).unwrap_or(0)
}
