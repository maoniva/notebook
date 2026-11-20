use host_contract::{EventOutcome, HostRequest, HostTime, ScrollReason};
use notebook_editing::{Edit, plan_edit};
use notebook_model::{NoteId, Selection, TextOffset, TextPosition};
use notebook_store::{NotePart, NoteSummary};

use super::{NotebookApp, scrolling_for};

impl NotebookApp {
    /// The name of the open notebook, or `None` until the read at launch is taken in.
    ///
    /// A host sees no notebook's name, so this is how a script sees the name an empty library's first notebook got.
    #[must_use]
    pub fn notebook_name(&self) -> Option<&str> {
        self.library
            .notebook()
            .map(|notebook| notebook.name.as_str())
    }

    pub(super) fn new_note(&mut self, time: HostTime) -> EventOutcome {
        let Some(notebook) = self.library.notebook() else {
            return EventOutcome::Ignored;
        };
        let newest = notebook.notes.last().copied();
        if let Some(newest) = newest {
            self.read_newest_note(&newest);
        }
        let blank = newest.filter(|newest| self.is_blank(newest));
        let going_to = match blank {
            Some(blank) => match self.first_block_of(blank.id) {
                Some(caret) => (blank.id, caret),
                None => return EventOutcome::Ignored,
            },
            None => match self.add_note() {
                Some(added) => added,
                None => return EventOutcome::Ignored,
            },
        };
        self.go_to_note_view(going_to, time, blank.is_none());
        EventOutcome::Handled
    }

    pub(super) fn give_empty_library_its_first_note(&mut self) {
        if self.host_state.is_none() {
            return;
        }
        if self.library.holds_no_notebook() {
            let created = self.wall_time(self.last_event_time);
            let notebook = self.new_ids.notebook_id(created);
            self.library.make_first_notebook(notebook, created);
        }
        let holds_no_note = self
            .library
            .notebook()
            .is_some_and(|notebook| notebook.notes.is_empty());
        if holds_no_note && self.add_note().is_some() {
            self.start_text_input();
        }
    }

    fn read_newest_note(&mut self, newest: &NoteSummary) {
        if !self.library.reaches_end() {
            let count = self.blocks_per_screen();
            self.take_in_note(newest.id, NotePart::Last(count));
        }
        let loaded_part_is_blank = self.loaded_in(newest.id).all(is_blank_text);
        if !self.holds_whole(newest) && loaded_part_is_blank {
            self.take_in_note(newest.id, NotePart::Whole);
        }
    }

    fn take_in_note(&mut self, note: NoteId, part: NotePart) {
        self.library.load_note(note, part);
        self.far_read_top_in_note = None;
        self.wait_for_storage();
        self.let_go_of_layouts_not_loaded();
    }

    fn loaded_in(&self, note: NoteId) -> impl Iterator<Item = &str> {
        self.library
            .loaded_blocks()
            .iter()
            .filter(move |note_block| note_block.note == note)
            .map(|note_block| note_block.block.text())
    }

    fn holds_whole(&self, note: &NoteSummary) -> bool {
        let loaded = u64::try_from(self.loaded_in(note.id).count()).unwrap_or(u64::MAX);
        self.library.reaches_end() && loaded == note.block_count
    }

    fn is_blank(&self, note: &NoteSummary) -> bool {
        self.holds_whole(note) && self.loaded_in(note.id).all(is_blank_text)
    }

    fn first_block_of(&self, note: NoteId) -> Option<TextPosition> {
        let first = self
            .library
            .loaded_blocks()
            .iter()
            .find(|note_block| note_block.note == note)?;
        Some(TextPosition {
            block: first.block.id(),
            text_offset: TextOffset::START,
        })
    }

    fn add_note(&mut self) -> Option<(NoteId, TextPosition)> {
        let created = self.wall_time(self.last_event_time);
        let note = self.new_ids.note_id(created);
        let block = self.new_ids.block_id(created);
        let caret = TextPosition {
            block,
            text_offset: TextOffset::START,
        };
        let before = self.selection.unwrap_or_else(|| Selection::caret(caret));
        let planned = plan_edit(
            &Edit::AddNote { note, block },
            self.library.loaded_run(),
            before,
        )
        .ok()?;
        self.library.end_undo_step();
        self.apply_with_layout(&planned.patch, |library, time| {
            library.apply(&planned.patch, time);
        });
        Some((note, caret))
    }

    fn go_to_note_view(
        &mut self,
        (note, caret): (NoteId, TextPosition),
        time: HostTime,
        text_changed: bool,
    ) {
        if let Some(view) = self.view.as_mut()
            && let Some(top) = view.note_view_top(note)
        {
            view.scroll_to(top);
            self.scroller_move_reason = Some(ScrollReason::Jump);
        }
        if let Some(state) = self.host_state {
            self.scrolling = scrolling_for(state, self.text_size);
        }
        self.selection = Some(Selection::caret(caret));
        self.caret_goal = None;
        self.caret_blink.restart(time);
        self.requests.push(HostRequest::Frame);
        self.report_own_change(text_changed);
    }
}

fn is_blank_text(text: &str) -> bool {
    text.chars().all(char::is_whitespace)
}
