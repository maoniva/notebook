use std::ops::Range;

use notebook_model::IgnoredWords;

/// The misspelled words of one block's text, and the text they lie in: the platform's checker's last answer while they
/// are fresh, and otherwise what is left of it in the text as it is now.
#[derive(Clone, Debug)]
pub struct MisspelledWords {
    text: String,
    ranges: Vec<Range<usize>>,
    fresh: bool,
}

impl MisspelledWords {
    /// The words a checker found in `text`, but for those the person ignored.
    #[must_use]
    pub fn found_in(text: String, found: Vec<Range<usize>>, ignored: &IgnoredWords) -> Self {
        let mut words = Self {
            text,
            ranges: found,
            fresh: true,
        };
        words.leave_out_ignored(ignored);
        words
    }

    /// The words, as UTF-8 byte offsets into the text, in order.
    #[must_use]
    pub fn ranges(&self) -> &[Range<usize>] {
        &self.ranges
    }

    /// Whether they are the answer about the text as it is now.
    #[must_use]
    pub const fn are_fresh(&self) -> bool {
        self.fresh
    }

    /// Whether the text they lie in reads `text`.
    #[must_use]
    pub fn are_of(&self, text: &str) -> bool {
        self.text == text
    }

    /// Lets go of every place that reads `word`, which the checker now knows, so that the answer is old.
    pub fn let_go_of(&mut self, word: &str) {
        let text = &self.text;
        self.ranges.retain(|range| text[range.clone()] != *word);
        self.fresh = false;
    }

    /// Lets go of the words the person ignored. The answer about the others stands.
    pub fn leave_out_ignored(&mut self, ignored: &IgnoredWords) {
        let text = &self.text;
        self.ranges
            .retain(|range| !ignored.holds(&text[range.clone()]));
    }

    /// Follows the block's text becoming `text`, so that the answer is old.
    pub fn follow_text(&mut self, text: &str) {
        self.ranges = self.carried_to(text);
        text.clone_into(&mut self.text);
        self.fresh = false;
    }

    /// The words that still stand in `text`, as ranges of it.
    #[must_use]
    pub fn carried_to(&self, text: &str) -> Vec<Range<usize>> {
        carried_over(&self.ranges, &self.text, text)
    }
}

/// The words of `before`, given as ranges, that still stand in `after` with no change to them or beside them, as ranges
/// of `after`: each lies wholly in the start or in the end the two texts have in common.
#[must_use]
pub fn carried_over(words: &[Range<usize>], before: &str, after: &str) -> Vec<Range<usize>> {
    if before == after {
        return words.to_vec();
    }
    let shorter = before.len().min(after.len());
    let common_start = common_length(before.bytes(), after.bytes()).min(shorter);
    let common_end = common_length(before.bytes().rev(), after.bytes().rev());
    let common_end = common_end.min(shorter - common_start);
    let end_begins = before.len() - common_end;
    words
        .iter()
        .filter_map(|word| {
            if word.end < common_start {
                return Some(word.clone());
            }
            let moved = |offset: usize| offset - end_begins + after.len() - common_end;
            (word.start > end_begins).then(|| moved(word.start)..moved(word.end))
        })
        .collect()
}

fn common_length(before: impl Iterator<Item = u8>, after: impl Iterator<Item = u8>) -> usize {
    before
        .zip(after)
        .take_while(|(one, other)| one == other)
        .count()
}
