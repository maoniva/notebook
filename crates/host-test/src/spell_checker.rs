use std::ops::Range;

const MISSPELLED_WORDS: &[(&str, &[&str])] = &[
    ("recieve", &["receive", "relieve"]),
    ("teh", &["the", "ten"]),
    ("anothr", &["another"]),
    (
        "somethign",
        &[
            "something",
            "some thing",
            "somethings",
            "seething",
            "soothing",
            "smoothing",
        ],
    ),
    ("dosen't", &["doesn't"]),
    ("xqzvk", &[]),
];

/// The test host's checker of spelling, which finds a fixed short list of words misspelled and every other word right.
///
/// It keeps the words it was taught and told to ignore, for a test to read, and asks no dictionary of the system's.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TestSpellChecker {
    learned: Vec<String>,
    ignored: Vec<String>,
}

impl TestSpellChecker {
    /// The misspelled words of `text`, as UTF-8 byte offsets into it, in order: "recieve", "teh", "anothr",
    /// "somethign", "dosen't" with either apostrophe, and "xqzvk", in any case of letters, but for those learned or
    /// ignored as they are written.
    #[must_use]
    pub fn misspelled_words(&self, text: &str) -> Vec<Range<usize>> {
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
            let written = &text[word.clone()];
            let let_be = self
                .learned
                .iter()
                .chain(&self.ignored)
                .any(|word| word == written);
            !let_be && spellings_listed_for(written).is_some()
        });
        words
    }

    /// The spellings suggested for `word`, the best first, each with a capital first letter where `word` has one and
    /// with its apostrophe: none for "xqzvk" and for a word that is not on the list.
    #[must_use]
    pub fn suggested_spellings(&self, word: &str) -> Vec<String> {
        let capital = word.starts_with(char::is_uppercase);
        spellings_listed_for(word)
            .unwrap_or_default()
            .iter()
            .map(|spelling| {
                let spelling = if word.contains('\u{2019}') {
                    spelling.replace('\'', "\u{2019}")
                } else {
                    (*spelling).to_owned()
                };
                if capital {
                    spelling[..1].to_uppercase() + &spelling[1..]
                } else {
                    spelling
                }
            })
            .collect()
    }

    /// Finds `word`, as it is written, misspelled no more.
    pub fn learn(&mut self, word: String) {
        self.learned.push(word);
    }

    /// Finds `word`, as it is written, misspelled no more until the app closes.
    pub fn ignore(&mut self, word: String) {
        self.ignored.push(word);
    }

    /// Forgets the words it was told to ignore, as when the app closes.
    pub fn forget_ignored_words(&mut self) {
        self.ignored.clear();
    }

    /// The words it was taught, in order.
    #[must_use]
    pub fn learned_words(&self) -> &[String] {
        &self.learned
    }
}

fn spellings_listed_for(written: &str) -> Option<&'static [&'static str]> {
    let listed = written.to_lowercase().replace('\u{2019}', "'");
    MISSPELLED_WORDS
        .iter()
        .find(|(word, _)| *word == listed)
        .map(|(_, spellings)| *spellings)
}

fn is_in_a_word(character: char) -> bool {
    character.is_alphanumeric() || matches!(character, '\'' | '\u{2019}')
}
