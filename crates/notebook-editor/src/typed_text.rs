use std::ops::Range;

use host_contract::{PlatformReplacement, RequestId};
use notebook_model::{Block, BlockId};

use crate::interface_model::{Replacement, offset_kept_in_text};

const APOSTROPHES: &[char] = &['\'', '\u{2019}'];
const QUOTES_AND_CLOSING_BRACKETS: &[char] = &[
    '"', '\'', '“', '”', '‘', '\u{2019}', '«', '»', ')', ']', '}',
];

/// A stretch of one block's text, as UTF-8 byte offsets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StretchOfBlock {
    /// The block.
    pub block: BlockId,
    /// The stretch of its text.
    pub range: Range<usize>,
}

impl StretchOfBlock {
    const fn overlaps(&self, range: &Range<usize>) -> bool {
        self.range.start < range.end && range.start < self.range.end
    }

    fn kept_in_text(&self, replacements: &[Replacement]) -> Self {
        let kept = |byte| offset_kept_in_text(self.block, byte, replacements);
        Self {
            block: self.block,
            range: kept(self.range.start)..kept(self.range.end),
        }
    }
}

/// A place in a block whose typed text the platform is asked about, for the request to be made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplaceablePlace {
    place: StretchOfBlock,
    keeps_lower_case: bool,
    caret_moved: bool,
}

impl ReplaceablePlace {
    /// The stretch of the block's text that may be replaced.
    #[must_use]
    pub const fn stretch(&self) -> &StretchOfBlock {
        &self.place
    }

    /// Whether it holds a letter the person typed in lower case in place of a capital, so that no capital goes there.
    #[must_use]
    pub const fn keeps_lower_case(&self) -> bool {
        self.keeps_lower_case
    }
}

#[derive(Clone, Debug)]
struct UnansweredRequest {
    id: RequestId,
    asked: ReplaceablePlace,
}

/// Text that text input put into a block in place of `replaced`, which is empty where it typed straight on.
#[derive(Clone, Debug)]
pub struct TypedChange<'a> {
    /// The block typed in.
    pub block: BlockId,
    /// The text replaced, in the block as it was.
    pub replaced: Range<usize>,
    /// What it read.
    pub text_replaced: &'a str,
    /// The block's text once changed, up to the end of the text typed.
    pub text_to_caret: &'a str,
}

#[derive(Clone, Debug)]
struct DeletedCapital {
    block: BlockId,
    at: usize,
    in_lower_case: String,
}

/// What a person has typed at the caret and what the platform was asked to put in its place.
///
/// The typed stretch is the text that text input has put in one block, in one piece, ending at the caret. A word the
/// platform put in is final, so that no later answer replaces it, until the person goes on writing it. A letter typed in
/// lower case where the person has just taken out its capital stays so.
#[derive(Clone, Debug, Default)]
pub struct TypedText {
    stretch: Option<StretchOfBlock>,
    final_words: Vec<StretchOfBlock>,
    lower_case_kept: Option<StretchOfBlock>,
    capital_deleted: Option<DeletedCapital>,
    unanswered: Vec<UnansweredRequest>,
}

impl TypedText {
    /// Follows text typed, or deleted where nothing was put in, and gives the place to ask about when it ends a word.
    pub fn follow_typed(&mut self, change: &TypedChange<'_>) -> Option<ReplaceablePlace> {
        let TypedChange {
            block,
            replaced,
            text_to_caret,
            ..
        } = change;
        let block = *block;
        self.follow_letter_put_back(change);
        let end = text_to_caret.len();
        let stretch = self
            .stretch
            .take()
            .filter(|stretch| stretch.block == block && stretch.range.end == replaced.end);
        let put = &text_to_caret[replaced.start..];
        let types_straight_on = stretch.is_some() && !put.is_empty();
        self.unanswered.retain(|request| {
            let place = &request.asked.place;
            place.block != block
                || (types_straight_on
                    && !request.asked.caret_moved
                    && place.range.end <= replaced.start)
        });
        let was_typed_on = stretch.is_some();
        self.final_words.retain(|word| {
            word.block != block
                || (was_typed_on
                    && !word.overlaps(replaced)
                    && !goes_on_writing(&word.range, replaced.start, text_to_caret))
        });
        if stretch.is_none() {
            self.note_caret_moved();
        }
        let start = stretch.map_or(replaced.start, |stretch| {
            stretch.range.start.min(replaced.start)
        });
        self.stretch = (was_typed_on || !put.is_empty()).then_some(StretchOfBlock {
            block,
            range: start..end,
        });
        self.let_go_of_final_words_not_held();
        if put.is_empty() {
            return None;
        }
        let range = replaceable_once_typed(text_to_caret, start)?;
        Some(self.place_typed(block, range))
    }

