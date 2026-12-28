use std::ops::Range;

use host_contract::{CorrectedWords, PlatformReplacement};

/// Which of the replacements that the app has a switch of its own over it asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplacementsAskedFor {
    /// The misspelled words that may be corrected.
    pub corrected_words: CorrectedWords,
    /// Capitals may be put in.
    pub capitals: bool,
}

/// Takes the misspelled words of a text from the platform's checker, on whichever thread it answers.
///
/// They are UTF-8 byte offsets into the text, on character boundaries, in order and not overlapping.
pub type MisspelledWordsFound = Box<dyn FnOnce(Vec<Range<usize>>) + Send>;

/// Takes the spellings suggested for a word, the best first, on whichever thread the platform's checker answers.
pub type SpellingsSuggested = Box<dyn FnOnce(Vec<String>) + Send>;

/// Takes what the platform puts in place of text just typed, on whichever thread the platform's checker answers.
///
/// Each range is UTF-8 byte offsets into the text, on character boundaries, and they are in order and not overlapping.
pub type TypedTextReplaced = Box<dyn FnOnce(Vec<PlatformReplacement>) + Send>;

/// What finds misspelled words on the platform and suggests spellings for them, away from the main thread.
pub trait PlatformSpellingSuggester: std::fmt::Debug {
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
}

/// The platform's checker of spelling, which works away from the main thread and also replaces typed text and learns
/// words.
pub trait PlatformSpellChecker: PlatformSpellingSuggester {
    /// Has found what the platform puts in place of the text just typed, `replaceable` of `text` as UTF-8 byte offsets
    /// into it, a corrected word and capitals only as `asked_for` and every other kind by the platform's own switch for
    /// it, and returns at once. `replaced` is called once, later or before this returns, from any thread.
    fn replace_typed(
        &mut self,
        text: String,
        replaceable: Range<usize>,
        asked_for: ReplacementsAskedFor,
        replaced: TypedTextReplaced,
    );

    /// Puts `word` in the person's own dictionary, before any text asked about after this is checked.
    fn learn_spelling(&mut self, word: String);
}
