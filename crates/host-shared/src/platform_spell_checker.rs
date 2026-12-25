use std::ops::Range;

/// Takes the misspelled words of a text from the platform's checker, on whichever thread it answers.
///
/// They are UTF-8 byte offsets into the text, on character boundaries, in order and not overlapping.
pub type MisspelledWordsFound = Box<dyn FnOnce(Vec<Range<usize>>) + Send>;

/// The platform's checker of spelling, which works away from the main thread.
pub trait PlatformSpellChecker: std::fmt::Debug {
    /// Has the misspelled words of `text` found, and returns at once. `found` is called once, later or before this
    /// returns, from any thread.
    fn find_misspelled_words(&mut self, text: String, found: MisspelledWordsFound);
}
