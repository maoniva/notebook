use std::collections::BTreeSet;

/// The words the person told Notebook to ignore, as they are written, in the order of their bytes, each once and none
/// empty.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct IgnoredWords {
    words: BTreeSet<String>,
}

impl IgnoredWords {
    /// Ignores `word` too, and says whether it was not ignored before. An empty word is none.
    pub fn ignore(&mut self, word: &str) -> bool {
        !word.is_empty() && self.words.insert(word.to_owned())
    }

    /// Whether `word` is ignored, as it is written: another capital is another word.
    #[must_use]
    pub fn holds(&self, word: &str) -> bool {
        self.words.contains(word)
    }

    /// Whether `text` holds an ignored word as a word of its own, with no letter or digit beside it.
    #[must_use]
    pub fn are_in(&self, text: &str) -> bool {
        self.words.iter().any(|word| {
            text.match_indices(word.as_str()).any(|(start, _)| {
                let before = text[..start].chars().next_back();
                let after = text[start + word.len()..].chars().next();
                ![before, after]
                    .into_iter()
                    .flatten()
                    .any(char::is_alphanumeric)
            })
        })
    }

    /// The words, in the order of their bytes.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = &str> {
        self.words.iter().map(String::as_str)
    }

    /// Whether no word is ignored.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }
}

impl Extend<String> for IgnoredWords {
    fn extend<T: IntoIterator<Item = String>>(&mut self, iter: T) {
        self.words
            .extend(iter.into_iter().filter(|word| !word.is_empty()));
    }
}

impl FromIterator<String> for IgnoredWords {
    fn from_iter<T: IntoIterator<Item = String>>(iter: T) -> Self {
        let mut ignored = Self::default();
        ignored.extend(iter);
        ignored
    }
}
