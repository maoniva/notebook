use std::ops::Range;

use host_contract::PlatformReplacement;
use host_shared::{CheckerReplacements, TypingSwitches, typed_text_replacements};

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

const TEXT_REPLACEMENTS: &[(&str, &str)] = &[("omw", "on my way"), ("hl", "hello")];

/// What a platform puts in place of typed text, each kind with a switch of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlatformReplacementKind {
    /// A misspelled word corrected. The app is told of this switch, and says itself whether to correct.
    CorrectedWords,
    /// A text the person has given a short form for.
    TextReplacements,
    /// Smart quotes.
    Quotes,
    /// Dashes for hyphens, and an ellipsis for three full stops.
    Dashes,
    /// A capital at a sentence's start, and "I".
    Capitals,
    /// A full stop for two spaces.
    FullStops,
}

/// The test host's checker of spelling, which finds a fixed short list of words misspelled and every other word right.
///
/// It keeps the words it was taught and told to ignore, for a test to read, and asks no dictionary of the system's. Every
/// switch for what is put in place of typed text starts off.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TestSpellChecker {
    learned: Vec<String>,
    ignored: Vec<String>,
    switched_on: Vec<PlatformReplacementKind>,
}

impl TestSpellChecker {
    /// The misspelled words of `text`, as UTF-8 byte offsets into it, in order: "recieve", "teh", "anothr",
    /// "somethign", "dosen't" with either apostrophe, and "xqzvk", in any case of letters, but for those learned or
    /// ignored as they are written.
    #[must_use]
    pub fn misspelled_words(&self, text: &str) -> Vec<Range<usize>> {
        let mut words = words_of(text);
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

    /// Turns the platform's switch for `kind` on or off.
    pub fn switch(&mut self, kind: PlatformReplacementKind, on: bool) {
        self.switched_on.retain(|switched| *switched != kind);
        if on {
            self.switched_on.push(kind);
        }
    }

    /// Whether any switch is on.
    #[must_use]
    pub const fn replaces_anything(&self) -> bool {
        !self.switched_on.is_empty()
    }

    fn is_on(&self, kind: PlatformReplacementKind) -> bool {
        self.switched_on.contains(&kind)
    }

    /// What is put in place of the text just typed, `replaceable` of `text`, by the switches: each misspelled word's
    /// first suggestion, when `with_corrected_words` says so, "on my way" for "omw" and "hello" for "hl", smart quotes,
    /// dashes and ellipses, "I" for "i", capitals and full stops.
    #[must_use]
    pub fn replace_typed(
        &self,
        text: &str,
        replaceable: &Range<usize>,
        with_corrected_words: bool,
    ) -> Vec<PlatformReplacement> {
        let mut from_checker = CheckerReplacements::default();
        if with_corrected_words {
            from_checker.corrected_words = self
                .misspelled_words(text)
                .into_iter()
                .filter_map(|word| {
                    let best = self.suggested_spellings(&text[word.clone()]);
                    Some(PlatformReplacement {
                        range: word,
                        text: best.into_iter().next()?,
                    })
                })
                .collect();
        }
        if self.is_on(PlatformReplacementKind::TextReplacements) {
            from_checker.text_replacements = words_replaced(text, TEXT_REPLACEMENTS);
        }
        if self.is_on(PlatformReplacementKind::Quotes) {
            from_checker.punctuation.extend(smart_quotes(text));
        }
        if self.is_on(PlatformReplacementKind::Dashes) {
            from_checker.punctuation.extend(dashes(text));
        }
        let capitals = self.is_on(PlatformReplacementKind::Capitals);
        if capitals {
            from_checker.capitals_for_i = words_replaced(text, &[("i", "I")]);
        }
        let switches = TypingSwitches {
            capitals,
            full_stops: self.is_on(PlatformReplacementKind::FullStops),
        };
        typed_text_replacements(text, replaceable, from_checker, switches)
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

fn words_of(text: &str) -> Vec<Range<usize>> {
    let mut words = Vec::new();
    let mut start = None;
    for (at, character) in text.char_indices().chain([(text.len(), ' ')]) {
        if is_in_a_word(character) {
            start.get_or_insert(at);
        } else if let Some(start) = start.take() {
            words.push(start..at);
        }
    }
    words
}

fn words_replaced(text: &str, listed: &[(&str, &str)]) -> Vec<PlatformReplacement> {
    words_of(text)
        .into_iter()
        .filter_map(|word| {
            let (_, put) = listed
                .iter()
                .find(|(written, _)| *written == &text[word.clone()])?;
            Some(PlatformReplacement {
                range: word,
                text: (*put).to_owned(),
            })
        })
        .collect()
}

fn smart_quotes(text: &str) -> Vec<PlatformReplacement> {
    let mut before = None;
    let mut quotes = Vec::new();
    for (at, character) in text.char_indices() {
        let opens = before.is_none_or(|before: char| {
            before.is_whitespace() || matches!(before, '(' | '[' | '{' | '“' | '‘' | '—')
        });
        let smart = match (character, opens) {
            ('"', true) => '“',
            ('"', false) => '”',
            ('\'', true) => '‘',
            ('\'', false) => '\u{2019}',
            _ => character,
        };
        if smart != character {
            quotes.push(PlatformReplacement {
                range: at..at + 1,
                text: smart.to_string(),
            });
        }
        before = Some(smart);
    }
    quotes
}

fn dashes(text: &str) -> Vec<PlatformReplacement> {
    let mut dashes = Vec::new();
    let mut at = 0;
    while let Some(mark) = text[at..].chars().next() {
        let length = match mark {
            '-' | '.' => text[at..].len() - text[at..].trim_start_matches(mark).len(),
            _ => mark.len_utf8(),
        };
        let put = match (mark, length) {
            ('-', 2 | 3) => Some("—"),
            ('.', 3) => Some("…"),
            _ => None,
        };
        dashes.extend(put.map(|put| PlatformReplacement {
            range: at..at + length,
            text: put.to_owned(),
        }));
        at += length;
    }
    dashes
}

fn is_in_a_word(character: char) -> bool {
    character.is_alphanumeric() || matches!(character, '\'' | '\u{2019}')
}
