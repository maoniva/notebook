use std::ops::Range;

use notebook_model::BlockId;

use crate::interface_model::{Replacement, offset_kept_in_text};

#[derive(Clone, Debug)]
struct LetterTakenOut {
    at: usize,
    in_lower_case: String,
}

/// The capitals a person took out of one block at the start of a word, by deleting them, typing over them or an Undo,
/// each with its place in the block's text as it was.
///
/// A word typed in that place with the same letter in lower case, after the text that stood before it, gets no capital.
#[derive(Clone, Debug)]
pub struct CapitalsTakenOut {
    block: BlockId,
    caret: usize,
    text_as_it_was: String,
    letters: Vec<LetterTakenOut>,
}

impl CapitalsTakenOut {
    pub const fn none_in(block: BlockId) -> Self {
        Self {
            block,
            caret: 0,
            text_as_it_was: String::new(),
            letters: Vec::new(),
        }
    }

    pub const fn block(&self) -> BlockId {
        self.block
    }

    pub const fn is_empty(&self) -> bool {
        self.letters.is_empty()
    }

    /// Whether `caret`, the caret's block and place in it, is still where typing or an Undo left it.
    pub fn caret_is_at(&self, caret: Option<(BlockId, usize)>) -> bool {
        caret == Some((self.block, self.caret))
    }

    /// Follows typing that put the text from `from` to the end of `text_to_caret` in place of `text_replaced`.
    pub fn follow_typed(&mut self, from: usize, text_replaced: &str, text_to_caret: &str) {
        self.caret = text_to_caret.len();
        if !text_replaced.contains(char::is_uppercase) {
            return;
        }
        let as_it_was = format!("{}{text_replaced}", &text_to_caret[..from]);
        let taken_out: Vec<(usize, char)> = letters_starting_words(&as_it_was)
            .filter(|(at, letter)| *at >= from && letter.is_uppercase())
            .collect();
        self.take_out(taken_out, as_it_was);
    }

    /// Follows an Undo that made `before` of the block's text into `after`, with the caret at `caret` of it, and takes out
    /// the capitals it put back in lower case.
    pub fn follow_undo(&mut self, caret: usize, before: &str, after: &str) {
        self.caret = caret;
        let letters_before: Vec<_> = letters_starting_words(before).collect();
        let letters_after: Vec<_> = letters_starting_words(after).collect();
        if letters_before.len() != letters_after.len() {
            return;
        }
        let undone = letters_before.into_iter().zip(letters_after);
        let taken_out: Vec<(usize, char)> = undone
            .filter(|((_, was), (_, is))| was.is_uppercase() && was.to_lowercase().eq([*is]))
            .map(|((_, was), (at, _))| (at, was))
            .collect();
        self.take_out(taken_out, after.to_owned());
    }

    /// Follows `replacements` the platform made in the block, whose text to the caret or beyond was `text_before`.
    pub fn follow_platform_replacements(
        &mut self,
        text_before: &str,
        replacements: &[Replacement],
    ) {
        self.caret = offset_kept_in_text(self.block, self.caret, replacements);
        let agreed = self.length_reading_as_it_was(text_before);
        let within_agreed: Vec<Replacement> = replacements
            .iter()
            .filter(|made| made.over.end.text_offset.get() <= agreed)
            .cloned()
            .collect();
        for letter in &mut self.letters {
            letter.at = offset_kept_in_text(self.block, letter.at, &within_agreed);
        }
        for made in within_agreed.iter().rev() {
            let replaced = made.over.start.text_offset.get()..made.over.end.text_offset.get();
            self.text_as_it_was.replace_range(replaced, &made.text);
        }
    }

    /// Whether the word that ended in `range` of `text` starts with a letter taken out as a capital and put back in lower
    /// case.
    pub fn is_put_back_in(&self, range: &Range<usize>, text: &str) -> bool {
        let first = letters_starting_words(&text[range.clone()]).next();
        first.is_some_and(|(first, _)| {
            self.letters
                .iter()
                .any(|letter| letter.at == range.start + first && self.stands_in(letter, text))
        })
    }

    /// Forgets each letter whose place in `range` of `text` other text took.
    pub fn forget_places_taken_in(&mut self, range: &Range<usize>, text: &str) {
        let kept = self
            .letters
            .iter()
            .filter(|letter| !range.contains(&letter.at) || self.stands_in(letter, text));
        self.letters = kept.cloned().collect();
    }

    fn stands_in(&self, letter: &LetterTakenOut, text: &str) -> bool {
        text.get(letter.at..)
            .is_some_and(|from_letter| from_letter.starts_with(&letter.in_lower_case))
            && self.length_reading_as_it_was(&text[..letter.at]) == letter.at
    }

    fn length_reading_as_it_was(&self, text: &str) -> usize {
        let was_taken_out = |at| self.letters.iter().any(|letter| letter.at == at);
        self.text_as_it_was
            .char_indices()
            .zip(text.chars())
            .find(|((at, was), is)| {
                let same_letter =
                    was.len_utf8() == is.len_utf8() && was.to_lowercase().eq(is.to_lowercase());
                was != is && !(same_letter && was_taken_out(*at))
            })
            .map_or_else(
                || self.text_as_it_was.len().min(text.len()),
                |((at, _), _)| at,
            )
    }

    fn take_out(&mut self, taken_out: Vec<(usize, char)>, as_it_was: String) {
        if taken_out.is_empty() {
            return;
        }
        let agreed = self.length_reading_as_it_was(&as_it_was);
        let text_deleted_before = if agreed == as_it_was.len() {
            self.text_as_it_was.split_off(agreed)
        } else {
            self.letters.retain(|letter| letter.at <= agreed);
            String::new()
        };
        self.text_as_it_was = as_it_was + &text_deleted_before;
        for (at, letter) in taken_out {
            self.letters.retain(|before| before.at != at);
            self.letters.push(LetterTakenOut {
                at,
                in_lower_case: letter.to_lowercase().collect(),
            });
        }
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
