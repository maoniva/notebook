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

    /// The words whose letters stand in `text`, on their own or within a longer word.
    #[must_use]
    pub fn possibly_written_in(&self, text: &str) -> Vec<String> {
        self.words
            .iter()
            .filter(|word| text.contains(word.as_str()))
            .cloned()
            .collect()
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

impl<W: AsRef<str>> Extend<W> for IgnoredWords {
    fn extend<T: IntoIterator<Item = W>>(&mut self, iter: T) {
        for word in iter {
            self.ignore(word.as_ref());
        }
    }
}

impl<W: AsRef<str>> FromIterator<W> for IgnoredWords {
    fn from_iter<T: IntoIterator<Item = W>>(iter: T) -> Self {
        let mut ignored = Self::default();
        ignored.extend(iter);
        ignored
    }
}
