use std::ops::Range;

const MISSPELLED_WORDS: &[&str] = &["recieve", "teh", "anothr", "somethign", "dosen't", "xqzvk"];

/// The test host's checker of spelling, which finds a fixed short list of words misspelled and every other word right.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TestSpellChecker;

impl TestSpellChecker {
    /// The misspelled words of `text`, as UTF-8 byte offsets into it, in order: "recieve", "teh", "anothr",
    /// "somethign", "dosen't" with either apostrophe, and "xqzvk", in any case of letters.
    #[must_use]
    pub fn misspelled_words(self, text: &str) -> Vec<Range<usize>> {
        let mut words = Vec::new();
        let mut start = None;
        for (at, character) in text.char_indices().chain([(text.len(), ' ')]) {
            if is_in_a_word(character) {
                start.get_or_insert(at);
            } else if let Some(start) = start.take() {
                words.push(start..at);
            }
        }
        words.retain(|word| {
            let written = text[word.clone()].to_lowercase().replace('\u{2019}', "'");
            MISSPELLED_WORDS.contains(&written.as_str())
        });
        words
    }
}

fn is_in_a_word(character: char) -> bool {
    character.is_alphanumeric() || matches!(character, '\'' | '\u{2019}')
}