    fn follow_letter_put_back(&mut self, change: &TypedChange<'_>) {
        let TypedChange {
            block,
            replaced,
            text_replaced,
            text_to_caret,
        } = change;
        let kept = self
            .lower_case_kept
            .take_if(|kept| kept.block != *block || kept.overlaps(replaced))
            .filter(|kept| kept.block == *block && kept.range.start == replaced.start);
        let deleted_now = text_replaced
            .chars()
            .next()
            .filter(|letter| letter.is_uppercase() || kept.is_some())
            .map(|letter| DeletedCapital {
                block: *block,
                at: replaced.start,
                in_lower_case: letter.to_lowercase().collect(),
            });
        let deleted_before = self
            .capital_deleted
            .take()
            .filter(|deleted| deleted.block == *block && deleted.at == replaced.start);
        let deleted = deleted_now.or(deleted_before);
        let put = &text_to_caret[replaced.start..];
        if put.is_empty() {
            self.capital_deleted = deleted;
        } else if let Some(letter) = deleted
            .map(|deleted| deleted.in_lower_case)
            .filter(|letter| put.starts_with(letter.as_str()))
        {
            self.lower_case_kept = Some(StretchOfBlock {
                block: *block,
                range: replaced.start..replaced.start + letter.len(),
            });
        }
    }

    fn place_typed(&self, block: BlockId, range: Range<usize>) -> ReplaceablePlace {
        let keeps_lower_case = self
            .lower_case_kept
            .as_ref()
            .is_some_and(|kept| kept.block == block && kept.overlaps(&range));
        ReplaceablePlace {
            place: StretchOfBlock { block, range },
            keeps_lower_case,
            caret_moved: false,
        }
    }

    /// Whether `range` of `block` lies in the text just typed, and ends where it does.
    #[must_use]
    pub fn ends_with(&self, block: BlockId, range: &Range<usize>) -> bool {
        self.stretch.as_ref().is_some_and(|stretch| {
            stretch.block == block
                && stretch.range.start <= range.start
                && stretch.range.end == range.end
        })
    }

    /// Follows a line break typed in `block`, which has left `text` in it, once any text typed before the break is
    /// followed, and gives the place to ask about. What is typed next starts a stretch in `next_block`.
    pub fn follow_line_break(
        &mut self,
        block: BlockId,
        text: &str,
        next_block: BlockId,
    ) -> Option<ReplaceablePlace> {
        let ended = self
            .stretch
            .take()
            .filter(|stretch| stretch.block == block && stretch.range.end == text.len());
        if ended.is_none() {
            self.note_caret_moved();
        }
        self.unanswered
            .retain(|request| request.asked.place.block != block || !request.asked.caret_moved);
        self.stretch = Some(StretchOfBlock {
            block: next_block,
            range: 0..0,
        });
        let range = replaceable_at_end(text, ended?.range.start);
        (!range.is_empty()).then(|| self.place_typed(block, range))
    }

    /// Forgets what was typed and asked in the blocks that `changed` names, whose text something other than typing
    /// changed, or whose line break at either end it took out.
    pub fn forget_in(&mut self, changed: impl Fn(BlockId) -> bool) {
        self.unanswered
            .retain(|request| !changed(request.asked.place.block));
        self.final_words.retain(|word| !changed(word.block));
        self.lower_case_kept.take_if(|kept| changed(kept.block));
        self.capital_deleted
            .take_if(|deleted| changed(deleted.block));
        if self
            .stretch
            .as_ref()
            .is_some_and(|stretch| changed(stretch.block))
        {
            self.stretch = None;
            self.note_caret_moved();
        }
    }

    /// Lets go of the typed stretch unless `caret`, the caret's block and place in it, is still at its end.
    pub fn follow_caret(&mut self, caret: Option<(BlockId, usize)>) {
        self.capital_deleted
            .take_if(|deleted| caret != Some((deleted.block, deleted.at)));
        let at_end = self
            .stretch
            .as_ref()
            .is_some_and(|stretch| caret == Some((stretch.block, stretch.range.end)));
        if !at_end {
            self.stretch = None;
            self.lower_case_kept = None;
            self.note_caret_moved();
            self.let_go_of_final_words_not_held();
        }
    }

    fn note_caret_moved(&mut self) {
        for request in &mut self.unanswered {
            request.asked.caret_moved = true;
        }
    }

    fn let_go_of_final_words_not_held(&mut self) {
        let held = |word: &StretchOfBlock| {
            self.stretch
                .iter()
                .chain(self.unanswered.iter().map(|request| &request.asked.place))
                .any(|holder| holder.block == word.block && holder.overlaps(&word.range))
        };
        let kept = self.final_words.iter().filter(|word| held(word)).cloned();
        self.final_words = kept.collect();
    }

