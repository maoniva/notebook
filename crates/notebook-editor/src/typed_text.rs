use std::ops::Range;

use host_contract::{PlatformReplacement, RequestId};
use notebook_model::{Block, BlockId};

use crate::capitals_taken_out::CapitalsTakenOut;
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
    capitals_taken_out: Option<CapitalsTakenOut>,
    caret_moved: bool,
}

impl ReplaceablePlace {
    /// The stretch of the block's text that may be replaced.
    #[must_use]
    pub const fn stretch(&self) -> &StretchOfBlock {
        &self.place
    }

    /// Whether its word in `text`, the block's text now, starts with a letter the person put back in lower case, so that
    /// no capital goes there.
    #[must_use]
    pub fn keeps_lower_case(&self, text: &str) -> bool {
        self.capitals_taken_out
            .as_ref()
            .is_some_and(|taken_out| taken_out.is_put_back_in(&self.place.range, text))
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

/// What a person has typed at the caret and what the platform was asked to put in its place.
///
/// The typed stretch is the text that text input has put in one block, in one piece, ending at the caret. A word the
/// platform put in is final, so that no later answer replaces it, until the person goes on writing it. A word typed
/// in lower case where the person has just taken out its capital stays so.
#[derive(Clone, Debug, Default)]
pub struct TypedText {
    stretch: Option<StretchOfBlock>,
    final_words: Vec<StretchOfBlock>,
    capitals_taken_out: Option<CapitalsTakenOut>,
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
        self.follow_capitals_taken_out(change);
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

    /// Follows an Undo that made `text_before` of `block` into `text`, with the caret at `caret` of it. What was typed is
    /// forgotten, but for the capitals taken out: they, and those the Undo took back, stay out when their words are typed
    /// again, except those the Undo gave back, which are forgotten too.
    pub fn follow_undo(&mut self, block: BlockId, caret: usize, text_before: &str, text: &str) {
        let mut taken_out = self.capitals_taken_out_of(block);
        self.forget_in(|changed| changed == block);
        taken_out.follow_undo(caret, text_before, text);
        self.keep_capitals_taken_out(taken_out);
    }

    fn capitals_taken_out_of(&mut self, block: BlockId) -> CapitalsTakenOut {
        self.capitals_taken_out
            .take()
            .filter(|taken_out| taken_out.block() == block)
            .unwrap_or_else(|| CapitalsTakenOut::none_in(block))
    }

    fn keep_capitals_taken_out(&mut self, taken_out: CapitalsTakenOut) {
        self.capitals_taken_out = Some(taken_out).filter(|taken_out| !taken_out.is_empty());
    }

    fn follow_capitals_taken_out(&mut self, change: &TypedChange<'_>) {
        let mut taken_out = self.capitals_taken_out_of(change.block);
        taken_out.follow_typed(
            change.replaced.start,
            change.text_replaced,
            change.text_to_caret,
        );
        self.keep_capitals_taken_out(taken_out);
    }

    fn place_typed(&self, block: BlockId, range: Range<usize>) -> ReplaceablePlace {
        let taken_out = self.capitals_taken_out.as_ref();
        ReplaceablePlace {
            place: StretchOfBlock { block, range },
            capitals_taken_out: taken_out
                .filter(|taken_out| taken_out.block() == block)
                .cloned(),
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
        self.capitals_taken_out
            .take_if(|taken_out| changed(taken_out.block()));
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
        self.capitals_taken_out
            .take_if(|taken_out| !taken_out.caret_is_at(caret));
        let at_end = self
            .stretch
            .as_ref()
            .is_some_and(|stretch| caret == Some((stretch.block, stretch.range.end)));
        if !at_end {
            self.stretch = None;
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

    /// Follows `replacements` the platform made in `block`, whose text was `text_before` until then, and takes out the
    /// requests to make again since their text has changed.
    pub fn follow_platform_replacements(
        &mut self,
        block: BlockId,
        text_before: &str,
        replacements: &[Replacement],
    ) -> Vec<ReplaceablePlace> {
        let Some(first) = replacements.first() else {
            return Vec::new();
        };
        let Range {
            start: first_start,
            end: first_end,
        } = first.range_in_block();
        let mut to_ask_again = Vec::new();
        self.unanswered.retain_mut(|request| {
            let place = &mut request.asked.place;
            if place.block != block || place.range.end <= first_start {
                return true;
            }
            if place.range.end >= first_end {
                *place = place.kept_in_text(replacements);
                if let Some(taken_out) = &mut request.asked.capitals_taken_out {
                    taken_out.follow_platform_replacements(text_before, replacements);
                }
                to_ask_again.push(request.asked.clone());
            }
            false
        });
        let taken_out = self.capitals_taken_out.as_mut();
        if let Some(taken_out) = taken_out.filter(|taken_out| taken_out.block() == block) {
            taken_out.follow_platform_replacements(text_before, replacements);
        }
        for stretch in self.stretch.iter_mut().chain(&mut self.final_words) {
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
