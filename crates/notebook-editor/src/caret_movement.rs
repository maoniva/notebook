use notebook_model::{
    Affinity, BlockId, Selection, SelectionEnd, TextOffset, TextPosition, TextSelection,
};
use text_layout::{CaretOffset, LineAffinity, ParagraphLayout};
/// Where a move of the caret or of the selection head goes, in left to right text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CaretMovement {
    /// One character towards the start.
    Left,
    /// One character towards the end.
    Right,
    /// To the start of the word before.
    WordLeft,
    /// To the end of the word after.
    WordRight,
    /// One line up, keeping the caret goal.
    Up,
    /// One line down, keeping the caret goal.
    Down,
    /// To the start of the line as laid out.
    LineStart,
    /// To the end of the line as laid out.
    LineEnd,
}

/// A loaded block as moving the caret sees it: its text, its text as laid out, and where the laid out text sits.
#[derive(Clone, Copy, Debug)]
pub struct CaretBlock<'a> {
    /// The block.
    pub block: BlockId,
    /// Its text.
    pub text: &'a str,
    /// Its text as laid out.
    pub layout: &'a ParagraphLayout,
    /// How far right of the app area's left edge the laid out text's left edge sits, in pixels, so that a caret
    /// goal holds across blocks of different indents.
    pub paragraph_left: f32,
}

/// The selection, with the caret goal that moving up and down keeps.
///
/// The caret goal is never read or set from outside: only a move up or down makes one, by
/// [`SelectionWithCaretGoal::moved`], and only [`SelectionWithCaretGoal::kept_at`] carries it on, so the goal clears
/// itself whenever the selection is set by anything else.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SelectionWithCaretGoal {
    selection: Selection,
    caret_goal: Option<f32>,
}

impl SelectionWithCaretGoal {
    /// The selection, with no caret goal.
    #[must_use]
    pub const fn new(selection: Selection) -> Self {
        Self {
            selection,
            caret_goal: None,
        }
    }

    /// The same selection once the text around its ends has changed and left them at `selection`, with its caret goal.
    #[must_use]
    pub const fn kept_at(self, selection: Selection) -> Self {
        Self { selection, ..self }
    }

    /// The selection.
    #[must_use]
    pub const fn selection(&self) -> Selection {
        self.selection
    }

    /// The selection after `movement` over `blocks`, the loaded blocks in notebook order, extending it when `extend`
    /// is true and making it a caret otherwise. Moving up or down keeps the caret goal, across from the app area's
    /// left edge; any other movement sets none.
    ///
    /// A move goes from the selection head, and crosses from block to block and from note to note; at the first or
    /// last block it stops at that block's start or end. A move that does not extend the selection makes it a caret:
    /// left and right put the caret at the selection's start or end without moving further, and the other moves go
    /// from its start when they go towards the start and from its end otherwise. Gives `None` when the selection
    /// head's block is not among `blocks`.
    #[must_use]
    pub fn moved(
        &self,
        blocks: &[CaretBlock<'_>],
        movement: CaretMovement,
        extend: bool,
    ) -> Option<Self> {
        let selection = self.selection.text();
        let caret_blocks = CaretBlocks(blocks);
        let from = if extend || self.selection.is_caret() {
            selection.head
        } else {
            let (start, end) = caret_blocks.ends_of(selection)?;
            match movement {
                CaretMovement::Left => return Some(Self::new(Selection::caret(start))),
                CaretMovement::Right => return Some(Self::new(Selection::caret(end))),
                CaretMovement::WordLeft | CaretMovement::Up | CaretMovement::LineStart => start,
                CaretMovement::WordRight | CaretMovement::Down | CaretMovement::LineEnd => end,
            }
        };
        let (to, caret_goal) = caret_blocks.step(from, movement, self.caret_goal)?;
        let selection = if extend {
            Selection {
                anchor: self.selection.anchor,
                head: SelectionEnd::Text(to),
            }
        } else {
            Selection::caret(to)
        };
        Some(Self {
            selection,
            caret_goal,
        })
    }
}

struct CaretBlocks<'b, 'a>(&'b [CaretBlock<'a>]);

impl CaretBlocks<'_, '_> {
    fn index_of(&self, block: BlockId) -> Option<usize> {
        self.0
            .iter()
            .position(|caret_block| caret_block.block == block)
    }

    fn ends_of(&self, selection: TextSelection) -> Option<(TextPosition, TextPosition)> {
        let place = |position: TextPosition| {
            self.index_of(position.block)
                .map(|index| (index, position.text_offset))
        };
        if place(selection.anchor)? <= place(selection.head)? {
            Some((selection.anchor, selection.head))
        } else {
            Some((selection.head, selection.anchor))
        }
    }

