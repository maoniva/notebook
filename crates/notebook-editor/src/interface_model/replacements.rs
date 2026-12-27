use std::ops::Range;

use notebook_editing::StepJoining;
use notebook_model::{BlockId, NoteBlock, TextOffset, TextPosition};

use super::applying::Applying;
use super::typing::replacement;
use super::{
    ContentChange, InterfaceModel, LoadedNotebook, ReadFirst, TextInputChange, TextRange,
    ToolbarShowing,
};
use crate::typing::formats_of_character_at;

/// New text for a stretch of one block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Replacement {
    /// The text replaced, which is never empty.
    pub over: TextRange,
    /// The text put in its place, which holds no line break.
    pub text: String,
}

impl Replacement {
    /// The bytes of the block's text that are replaced.
    #[must_use]
    pub const fn range_in_block(&self) -> Range<usize> {
        self.over.start.text_offset.get()..self.over.end.text_offset.get()
    }
}

/// Where [`Action::MakeReplacements`](super::Action::MakeReplacements) leaves the caret.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaretAfterReplacements {
    /// Where it was in the text around the replacements, so that typing goes on, or at the end of the new text when it
    /// lay inside what was replaced.
    KeptInText,
    /// At the end of the new text, for one replacement over a word that was selected, or that the platform's keyboard
    /// corrects with the caret after it, where a format turned on or off for what is typed next stays. It also hides
    /// the toolbar and reveals the caret.
    AfterNewText,
}

impl InterfaceModel {
    pub(super) fn make_replacements(
        &mut self,
        replacements: &[Replacement],
        caret: CaretAfterReplacements,
        known_to_text_input: bool,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        let Some(before) = self.text_selection() else {
            return Ok(false);
        };
        let mut after_first = None;
        for made in replacements.iter().rev() {
            let Some(replaced) = applying.run().block(made.over.start.block) else {
                continue;
            };
            let formats = formats_of_character_at(&replaced.block, made.over.start.text_offset);
            let edit = replacement(made.over.start, made.over.end, &made.text, formats);
            let Some(after) = applying.edit_reading_notes(&edit, before, StepJoining::Alone)?
            else {
                continue;
            };
            if after_first.replace(after).is_some() {
                applying.change(ContentChange::JoinLatestUndoSteps);
            }
        }
        let Some(after_first) = after_first else {
            return Ok(false);
        };
        match caret {
            CaretAfterReplacements::KeptInText => {
                applying.copy_blocks_once_edited();
                self.keep_selection_at(|position| kept_in_text(position, replacements, applying));
                if let Some(kept) = self.text_selection() {
                    applying.leave_last_edit_at(kept);
                }
                self.keep_typing_format_at(before);
            }
            CaretAfterReplacements::AfterNewText => {
                self.toolbar = ToolbarShowing::Hidden;
                let caret_was_after_word = before.is_caret()
                    && replacements
                        .first()
                        .is_some_and(|made| before.head.is_at(made.over.end));
                if !caret_was_after_word {
                    self.typing_format = None;
                }
                self.set_text_selection(after_first);
                self.keep_typing_format_at(before);
                applying.ask(super::Ask::Reveal(after_first.head));
            }
        }
        if !known_to_text_input {
            applying.ask(super::Ask::TellTextInput(TextInputChange::TextAndSelection));
        }
        Ok(true)
    }
}

fn kept_in_text(
    position: TextPosition,
    replacements: &[Replacement],
    applying: &Applying<'_, impl LoadedNotebook>,
) -> TextPosition {
    let byte = offset_kept_in_text(position.block, position.text_offset.get(), replacements);
    applying
        .run()
        .block(position.block)
        .and_then(|held: &NoteBlock| TextOffset::new(held.block.text(), byte).ok())
        .map_or(position, |text_offset| TextPosition {
            text_offset,
            ..position
        })
}

/// Where `byte` of `block`'s text lies once `replacements`, in order and not overlapping, are made: with the text
/// around them, and at the end of the new text when it lay inside what one of them replaced.
#[must_use]
pub fn offset_kept_in_text(block: BlockId, byte: usize, replacements: &[Replacement]) -> usize {
    let mut removed = 0;
    let mut added = 0;
    for made in replacements {
        let (start, end) = (made.over.start, made.over.end);
        if start.block != block || byte <= start.text_offset.get() {
            continue;
        }
        removed += end.text_offset.get().min(byte) - start.text_offset.get();
        added += made.text.len();
    }
    byte - removed + added
}
