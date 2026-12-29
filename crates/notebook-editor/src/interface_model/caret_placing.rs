use notebook_editing::LoadedRun;
use notebook_model::{NoteId, TextPosition, TextSelection};

use super::applying::Applying;
use super::{
    Ask, InterfaceModel, LoadedNotebook, ReadFirst, SidebarArrangement, TextInputChange,
    ToolbarShowing,
};

impl InterfaceModel {
    pub(super) fn go_to_note(
        &mut self,
        note: NoteId,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        if !self.put_caret_in_note(note, applying)? {
            return Ok(false);
        }
        if self.sidebar_arrangement == SidebarArrangement::Strip {
            self.open_sidebars.notes = false;
            if is_blank(applying, note) {
                applying.ask(Ask::RaiseKeyboard);
            }
        }
        Ok(true)
    }

    pub(super) fn go_from_note_taken_out(
        &mut self,
        note: NoteId,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> Result<bool, ReadFirst> {
        if self.sidebar_arrangement == SidebarArrangement::Strip && self.open_sidebars.notes {
            self.put_caret_in_note(note, applying)
        } else {
            self.go_to_note(note, applying)
        }
    }

    fn put_caret_in_note(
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
        let Some(caret) = start_of_note(applying.run(), note) else {
            return Ok(false);
        };
        self.set_text_selection(TextSelection::caret(caret));
        self.toolbar = ToolbarShowing::Hidden;
        applying.ask(Ask::JumpToNoteView(note));
        applying.ask(Ask::TellTextInput(TextInputChange::Selection));
        Ok(true)
    }

    pub(super) fn place_caret_at_launch(
        &mut self,
        caret: TextPosition,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) -> bool {
        if self.selection.is_some() {
            return false;
        }
        let blank_note_start = applying
            .run()
            .note_of(caret.block)
            .filter(|&note| is_blank(applying, note))
            .and_then(|note| start_of_note(applying.run(), note));
        self.set_text_selection(TextSelection::caret(blank_note_start.unwrap_or(caret)));
        let Some(blank_note_start) = blank_note_start else {
            return true;
        };
        if blank_note_start != caret {
            applying.ask(Ask::Reveal(blank_note_start));
        }
        if self.sidebar_covers_notes_on_the_strip() {
            return true;
        }
        if !self.notebook_view_focused {
            applying.ask(Ask::FocusNotebookView);
        }
        applying.ask(Ask::RaiseKeyboard);
        true
    }
}

fn start_of_note(run: LoadedRun<'_>, note: NoteId) -> Option<TextPosition> {
    run.blocks_of(note)
        .next()
        .map(|first| TextPosition::start_of(first.block.id()))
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

fn is_blank(applying: &Applying<'_, impl LoadedNotebook>, note: NoteId) -> bool {
    applying.note_is_loaded_whole(note)
        && (applying.run().blocks_of(note)).all(|note_block| note_block.block.is_blank())
}
