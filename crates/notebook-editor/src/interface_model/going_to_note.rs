use notebook_editing::LoadedRun;
use notebook_model::{NoteId, Selection, TextPosition};

use super::applying::Applying;
use super::{Ask, InterfaceModel, LoadedNotebook, ReadFirst, TextInputChange, ToolbarShowing};

impl InterfaceModel {
    /// Goes to `note`, as a press on its note list row does: the caret at the start of its first block, read first
    /// when the loaded blocks do not hold the note's start, the toolbar hidden, and the viewport at the note's view.
    pub(super) fn go_to_note(
        &mut self,
        note: NoteId,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        if !applying.notes().iter().any(|held| held.note == note) {
            return Ok(false);
        }
        if !holds_start_of(applying.run(), note) {
            applying.read(ReadFirst::NoteStart(note))?;
        }
        let Some(first) = applying.run().blocks_of(note).next() else {
            return Ok(false);
        };
        let caret = TextPosition::start_of(first.block.id());
        self.set_selection(Selection::caret(caret));
        self.toolbar = ToolbarShowing::Hidden;
        applying.ask(Ask::JumpToNoteView(note));
        applying.ask(Ask::TellTextInput(TextInputChange::Selection));
        Ok(true)
    }
}

fn holds_start_of(run: LoadedRun<'_>, note: NoteId) -> bool {
    match run
        .blocks
        .iter()
        .position(|note_block| note_block.note == note)
    {
        Some(0) => run.reaches_start,
        Some(_) => true,
        None => false,
    }
}
