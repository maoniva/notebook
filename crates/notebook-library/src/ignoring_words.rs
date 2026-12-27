use notebook_model::{IgnoredWords, Time};
use notebook_store::{Content, RemoteChangeWritten};

use crate::OpenLibrary;

impl OpenLibrary {
    /// The words the person told Notebook to ignore, in every notebook and on every device, as far as this library
    /// knows.
    #[must_use]
    pub const fn ignored_words(&self) -> &IgnoredWords {
        self.saving.ignored_words.held()
    }

    /// Ignores `word` for good, as it is written, from `time` on. It is saved a short delay after, as an edit is, and
    /// is no undo step.
    pub fn ignore_word(&mut self, word: &str, time: Time) {
        self.saving.ignored_words.ignore(word, time);
    }

    pub(crate) fn follow_remote_ignored_words(&mut self, written: &RemoteChangeWritten) {
        for item in &written.written {
            if let Some(Content::IgnoredWords(words)) = &item.value {
                self.saving.ignored_words.take_in(words);
            }
        }
    }
}
