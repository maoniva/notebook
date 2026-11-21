use notebook_editing::{Edit, LoadedRun};
use notebook_model::{NoteId, Selection, TextOffset, TextPosition};

use super::applying::Applying;
use super::{Ask, ContentChange, InterfaceModel, LoadedNotebook, NoteBlockCount, ReadFirst};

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
            let run = applying.run();
            if !holds_whole(run, newest) && loaded_in(run, newest.note).all(is_blank_text) {
                applying.read(ReadFirst::WholeNote(newest.note))?;
            }
        }
        let blank = newest.filter(|newest| is_blank(applying.run(), *newest));
        let going_to = match blank {
            Some(blank) => {
                first_block_of(applying.run(), blank.note).map(|caret| (blank.note, caret))
            }
            None => self.add_note(applying),
        };
        let Some((note, caret)) = going_to else {
            return Ok(false);
        };
        self.set_selection(Selection::caret(caret));
        applying.ask(Ask::JumpToNoteView(note));
        applying.ask(Ask::TellTextInput {
            text: blank.is_none(),
        });
        Ok(true)
    }

    fn add_note(
        &self,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Option<(NoteId, TextPosition)> {
        let note = applying.new_ids().new_note_id();
        let block = applying.new_ids().new_block_id();
        let caret = TextPosition {
            block,
            text_offset: TextOffset::START,
        };
        let before = self.selection().unwrap_or_else(|| Selection::caret(caret));
        let planned = applying.plan(&Edit::AddNote { note, block }, before)?;
        applying.change(ContentChange::EndUndoStep);
        applying.make_edit(planned, None);
        Some((note, caret))
    }
}

fn loaded_in(run: LoadedRun<'_>, note: NoteId) -> impl Iterator<Item = &str> {
    run.blocks
        .iter()
        .filter(move |note_block| note_block.note == note)
        .map(|note_block| note_block.block.text())
}

fn holds_whole(run: LoadedRun<'_>, note: NoteBlockCount) -> bool {
    let loaded = u64::try_from(loaded_in(run, note.note).count()).unwrap_or(u64::MAX);
    run.reaches_end && loaded == note.block_count
}

fn is_blank(run: LoadedRun<'_>, note: NoteBlockCount) -> bool {
    holds_whole(run, note) && loaded_in(run, note.note).all(is_blank_text)
}

fn first_block_of(run: LoadedRun<'_>, note: NoteId) -> Option<TextPosition> {
    let first = run
        .blocks
        .iter()
        .find(|note_block| note_block.note == note)?;
    Some(TextPosition::start_of(first.block.id()))
}

fn is_blank_text(text: &str) -> bool {
    text.chars().all(char::is_whitespace)
}
