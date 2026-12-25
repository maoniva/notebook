use std::ops::Range;

/// Takes the misspelled words of a text from the platform's checker, on whichever thread it answers.
///
/// They are UTF-8 byte offsets into the text, on character boundaries, in order and not overlapping.
pub type MisspelledWordsFound = Box<dyn FnOnce(Vec<Range<usize>>) + Send>;

/// Takes the spellings suggested for a word, the best first, on whichever thread the platform's checker answers.
pub type SpellingsSuggested = Box<dyn FnOnce(Vec<String>) + Send>;

/// The platform's checker of spelling, which works away from the main thread.
pub trait PlatformSpellChecker: std::fmt::Debug {
    /// Has the misspelled words of `text` found, and returns at once. `found` is called once, later or before this
    /// returns, from any thread.
    fn find_misspelled_words(&mut self, text: String, found: MisspelledWordsFound);

    /// Has spellings suggested for `word`, given as UTF-8 byte offsets into `text`, and returns at once. `suggested` is
    /// called once, later or before this returns, from any thread.
    fn suggest_spellings(
        &mut self,
        text: String,
        word: Range<usize>,
        suggested: SpellingsSuggested,
    );

    /// Puts `word` in the person's own dictionary, before any text asked about after this is checked.
    fn learn_spelling(&mut self, word: String);

    /// Finds `word` misspelled no more in any text asked about after this, for as long as this checker lives.
    fn ignore_spelling(&mut self, word: String);
}
