use notebook_editing::LoadedRun;
use notebook_model::{NoteId, Selection, TextPosition};

use super::applying::Applying;
use super::{Ask, InterfaceModel, LoadedNotebook, ReadFirst, TextInputChange, ToolbarShowing};

impl InterfaceModel {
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

    pub(super) const fn place_caret_at_launch(&mut self, caret: TextPosition) -> bool {
        if self.selection.is_some() {
            return false;
        }
        self.set_selection(Selection::caret(caret));
        true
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
