use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::rc::Rc;

use geometry::Rect;
use host_contract::{HostRequest, HostTime, ScrollerMove};
use interface_kit::{FieldEnd, FocusCause};
use notebook_drawing::FoundWordDrawn;
use notebook_editor::{Action, BlockInNote, SearchHitPlace};
use notebook_model::{BlockId, NoteOrder, NotebookId, TextOffset, TextPosition};
use notebook_notes_sidebar::{FoundNote, NotesFound, SEARCH_FIELD, SearchRow, search_snippet};
use notebook_store::{PlaceRequest, SearchHit};
use notebook_view::ViewportAnchor;
use reactive_values::{Readable, WorkRequest, Worker, WorkerState};

use super::NotebookShell;
use super::keyboard_focus::NOTEBOOK_VIEW;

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
/// on, how many times it asked again, and the text the search field's user last edited it to.
#[derive(Debug, Default)]
pub struct SearchKept {
    found: Option<Worker<NotesFound>>,
    waiting: SearchRequestWaiting,
    sent: Option<WorkRequest<SearchAsked, NotesFound>>,
    asked_again: u64,
    typed: String,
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
        self.keyboard_focus.focused() == SEARCH_FIELD && self.sidebars.search_field.is_some()
    }

    /// Searches for `text`, which the search field's user edited it to, as its views sent.
    pub fn edit_search(&mut self, text: String) {
        self.search.typed.clone_from(&text);
        if text != self.model.search_text() {
            self.apply_action(Action::Search(text), self.last_event_time);
        }
    }

    /// Takes Return or Escape in the search field, as its views sent: Escape empties the field, or gives the focus
    /// back to the notebook view while it is empty.
    pub fn finish_search(&mut self, end: FieldEnd) {
        if end != FieldEnd::Cancelled {
            return;
        }
        if self.model.search_text().is_empty() {
            let before = self.keyboard_focus.focused();
            self.keyboard_focus.move_to(NOTEBOOK_VIEW, FocusCause::Key);
            self.follow_keyboard_focus(before, self.last_event_time);
        } else {
            self.edit_search(String::new());
        }
    }

    pub(super) fn focus_search_field(&mut self, cause: FocusCause, time: HostTime) {
        let before = self.keyboard_focus.focused();
        self.keyboard_focus.move_to(SEARCH_FIELD, cause);
        self.follow_keyboard_focus(before, time);
    }

    pub(super) fn follow_search_text(&mut self, before: &str) {
        let text = self.model.search_text().to_owned();
        if text == before {
            return;
        }
        self.found_word_shown = None;
        let emptied_by_an_action = self.search.typed != text;
        if emptied_by_an_action {
            self.search.typed.clone_from(&text);
            if self.keyboard_focus.focused() == SEARCH_FIELD {
                let before = self.keyboard_focus.focused();
                self.keyboard_focus.move_to(NOTEBOOK_VIEW, FocusCause::App);
                self.follow_keyboard_focus(before, self.last_event_time);
            }
        }
        if !text.is_empty() {
            self.save(self.last_event_time);
        }
        self.keep_note_list_in_place(self.last_event_time);
        self.requests.push(HostRequest::Frame);
    }

    /// The rectangles the last frame filled behind the found word of the search hit opened last, in the order it drew them.
    ///
    /// A host sees the frame's pixels but not which of them mark the found word, so this is how a script sees where it was
    /// drawn.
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

    pub(super) fn search_rows(&self) -> Option<Vec<SearchRow>> {
        if self.model.search_text().is_empty() {
            return None;
        }
        let found = self.search.found?.with(|state| match state {
            WorkerState::Ready(found) | WorkerState::Pending(Some(found)) => found.clone(),
            WorkerState::Pending(None) => None,
        })?;
        let places: HashMap<_, _> = self
            .library
            .notebook()?
            .notes
            .iter()
            .enumerate()
            .map(|(place, note)| (note.id, place))
            .collect();
        Some(
            found
                .into_iter()
                .filter_map(|found| {
                    Some(SearchRow {
                        note: *places.get(&found.note)?,
                        snippet: found.snippet,
                        opens: found.opens,
                    })
                })
                .collect(),
        )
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
