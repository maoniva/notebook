use notebook_editing::{Edit, StepJoining};
use notebook_model::{NoteId, TextOffset, TextPosition, TextSelection};

use super::TextInputChange;
use super::applying::Applying;
use super::{Ask, InterfaceModel, LoadedNotebook, ReadFirst, ToolbarShowing};

impl InterfaceModel {
    pub(super) fn new_note(
        &mut self,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        let newest = applying.notes().last().copied();
        if let Some(newest) = newest {
            if !applying.run().reaches_end {
                applying.read(ReadFirst::NotebookEnd)?;
            }
            if applying.note_is_untouched(newest.note)
                && !applying.note_is_loaded_whole(newest.note)
            {
                applying.read(ReadFirst::WholeNote(newest.note))?;
            }
        }
        let untouched = newest.filter(|newest| applying.note_is_untouched(newest.note));
        let going_to = match untouched {
            Some(untouched) => {
                let first = applying.run().blocks_of(untouched.note).next();
                first.map(|first| (untouched.note, TextPosition::start_of(first.block.id())))
            }
            None => self.add_note(applying),
        };
        let Some((note, caret)) = going_to else {
            return Ok(false);
        };
        self.set_text_selection(TextSelection::caret(caret));
        self.toolbar = ToolbarShowing::Hidden;
        let _ = self.leave_search();
        self.note_list_shows = super::NoteListShows::Notes;
        self.close_sidebars_on_the_strip();
        applying.ask(Ask::JumpToNoteView(note));
        applying.ask(Ask::Reveal(caret));
        applying.ask(Ask::TellTextInput(if untouched.is_none() {
            TextInputChange::TextAndSelection
        } else {
            TextInputChange::Selection
        }));
        applying.ask(Ask::RaiseKeyboard);
        Ok(true)
    }

    fn add_note(
        &self,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Option<(NoteId, TextPosition)> {
        let note = applying.new_note_id();
        let block = applying.new_block_id();
        let caret = TextPosition::new(block, TextOffset::START);
        let before = self
            .text_selection()
            .unwrap_or_else(|| TextSelection::caret(caret));
        applying.edit(&Edit::AddNote { note, block }, before, StepJoining::Alone)?;
        Some((note, caret))
    }
}
