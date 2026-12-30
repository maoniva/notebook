use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::rc::Rc;

use geometry::Rect;
use host_contract::{HostRequest, ScrollerMove};
use interface_kit::{FieldEnd, FocusCause, RevealPace};
use notebook_drawing::FoundWordDrawn;
use notebook_editor::{Action, BlockInNote, SearchHitPlace, SearchMode};
use notebook_model::{BlockId, NoteId, NoteOrder, NotebookId, TextOffset, TextPosition};
use notebook_notes_sidebar::{
    CLOSE_SEARCH_BUTTON, FoundNote, NotesFound, SEARCH_FIELD, found_gone, search_snippet,
};
use notebook_store::{PlaceRequest, SearchHit};
use notebook_view::ViewportAnchor;
use reactive_values::{Readable, WorkRequest, Worker, WorkerState};

use super::NotebookShell;
use super::following_focus::NOTEBOOK_VIEW;
use super::note_list::NoteListAwaits;

/// What the search is asked to find: the search text in the open notebook, in the note order, asked again each time
/// the notes may have changed under it, such as after a save.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchAsked {
    /// The search text.
    pub text: String,
    /// The open notebook.
    pub notebook: Option<NotebookId>,
    /// The note order.
    pub note_order: NoteOrder,
    /// How many times the shell asked for the search again.
    pub asked_again: u64,
}

/// A request of the search worker value, waiting for the shell to send it to storage.
pub type SearchRequestWaiting = Rc<RefCell<Option<WorkRequest<SearchAsked, NotesFound>>>>;

/// The shell's side of the search worker value: the value, the request it is to send, the request storage is working
/// on, how many times it asked again, the text the search field's user last edited it to, where the search found the
/// note list scrolled to, for the list to come back there when the search ends, and whether search mode is ending by a
/// finger's drag of the list, which then stays under the finger.
#[derive(Debug, Default)]
pub struct SearchKept {
    found: Option<Worker<NotesFound>>,
    waiting: SearchRequestWaiting,
    sent: Option<WorkRequest<SearchAsked, NotesFound>>,
    asked_again: u64,
    typed: String,
    pub(super) note_list_offset_before_search: Option<f64>,
    leaving_search_keeps_note_list_in_place: bool,
}

impl NotebookShell {
    /// Keeps the search worker value made in the root's scope, and where its requests wait to be sent to storage.
    pub fn keep_search(&mut self, found: Worker<NotesFound>, waiting: SearchRequestWaiting) {
        self.search = SearchKept {
            found: Some(found),
            waiting,
            sent: None,
            asked_again: self.search.asked_again,
            typed: std::mem::take(&mut self.search.typed),
            note_list_offset_before_search: self.search.note_list_offset_before_search,
            leaving_search_keeps_note_list_in_place: false,
        };
    }

    /// How many times the shell asked for the search again, which the search's worker value reads among its inputs.
    #[must_use]
    pub const fn search_asked_again(&self) -> u64 {
        self.search.asked_again
    }

    /// Sends the search's waiting request to storage, which answers it once its search hits are in.
    pub fn send_search_asked(&mut self) {
        let Some(request) = self.search.waiting.borrow_mut().take() else {
            return;
        };
        self.library.search(&request.inputs().text);
        self.search.sent = Some(request);
    }

    /// Whether the note list shows the answer to a search for what the search field holds, or nothing is searched.
    ///
    /// The search runs on the storage thread and the app never waits for it, so this is how a measurement sees that
    /// the answer is in.
    #[must_use]
    pub fn search_is_answered(&self) -> bool {
        self.model.search_text().is_empty()
            || self
                .search
                .found
                .is_some_and(|found| found.with(|state| matches!(state, WorkerState::Ready(_))))
    }

    pub(super) fn search_field_has_focus(&self) -> bool {
        self.focus_is_on(SEARCH_FIELD) && self.sidebars.controls.is_some()
    }

    /// Searches for `text`, which the search field's user edited it to, as its views sent.
    pub fn edit_search(&mut self, text: String) {
        self.search.typed.clone_from(&text);
        if text != self.model.search_text() {
            self.apply_action(Action::Search(text), self.last_event_time);
        }
    }

    /// Takes Return or Escape in the search field, as its views sent: Escape empties the field, or leaves search mode
    /// while it is empty.
    pub fn finish_search(&mut self, end: FieldEnd) {
        if end != FieldEnd::Cancelled {
            return;
        }
        if self.model.search_text().is_empty() {
            self.leave_search();
        } else {
            self.edit_search(String::new());
        }
    }

    pub(super) fn leave_search(&mut self) {
        self.apply_action(Action::LeaveSearch, self.last_event_time);
    }

    /// Follows a drag of the note list that just began. A finger's during a search lowers the keyboard, as the search
    /// field gives up the focus, and leaves search mode when there is no search text, with the list left under the
    /// finger.
    pub fn follow_drag_of_note_list(&mut self) {
        self.sidebars.note_list_awaits = NoteListAwaits::Nothing;
        if !self.primary_pointer_is_a_finger()
            || self.model.search_mode() == SearchMode::Off
            || self.dialog_or_settings_pane_shows()
        {
            return;
        }
        if self.model.search_text().is_empty() {
            self.search.leaving_search_keeps_note_list_in_place = true;
            self.leave_search();
            self.search.leaving_search_keeps_note_list_in_place = false;
        } else if self.focus_is_on(SEARCH_FIELD) {
            self.ask_for_focus(NOTEBOOK_VIEW, FocusCause::App);
        }
    }

