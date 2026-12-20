use notebook_editing::{LoadedRun, StepJoining};
use notebook_model::{Block, Selection};

use super::applying::Applying;
use super::{ContentChange, InterfaceModel, LoadedNotebook, TextRange};

impl InterfaceModel {
    pub(super) fn end_undo_step_as_the_caret_moves(
        &self,
        before: Option<Selection>,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) {
        let moved =
            matches!((before, self.selection()), (Some(before), Some(after)) if before != after);
        if moved && applying.changes().is_empty() {
            applying.change(ContentChange::EndUndoStep);
        }
    }
}

pub(super) fn typed_at(selection: Selection, range: TextRange, text: &str) -> bool {
    let (anchor, head) = (selection.anchor, selection.head);
    let replaces_selection = (range.start.is_at(anchor) && range.end.is_at(head))
        || (range.start.is_at(head) && range.end.is_at(anchor));
    let beside_caret = selection.is_caret() && (range.start.is_at(head) || range.end.is_at(head));
    replaces_selection || (text.is_empty() && beside_caret)
}

pub(super) fn typed_joining(range: TextRange, text: &str, run: LoadedRun<'_>) -> StepJoining {
    if text.is_empty() {
        return StepJoining::Deleting;
    }
    let mut after_space = run
        .block(range.start.block)
        .and_then(|note_block| {
            note_block
                .block
                .text()
                .get(..range.start.text_offset.get())?
                .chars()
                .next_back()
        })
        .is_none_or(char::is_whitespace);
    let starts_a_word = text.chars().any(|character| {
        let is_space = character.is_whitespace();
        let starts_here = after_space && !is_space;
        after_space = is_space;
        starts_here
    });
    if starts_a_word && !text.contains(Block::LINE_BREAKS) {
        StepJoining::TypingNewWord
    } else {
        StepJoining::Typing
    }
}
