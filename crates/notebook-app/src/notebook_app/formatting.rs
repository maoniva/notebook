use host_contract::{EventOutcome, HostTime};
use notebook_editing::StepJoining;
use notebook_editor::{format_toggled, typing_formats};
use notebook_model::{Block, Formats, Selection, TextOffset};

use super::NotebookApp;

#[derive(Clone, Copy, Debug)]
pub struct HeldTypingFormat {
    caret: Selection,
    formats: Formats,
}

impl NotebookApp {
    pub(super) fn toggle_format(&mut self, format: Formats, time: HostTime) -> EventOutcome {
        let Some(selection) = self.selection else {
            return EventOutcome::Ignored;
        };
        if let Some(caret) = selection.caret_position() {
            let Some(block) = self.loaded_block(caret.block) else {
                return EventOutcome::Ignored;
            };
            let formats = self.typing_format(selection, block, caret.offset);
            let toggled = if formats.contains(format) {
                formats.without(format)
            } else {
                formats.with(format)
            };
            self.held_typing_format = Some(HeldTypingFormat {
                caret: selection,
                formats: toggled,
            });
            return EventOutcome::Handled;
        }
        let Some(edit) = format_toggled(self.library.loaded_blocks(), selection, format) else {
            return EventOutcome::Ignored;
        };
        if !self.apply_edit_joining(&edit, StepJoining::Alone) {
            return EventOutcome::Ignored;
        }
        self.show_selection_moved(time, true);
        EventOutcome::Handled
    }

    pub(super) fn typing_format(
        &self,
        selection: Selection,
        block: &Block,
        start: TextOffset,
    ) -> Formats {
        match self.held_typing_format {
            Some(held) if held.caret == selection => held.formats,
            _ => typing_formats(block, start),
        }
    }

    pub(super) fn keep_typing_format_at(&mut self, typed_at: Selection) {
        if let (Some(held), Some(selection)) = (self.held_typing_format.as_mut(), self.selection) {
            if held.caret == typed_at {
                held.caret = selection;
            }
        }
    }

    pub(super) fn let_go_of_typing_format_unless(&mut self, selection: Selection) {
        if self
            .held_typing_format
            .is_some_and(|held| held.caret != selection)
        {
            self.held_typing_format = None;
        }
    }
}