    /// Keeps the request `id` made for `asked`, until it is answered or forgotten.
    pub fn keep_request(&mut self, id: RequestId, asked: ReplaceablePlace) {
        self.unanswered.push(UnansweredRequest { id, asked });
    }

    /// Takes out every request, to be made again in the same order.
    pub fn take_requests(&mut self) -> Vec<ReplaceablePlace> {
        self.unanswered
            .drain(..)
            .map(|request| request.asked)
            .collect()
    }

    /// The place the request `id` asked about, which is answered now, or `None` when it was forgotten or is another's.
    pub fn take_request(&mut self, id: RequestId) -> Option<StretchOfBlock> {
        let index = self
            .unanswered
            .iter()
            .position(|request| request.id == id)?;
        Some(self.unanswered.remove(index).asked.place)
    }

    /// The replacements among `answered` that may be made in `place` of `text`: in order, wholly in the place, over no
    /// final word, and with new text that a block can hold.
    #[must_use]
    pub fn replacements_to_make(
        &self,
        place: &StretchOfBlock,
        text: &str,
        answered: Vec<PlatformReplacement>,
    ) -> Vec<PlatformReplacement> {
        let mut free_from = place.range.start;
        answered
            .into_iter()
            .filter(|made| {
                let range = &made.range;
                let is_final = self
                    .final_words
                    .iter()
                    .any(|word| word.block == place.block && word.overlaps(range));
                let may_be_made = free_from <= range.start
                    && range.start < range.end
                    && range.end <= place.range.end
                    && text
                        .get(range.clone())
                        .is_some_and(|replaced| replaced != made.text)
                    && Block::text_problem(&made.text).is_none()
                    && !is_final;
                if may_be_made {
                    free_from = range.end;
                }
                may_be_made
            })
            .collect()
    }

    /// Follows `replacements` the platform made in `block`, and takes out the requests to make again since their text
    /// has changed.
    pub fn follow_platform_replacements(
        &mut self,
        block: BlockId,
        replacements: &[Replacement],
    ) -> Vec<ReplaceablePlace> {
        let Some(first) = replacements.first() else {
            return Vec::new();
        };
        let first_end = first.over.end.text_offset.get();
        let first_start = first.over.start.text_offset.get();
        let mut to_ask_again = Vec::new();
        self.unanswered.retain_mut(|request| {
            let place = &mut request.asked.place;
            if place.block != block || place.range.end <= first_start {
                return true;
            }
            if place.range.end >= first_end {
                *place = place.kept_in_text(replacements);
                to_ask_again.push(request.asked.clone());
            }
            false
        });
        let stretches = self.stretch.iter_mut().chain(&mut self.lower_case_kept);
        for stretch in stretches.chain(&mut self.final_words) {
            *stretch = stretch.kept_in_text(replacements);
        }
        self.final_words
            .extend(replacements.iter().enumerate().filter_map(|(index, made)| {
                let start = made.over.start.text_offset.get();
                let start = offset_kept_in_text(block, start, &replacements[..index]);
                made.text
                    .contains(char::is_alphabetic)
                    .then(|| StretchOfBlock {
                        block,
                        range: start..start + made.text.len(),
                    })
            }));
        to_ask_again
    }
}

fn goes_on_writing(word: &Range<usize>, typed_from: usize, text_to_caret: &str) -> bool {
    let run_after_word = text_to_caret[word.end.min(text_to_caret.len())..]
        .char_indices()
        .take_while(|(_, character)| !character.is_whitespace());
    run_after_word
        .filter(|(at, _)| word.end + at >= typed_from)
        .any(|(_, character)| character.is_alphanumeric())
}

fn replaceable_once_typed(text_to_caret: &str, stretch_start: usize) -> Option<Range<usize>> {
    let last = text_to_caret.chars().next_back()?;
    let before_last = &text_to_caret[..text_to_caret.len() - last.len_utf8()];
    if APOSTROPHES.contains(&last) && before_last.ends_with(char::is_alphabetic) {
        return Some(before_last.len()..text_to_caret.len());
    }
    let ends_a_word = last.is_whitespace() || QUOTES_AND_CLOSING_BRACKETS.contains(&last);
    ends_a_word.then(|| replaceable_at_end(text_to_caret, stretch_start))
}

fn replaceable_at_end(text: &str, stretch_start: usize) -> Range<usize> {
    let last_run_end = text.trim_end().len();
    let last_run = text[..last_run_end]
        .rsplit(char::is_whitespace)
        .next()
        .unwrap_or_default();
    stretch_start.max(last_run_end - last_run.len())..text.len()
}
