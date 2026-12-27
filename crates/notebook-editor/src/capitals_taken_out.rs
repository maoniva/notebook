use std::ops::Range;

use notebook_model::BlockId;

use crate::interface_model::{Replacement, offset_kept_in_text};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct LetterTakenOut {
    at: usize,
    capital: char,
}

impl LetterTakenOut {
    fn in_lower_case(self) -> char {
        let mut lower_case = self.capital.to_lowercase();
        lower_case.next().unwrap_or(self.capital)
    }
}

/// The capitals a person took out of one block at the start of a word, by deleting them, typing over them or an Undo,
/// each with its place in the remembered text: the block's text as it read when the last one was taken out, and after it
/// what had been deleted there before. The capitals an Undo has given back since, and the platform's replacements, are
/// written into it.
///
/// A word typed in that place with the same letter in lower case, after the text that stood before it, gets no capital.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CapitalsTakenOut {
    block: BlockId,
    caret: usize,
    remembered_text: String,
    letters: Vec<LetterTakenOut>,
}

impl CapitalsTakenOut {
    pub const fn none_in(block: BlockId) -> Self {
        Self {
            block,
            caret: 0,
            remembered_text: String::new(),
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
        let text_deleted_from = format!("{}{text_replaced}", &text_to_caret[..from]);
        let taken_out: Vec<LetterTakenOut> = letters_starting_words(&text_deleted_from)
            .filter(|(at, letter)| *at >= from && letter.is_uppercase())
            .map(|(at, capital)| LetterTakenOut { at, capital })
            .collect();
        self.take_out(taken_out, text_deleted_from);
    }

    /// Follows an Undo that made `before` of the block's text into `after`, with the caret at `caret` of it. Takes out
    /// the capitals it put back in lower case, and forgets those it gave back.
    pub fn follow_undo(&mut self, caret: usize, before: &str, after: &str) {
        self.caret = caret;
        self.forget_given_back(after);
        let letters_before: Vec<_> = letters_starting_words(before).collect();
        let letters_after: Vec<_> = letters_starting_words(after).collect();
        if letters_before.len() != letters_after.len() {
            return;
        }
        let mut taken_out = Vec::new();
        for ((at_before, capital), (at, is)) in letters_before.into_iter().zip(letters_after).rev()
        {
            let letter = LetterTakenOut { at, capital };
            if capital.is_uppercase() && letter.in_lower_case() == is {
                self.change_remembered_letter(at_before, capital, is);
                taken_out.push(letter);
            }
        }
        self.take_out(taken_out, after.to_owned());
    }

    /// Follows `replacements` the platform made in the block, whose text to the caret or beyond was `text_before`.
    pub fn follow_platform_replacements(
        &mut self,
        text_before: &str,
        replacements: &[Replacement],
    ) {
        self.caret = offset_kept_in_text(self.block, self.caret, replacements);
        let length_as_remembered = self.length_reading_as_remembered(text_before);
        let in_remembered_text = replacements
            .iter()
            .filter(|made| made.range_in_block().end <= length_as_remembered);
        for made in in_remembered_text.rev() {
            self.replace_remembered(made.range_in_block(), &made.text);
        }
    }

    /// Whether the first word in `range` of `text` starts with a letter taken out as a capital and put back in lower
    /// case, after the text that stood before it.
    pub fn is_put_back_in(&self, range: &Range<usize>, text: &str) -> bool {
        let first = letters_starting_words(&text[range.clone()]).next();
        first.is_some_and(|(first, _)| {
            let at = range.start + first;
            self.letters.iter().any(|letter| {
                letter.at == at && self.stands_in_its_place(letter.in_lower_case(), at, text)
            })
        })
    }

    fn stands_in_its_place(&self, character: char, at: usize, text: &str) -> bool {
        text.get(at..)
            .is_some_and(|from_place| from_place.starts_with(character))
            && self.length_reading_as_remembered(&text[..at]) == at
    }

    fn length_reading_as_remembered(&self, text: &str) -> usize {
        let was_taken_out = |at| self.letters.iter().any(|letter| letter.at == at);
        self.remembered_text
            .char_indices()
            .zip(text.chars())
            .find(|((at, was), is)| {
                let same_letter =
                    was.len_utf8() == is.len_utf8() && was.to_lowercase().eq(is.to_lowercase());
                was != is && !(same_letter && was_taken_out(*at))
            })
            .map_or_else(
                || self.remembered_text.len().min(text.len()),
                |((at, _), _)| at,
            )
    }

    fn forget_given_back(&mut self, text: &str) {
        self.letters.sort_by_key(|letter| letter.at);
        let mut index = 0;
        while let Some(&letter) = self.letters.get(index) {
            if self.stands_in_its_place(letter.capital, letter.at, text) {
                self.letters.remove(index);
                self.change_remembered_letter(letter.at, letter.in_lower_case(), letter.capital);
            } else {
                index += 1;
            }
        }
    }

    fn change_remembered_letter(&mut self, at: usize, letter_before: char, letter_after: char) {
        let from_place = self.remembered_text.get(at..);
        if from_place.is_some_and(|from_place| from_place.starts_with(letter_before)) {
            let range = at..at + letter_before.len_utf8();
            self.replace_remembered(range, letter_after.encode_utf8(&mut [0; 4]));
        }
    }

    fn replace_remembered(&mut self, range: Range<usize>, text: &str) {
        for letter in &mut self.letters {
            if letter.at > range.start {
                letter.at = range.start + text.len() + letter.at.saturating_sub(range.end);
            }
        }
        self.remembered_text.replace_range(range, text);
    }

    fn take_out(&mut self, taken_out: Vec<LetterTakenOut>, text: String) {
        if taken_out.is_empty() {
            return;
        }
        self.remember_text(text);
        for letter in taken_out {
            self.letters.retain(|before| before.at != letter.at);
            self.letters.push(letter);
        }
    }

    fn remember_text(&mut self, text: String) {
        let length_as_remembered = self.length_reading_as_remembered(&text);
        let deleted_after_it = if length_as_remembered == text.len() {
            self.remembered_text.split_off(length_as_remembered)
        } else {
            self.letters
                .retain(|letter| letter.at <= length_as_remembered);
            String::new()
        };
        self.remembered_text = text + &deleted_after_it;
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
