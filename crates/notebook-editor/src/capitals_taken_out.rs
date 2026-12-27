use std::ops::Range;

use notebook_model::BlockId;

use crate::interface_model::{Replacement, offset_kept_in_text};

#[derive(Clone, Debug)]
struct LetterTakenOut {
    at: usize,
    in_lower_case: String,
}

/// The capitals a person took out of one block at the start of a word, by deleting them, typing over them or an Undo,
/// each with its place in the block's text. A word typed in that place with the same letter in lower case gets no capital.
#[derive(Clone, Debug)]
pub struct CapitalsTakenOut {
    block: BlockId,
    caret: usize,
    letters: Vec<LetterTakenOut>,
}

impl CapitalsTakenOut {
    pub const fn none_in(block: BlockId) -> Self {
        Self {
            block,
            caret: 0,
            letters: Vec::new(),
        }
    }

    /// The capitals that an Undo which made `before` of the block's text into `after` put back in lower case.
    pub fn undone(block: BlockId, caret: usize, before: &str, after: &str) -> Self {
        let mut undone = Self::none_in(block);
        undone.caret = caret;
        let before: Vec<_> = letters_starting_words(before).collect();
        let after: Vec<_> = letters_starting_words(after).collect();
        if before.len() == after.len() {
            for ((_, was), (at, is)) in before.into_iter().zip(after) {
                if was.is_uppercase() && was.to_lowercase().eq([is]) {
                    undone.take_out(at, was);
                }
            }
        }
        undone
    }

    pub const fn block(&self) -> BlockId {
        self.block
    }

    pub const fn is_empty(&self) -> bool {
        self.letters.is_empty()
    }

    /// Whether `caret`, the caret's block and place in it, is still where typing or the Undo left it.
    pub fn caret_is_at(&self, caret: Option<(BlockId, usize)>) -> bool {
        caret == Some((self.block, self.caret))
    }

    /// Follows typing that put the text from `from` to the end of `text_to_caret` in place of `text_replaced`.
    pub fn follow_typed(&mut self, from: usize, text_replaced: &str, text_to_caret: &str) {
        self.caret = text_to_caret.len();
        if text_replaced.is_empty() {
            return;
        }
        let run_before = text_to_caret[..from]
            .rsplit(char::is_whitespace)
            .next()
            .unwrap_or_default();
        let run_start = from - run_before.len();
        let as_it_was = format!("{run_before}{text_replaced}");
        for (at, letter) in letters_starting_words(&as_it_was) {
            if at >= run_before.len() && letter.is_uppercase() {
                self.take_out(run_start + at, letter);
            }
        }
    }

    pub fn follow_platform_replacements(&mut self, replacements: &[Replacement]) {
        let kept = |byte| offset_kept_in_text(self.block, byte, replacements);
        self.caret = kept(self.caret);
        for letter in &mut self.letters {
            letter.at = kept(letter.at);
        }
    }

    /// Whether the word that ended in `range` of `text` starts with a letter taken out as a capital and put back in lower
    /// case. A letter whose place another word took is forgotten.
    pub fn is_put_back_in(&mut self, range: &Range<usize>, text: &str) -> bool {
        let Some((first, _)) = letters_starting_words(&text[range.clone()]).next() else {
            return false;
        };
        let first = range.start + first;
        self.letters.retain(|letter| {
            !range.contains(&letter.at)
                || (letter.at == first && text[first..].starts_with(&letter.in_lower_case))
        });
        self.letters.iter().any(|letter| letter.at == first)
    }

    fn take_out(&mut self, at: usize, letter: char) {
        self.letters.retain(|taken_out| taken_out.at != at);
        self.letters.push(LetterTakenOut {
            at,
            in_lower_case: letter.to_lowercase().collect(),
        });
    }
}

fn letters_starting_words(text: &str) -> impl Iterator<Item = (usize, char)> {
    let mut word_has_started = false;
    text.char_indices().filter(move |(_, character)| {
        let starts_word = character.is_alphanumeric() && !word_has_started;
        word_has_started = !character.is_whitespace() && (word_has_started || starts_word);
        starts_word
    })
}
