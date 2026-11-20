use std::collections::HashSet;

use host_contract::{EventOutcome, HostRequest, HostTime, ScrollReason};
use notebook_editor::NotebookEnd;
use notebook_model::{BlockId, Selection, TextOffset, TextPosition};
use notebook_store::{NoteBlock, NotePart};

use super::{NotebookApp, scrolling_for};

impl NotebookApp {
    pub(super) fn move_to_notebook_end(
        &mut self,
        end: NotebookEnd,
        time: HostTime,
    ) -> EventOutcome {
        let Some(notes) = self.library.notebook().map(|notebook| &notebook.notes) else {
            return EventOutcome::Ignored;
        };
        let count = self.blocks_per_screen();
        let (note, part) = match end {
            NotebookEnd::Start => (notes.first(), NotePart::First(count)),
            NotebookEnd::End => (notes.last(), NotePart::Last(count)),
        };
        let Some(note) = note.map(|note| note.id) else {
            return EventOutcome::Ignored;
        };
        self.library.load_note(note, part);
        self.far_read_top_in_note = None;
        self.wait_for_storage();
        self.let_go_of_layouts_not_loaded();
        let loaded = self.library.loaded_blocks();
        let caret = match end {
            NotebookEnd::Start => loaded.first().map(start_of),
            NotebookEnd::End => loaded.last().map(end_of),
        };
        let (Some(view), Some(caret)) = (self.view.as_mut(), caret) else {
            return EventOutcome::Ignored;
        };
        match end {
            NotebookEnd::Start => view.scroll_to_start(),
            NotebookEnd::End => view.scroll_to_end(),
        }
        if let Some(state) = self.host_state {
            self.scrolling = scrolling_for(state, self.text_size);
        }
        self.scroller_move_reason = Some(ScrollReason::Jump);
        self.selection = Some(Selection::caret(caret));
        self.caret_goal = None;
        self.caret_blink.restart(time);
        self.requests.push(HostRequest::Frame);
        self.report_own_change(false);
        EventOutcome::Handled
    }

    pub(super) fn select_note(&mut self, time: HostTime) -> EventOutcome {
        let Some(head) = self.selection.map(|selection| selection.head) else {
            return EventOutcome::Ignored;
        };
        let Some(note) = self
            .library
            .loaded_blocks()
            .iter()
            .find(|note_block| note_block.block.id() == head.block)
            .map(|note_block| note_block.note)
        else {
            return EventOutcome::Ignored;
        };
        self.library.load_note(note, NotePart::Whole);
        self.far_read_top_in_note = None;
        self.wait_for_storage();
        self.let_go_of_layouts_not_loaded();
        let loaded = self.library.loaded_blocks();
        let in_note = || loaded.iter().filter(|note_block| note_block.note == note);
        let (Some(first), Some(last)) = (in_note().next(), in_note().next_back()) else {
            return EventOutcome::Ignored;
        };
        self.selection = Some(Selection {
            anchor: start_of(first),
            head: end_of(last),
        });
        self.caret_goal = None;
        self.caret_blink.restart(time);
        self.requests.push(HostRequest::Frame);
        self.report_own_change(false);
        EventOutcome::Handled
    }

    pub(super) fn let_go_of_layouts_not_loaded(&mut self) {
        let loaded: HashSet<BlockId> = self
            .library
            .loaded_blocks()
            .iter()
            .map(|note_block| note_block.block.id())
            .collect();
        self.layouts.retain(|block, _| loaded.contains(block));
    }
}

const fn start_of(note_block: &NoteBlock) -> TextPosition {
    TextPosition {
        block: note_block.block.id(),
        text_offset: TextOffset::START,
    }
}

fn end_of(note_block: &NoteBlock) -> TextPosition {
    TextPosition {
        block: note_block.block.id(),
        text_offset: TextOffset::end_of(note_block.block.text()),
    }
}
