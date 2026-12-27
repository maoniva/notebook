use notebook_store::{SearchHit, SearchRequest, StorageRequest};

use crate::awaited_answers::AwaitedAnswer;
use crate::open_library::OpenLibrary;

/// The answer to the latest search: the search text it answers and its search hits.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SearchAnswer {
    /// The search text it answers.
    pub text: String,
    /// The search hits, in the note order.
    pub hits: Vec<SearchHit>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Searching {
    latest: u64,
    latest_text: String,
    answer: Option<SearchAnswer>,
    answer_taken_in: bool,
}

impl OpenLibrary {
    /// Asks storage for the notes of the open notebook that hold the words of `text`, without waiting, after
    /// whatever was sent before, such as a save. An answer to an earlier search that comes after it is dropped. Empty
    /// text searches nothing and lets go of the answer.
    pub fn search(&mut self, text: &str) {
        self.searching.latest += 1;
        text.clone_into(&mut self.searching.latest_text);
        if text.is_empty() {
            self.searching.answer = None;
            return;
        }
        let Some(notebook) = self.notebook.as_ref() else {
            return;
        };
        let request = SearchRequest {
            text: text.to_owned(),
            notebook: notebook.id,
            note_order: self.note_order,
        };
        let search = self.searching.latest;
        self.send(
            StorageRequest::Search(request),
            AwaitedAnswer::Search(search),
        );
    }

    /// The answer to the latest search, once it is in; `None` before it, and while nothing is searched.
    #[must_use]
    pub const fn search_answer(&self) -> Option<&SearchAnswer> {
        self.searching.answer.as_ref()
    }

    /// The text of the latest search asked for, whose answer may not be in yet; empty when nothing is searched.
    #[must_use]
    pub fn text_searched(&self) -> &str {
        &self.searching.latest_text
    }

    /// Whether the answer to the latest search was taken in since this was last asked.
    pub const fn took_in_search_answer(&mut self) -> bool {
        let taken = self.searching.answer_taken_in;
        self.searching.answer_taken_in = false;
        taken
    }

    pub(crate) fn take_in_search_hits(&mut self, search: u64, hits: Vec<SearchHit>) {
        if search == self.searching.latest {
            self.searching.answer_taken_in = true;
            self.searching.answer = Some(SearchAnswer {
                text: self.searching.latest_text.clone(),
                hits,
            });
        }
    }
}