    fn step(
        &self,
        from: TextPosition,
        movement: CaretMovement,
        caret_goal: Option<f32>,
    ) -> Option<(TextPosition, Option<f32>)> {
        let index = self.index_of(from.block)?;
        let here = self.0[index];
        let offset = from.text_offset.get();
        let caret = caret_offset_of(from);
        let paragraph = here.layout;
        let in_block = |byte: Option<usize>| byte.and_then(|byte| position_in(here, byte));
        let to = match movement {
            CaretMovement::Left => in_block(paragraph.character_before(offset))
                .or_else(|| self.end_of_block(index.checked_sub(1)?)),
            CaretMovement::Right => in_block(paragraph.character_after(offset))
                .or_else(|| self.start_of_block(index + 1)),
            CaretMovement::WordLeft => self.word_left(index, offset),
            CaretMovement::WordRight => self.word_right(index, offset),
            CaretMovement::LineStart => in_block(Some(paragraph.line_start(caret))),
            CaretMovement::LineEnd => position_at(here, paragraph.line_end(caret)),
            CaretMovement::Up | CaretMovement::Down => {
                let goal = caret_goal
                    .unwrap_or_else(|| here.paragraph_left + paragraph.caret_place(caret).x);
                let to = if movement == CaretMovement::Up {
                    self.line_above(index, caret, goal)
                } else {
                    self.line_below(index, caret, goal)
                };
                return Some((to.unwrap_or(from), Some(goal)));
            }
        };
        Some((to.unwrap_or(from), None))
    }

    fn word_left(&self, index: usize, offset: usize) -> Option<TextPosition> {
        let here = self.0[index];
        if offset > 0 {
            let start = here.layout.word_start_before(offset).unwrap_or(0);
            return position_in(here, start);
        }
        let before = *self.0.get(index.checked_sub(1)?)?;
        let end = before.text.len();
        position_in(before, before.layout.word_start_before(end).unwrap_or(0))
    }

    fn word_right(&self, index: usize, offset: usize) -> Option<TextPosition> {
        let here = self.0[index];
        let end = here.text.len();
        if offset < end {
            return position_in(here, here.layout.word_end_after(offset).unwrap_or(end));
        }
        let after = *self.0.get(index + 1)?;
        let after_end = after.text.len();
        position_in(after, after.layout.word_end_after(0).unwrap_or(after_end))
    }

    fn line_above(&self, index: usize, caret: CaretOffset, goal: f32) -> Option<TextPosition> {
        let here = self.0[index];
        let (block, line) = match here.layout.line_of(caret) {
            0 => {
                let Some(before) = index.checked_sub(1).map(|before| self.0[before]) else {
                    return position_in(here, 0);
                };
                (before, before.layout.lines().len().saturating_sub(1))
            }
            line => (here, line - 1),
        };
        position_across(block, line, goal)
    }

    fn line_below(&self, index: usize, caret: CaretOffset, goal: f32) -> Option<TextPosition> {
        let here = self.0[index];
        let line = here.layout.line_of(caret);
        if line + 1 < here.layout.lines().len() {
            return position_across(here, line + 1, goal);
        }
        self.0.get(index + 1).map_or_else(
            || position_in(here, here.text.len()),
            |after| position_across(*after, 0, goal),
        )
    }

    fn start_of_block(&self, index: usize) -> Option<TextPosition> {
        position_in(*self.0.get(index)?, 0)
    }

    fn end_of_block(&self, index: usize) -> Option<TextPosition> {
        let block = *self.0.get(index)?;
        position_in(block, block.text.len())
    }
}

fn position_across(caret_block: CaretBlock<'_>, line: usize, goal: f32) -> Option<TextPosition> {
    let x = goal - caret_block.paragraph_left;
    position_at(caret_block, caret_block.layout.text_offset_on_line(line, x))
}

/// The caret offset of `position`, with its affinity as the laid out text says it.
pub const fn caret_offset_of(position: TextPosition) -> CaretOffset {
    CaretOffset {
        text_offset: position.text_offset.get(),
        affinity: match position.affinity {
            Affinity::Before => LineAffinity::Before,
            Affinity::After => LineAffinity::After,
        },
    }
}

fn position_at(caret_block: CaretBlock<'_>, caret: CaretOffset) -> Option<TextPosition> {
    let affinity = match caret.affinity {
        LineAffinity::Before => Affinity::Before,
        LineAffinity::After => Affinity::After,
    };
    Some(TextPosition {
        affinity,
        ..position_in(caret_block, caret.text_offset)?
    })
}

fn position_in(caret_block: CaretBlock<'_>, byte: usize) -> Option<TextPosition> {
    Some(TextPosition::new(
        caret_block.block,
        TextOffset::new(caret_block.text, byte).ok()?,
    ))
}
