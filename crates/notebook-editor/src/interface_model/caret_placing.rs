use notebook_editing::LoadedRun;
use notebook_model::{NoteId, Selection, TextPosition};

use super::applying::Applying;
use super::{
    Ask, InterfaceModel, LoadedNotebook, NoteBlockCount, ReadFirst, SidebarArrangement,
    TextInputChange, ToolbarShowing,
};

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
        if self.sidebar_arrangement == SidebarArrangement::Strip {
            self.open_sidebars.notes = false;
            if is_blank(applying.run(), applying.notes(), note) {
                applying.ask(Ask::RaiseKeyboard);
            }
        }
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
            .filter(|&note| is_blank(applying.run(), applying.notes(), note))
            .and_then(|note| applying.run().blocks_of(note).next())
            .map(|first| TextPosition::start_of(first.block.id()));
        self.set_selection(Selection::caret(blank_note_start.unwrap_or(caret)));
        let note_hidden_by_strip = self.sidebar_arrangement == SidebarArrangement::Strip
            && (self.open_sidebars.notes || self.open_sidebars.info);
        if blank_note_start.is_some() && !note_hidden_by_strip {
            applying.ask(Ask::RaiseKeyboard);
        }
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

fn is_blank(run: LoadedRun<'_>, notes: &[NoteBlockCount], note: NoteId) -> bool {
    let loaded = u64::try_from(run.blocks_of(note).count()).unwrap_or(u64::MAX);
    notes
        .iter()
        .any(|held| held.note == note && held.block_count == loaded)
        && run
            .blocks_of(note)
            .all(|note_block| note_block.block.text().chars().all(char::is_whitespace))
}