    pub(super) fn follow_search_mode(&mut self, before: SearchMode) {
        let search_mode = self.model.search_mode();
        if search_mode == before {
            return;
        }
        if search_mode == SearchMode::Off && self.focus_is_on_a_control_of_search_mode() {
            self.ask_for_focus(NOTEBOOK_VIEW, FocusCause::App);
        }
        self.keep_note_list_in_place(self.last_event_time);
        if search_mode == SearchMode::Off
            && !self.search.leaving_search_keeps_note_list_in_place
            && let Some(note_list) = self.sidebars.note_list.as_mut()
        {
            note_list.reveal_marked_row(RevealPace::Eased);
        }
        self.requests.push(HostRequest::Frame);
    }

    fn focus_is_on_a_control_of_search_mode(&self) -> bool {
        [SEARCH_FIELD, CLOSE_SEARCH_BUTTON]
            .into_iter()
            .any(|control| self.focus_is_on(control))
    }

    pub(super) fn follow_search_text(&mut self, before: &str) {
        let text = self.model.search_text().to_owned();
        if text == before {
            return;
        }
        self.found_word_shown = None;
        let changed_outside_the_field = self.search.typed != text;
        if changed_outside_the_field {
            self.search.typed.clone_from(&text);
        }
        if !text.is_empty() {
            self.save(self.last_event_time);
        }
        self.keep_note_list_in_place(self.last_event_time);
        self.requests.push(HostRequest::Frame);
    }

    /// The rectangles the last frame filled behind the found word of the search hit opened last, in the order it drew
    /// them.
    ///
    /// A host sees the frame's pixels but not which of them mark the found word, so this is how a script sees where it
    /// was drawn.
    #[must_use]
    pub fn found_word_rects_drawn(&self) -> &[Rect] {
        &self.last_frame.found_word_rects
    }

    pub(super) fn found_word_drawn(&self) -> Option<FoundWordDrawn<'_>> {
        self.found_word_shown
            .as_ref()
            .map(|(block, found_word)| FoundWordDrawn {
                block: *block,
                found_word,
            })
    }

    pub(super) fn read_around_search_hit(&mut self, block: BlockInNote) {
        let blocks_per_screen = self.blocks_per_screen();
        self.library.load_around(PlaceRequest {
            note: block.note,
            order: block.order,
            blocks_before: blocks_per_screen,
            blocks_after: blocks_per_screen * 2,
            note_order: self.library.note_order(),
        });
        self.take_in_read_note();
    }

    pub(super) fn show_search_hit(&mut self, block: BlockId, found_word: &Range<TextOffset>) {
        self.found_word_shown = Some((block, found_word.start.get()..found_word.end.get()));
        if let Some(view) = self.view.as_mut() {
            view.set_viewport_anchor(ViewportAnchor {
                block,
                distance_below_viewport_top: i64::from(view.viewport_height() / 3),
            });
            self.scroller_move = Some(ScrollerMove::Jump);
            if let Some(note) = self.note_of_block(block) {
                self.notebook_view_scrolling.remember_note_gone_to(note);
            }
        }
        self.requests.push(HostRequest::Frame);
    }

    pub(super) fn let_go_of_found_word_edited(&mut self, put: &HashSet<BlockId>) {
        if self
            .found_word_shown
            .as_ref()
            .is_some_and(|(block, _)| put.contains(block))
        {
            self.found_word_shown = None;
        }
    }

    pub(super) const fn search_again(&mut self) {
        self.search.asked_again += 1;
    }

    pub(super) fn search_found(&self) -> Option<(Vec<FoundNote>, Vec<NoteId>)> {
        if self.model.search_text().is_empty() {
            return None;
        }
        let found = self.search.found?.with(|state| match state {
            WorkerState::Ready(found) | WorkerState::Pending(Some(found)) => found.clone(),
            WorkerState::Pending(None) => None,
        })?;
        let gone = found_gone(&found, &self.library.notebook()?.notes);
        Some((found, gone))
    }

    pub(super) fn take_in_search_answer(&mut self) {
        if !self.library.took_in_search_answer() {
            return;
        }
        let (Some(answer), Some(notebook)) =
            (self.library.search_answer(), self.library.notebook())
        else {
            return;
        };
        if self
            .search
            .sent
            .as_ref()
            .is_none_or(|sent| sent.inputs().text != answer.text)
        {
            return;
        }
        let summaries: HashMap<_, _> = notebook
            .notes
            .iter()
            .enumerate()
            .map(|(place, note)| (note.id, (place, note)))
            .collect();
        let mut found: Vec<(usize, FoundNote)> = answer
            .hits
            .iter()
            .filter_map(|hit| {
                let (place, summary) = summaries.get(&hit.note)?;
                Some((
                    *place,
                    FoundNote {
                        note: hit.note,
                        preview: summary.preview.clone(),
                        snippet: search_snippet(hit),
                        opens: search_hit_place(hit),
                    },
                ))
            })
            .collect();
        found.sort_by_key(|(place, _)| *place);
        if let Some(sent) = self.search.sent.take() {
            sent.answer(Some(found.into_iter().map(|(_, found)| found).collect()));
        }
    }
}

/// Answers a request of the search at once where nothing is searched, and otherwise leaves it waiting for the shell to
/// send to storage, in place of any request still waiting.
pub fn ask_for_search(
    waiting: &SearchRequestWaiting,
    request: WorkRequest<SearchAsked, NotesFound>,
) {
    if request.inputs().text.is_empty() {
        request.answer(None);
    } else {
        *waiting.borrow_mut() = Some(request);
    }
}

fn search_hit_place(hit: &SearchHit) -> SearchHitPlace {
    let start = TextPosition::start_of(hit.block).text_offset;
    SearchHitPlace {
        block: BlockInNote {
            note: hit.note,
            order: hit.order,
        },
        block_id: hit.block,
        found_word: hit.found_words.first().cloned().unwrap_or(start..start),
    }
}
