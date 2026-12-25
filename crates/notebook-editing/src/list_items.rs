use notebook_model::{BlockId, Indent, NoteBlock, OrderKey, TextSelection};

use crate::edit::{Edit, Landing, LoadedRun, PlannedEdit, Refusal};
use crate::note_blocks::{NoteBlocks, rebuilt};

/// A list item lifted to be moved with its child blocks, and the list it moves in, as a list drag finds them in the
/// loaded blocks.
///
/// The other blocks of the list are the places it can land between: a gap is a number from 0 to the number of other
/// blocks, saying how many of them come before it, and the item starts at its origin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiftedListItem {
    lifted: Vec<BlockId>,
    others: Vec<(BlockId, Indent)>,
    origin: usize,
    indent: Indent,
    deepest_child_below: u8,
    indent_before_list: Option<Indent>,
}

/// The list item `item` lifted with its child blocks from the loaded blocks of `run`, or `None` when it is not a
/// loaded list item, or its list reaches past the loaded blocks of its note.
#[must_use]
pub fn lift_list_item(run: LoadedRun<'_>, item: BlockId) -> Option<LiftedListItem> {
    let note = NoteBlocks::around(run, item).ok()?;
    let blocks = note.blocks;
    let head = note.index;
    if !blocks[head].block.kind().is_list_item() {
        return None;
    }
    let mut start = 0;
    let end = loop {
        while !blocks.get(start)?.block.kind().is_list_item() {
            start += 1;
        }
        let mut end = start;
        while blocks
            .get(end)
            .is_some_and(|note_block| note_block.block.kind().is_list_item())
        {
            end = note.child_blocks_end(end).ok()?;
        }
        if head < end {
            break end;
        }
        start = end;
    };
    if start == 0 && !note.starts_note() {
        return None;
    }
    let lifted_end = note.child_blocks_end(head).ok()?;
    let with_indent = |note_block: &NoteBlock| (note_block.block.id(), note_block.block.indent());
    let indent = blocks[head].block.indent();
    let deepest = blocks[head..lifted_end]
        .iter()
        .map(|note_block| note_block.block.indent())
        .max()
        .unwrap_or(indent);
    Some(LiftedListItem {
        lifted: blocks[head..lifted_end]
            .iter()
            .map(|note_block| note_block.block.id())
            .collect(),
        others: blocks[start..head]
            .iter()
            .chain(&blocks[lifted_end..end])
            .map(with_indent)
            .collect(),
        origin: head - start,
        indent,
        deepest_child_below: deepest.get() - indent.get(),
        indent_before_list: start
            .checked_sub(1)
            .map(|before| blocks[before].block.indent()),
    })
}

impl LiftedListItem {
    /// The list item and its child blocks, in order.
    #[must_use]
    pub fn lifted(&self) -> &[BlockId] {
        &self.lifted
    }

    /// The other blocks of the list, in order.
    pub fn others(&self) -> impl ExactSizeIterator<Item = BlockId> + '_ {
        self.others.iter().map(|(block, _)| *block)
    }

    /// The gap the item starts at: how many other blocks of its list come before it.
    #[must_use]
    pub const fn origin(&self) -> usize {
        self.origin
    }

    /// The item's indent before it was lifted.
    #[must_use]
    pub const fn indent(&self) -> Indent {
        self.indent
    }

    /// The deepest indent the item can land at in `gap`: one deeper than the block before that gap, or 0 as the
    /// first block of its note, and no deeper than keeps its deepest child block at 8.
    #[must_use]
    pub fn deepest_indent_at(&self, gap: usize) -> Indent {
        let before = gap
            .checked_sub(1)
            .map_or(self.indent_before_list, |before| {
                self.others.get(before).map(|(_, indent)| *indent)
            });
        let by_rule = before.map_or(0, |indent| indent.get() + 1);
        indent_at_most(by_rule.min(Indent::DEEPEST - self.deepest_child_below))
    }

    /// The edit that drops the item in `gap` at `indent`, lowered to [`Self::deepest_indent_at`] that gap, or
    /// `None` when it would land where it started at the indent it had.
    #[must_use]
    pub fn landing_edit(&self, gap: usize, indent: Indent) -> Option<Edit> {
        let gap = gap.min(self.others.len());
        let indent = indent.min(self.deepest_indent_at(gap));
        if gap == self.origin && indent == self.indent {
            return None;
        }
        let landing = match (self.others.get(gap), self.others.last()) {
            (Some((before, _)), _) => Landing::Before(*before),
            (None, Some((after, _))) => Landing::After(*after),
            (None, None) => Landing::InPlace,
        };
        Some(Edit::MoveListItem {
            item: self.lifted[0],
            landing,
            indent,
        })
    }
}

pub fn plan_list_item_move(
    run: LoadedRun<'_>,
    edit: &Edit,
    selection: TextSelection,
) -> Result<PlannedEdit, Refusal> {
    let Edit::MoveListItem {
        item,
        landing,
        indent,
    } = *edit
    else {
        return Err(Refusal::ChangesNothing);
    };
    let note = NoteBlocks::around(run, item)?;
    let blocks = note.blocks;
    let head = note.index;
    let moved = head..note.child_blocks_end(head)?;
    let rest: Vec<&NoteBlock> = blocks[..moved.start]
        .iter()
        .chain(&blocks[moved.end..])
        .collect();
    let at = landing_place(&blocks[moved.clone()], &rest, landing, head)?;
    let block_before = match at.checked_sub(1) {
        Some(before) => Some(rest[before]),
        None if note.starts_note() => None,
        None => return Err(Refusal::NeighbourNotLoaded),
    };
    let item_indent = blocks[head].block.indent().get();
    let landed_indent = indent_landed(&blocks[moved.clone()], block_before, indent);
    let keys = if at == head {
        None
    } else {
        let high = match rest.get(at) {
            Some(after) => Some(after.block.order_key()),
            None if note.ends_note() => None,
            None => return Err(Refusal::NeighbourNotLoaded),
        };
        Some((block_before.map(|before| before.block.order_key()), high))
    };
    let landed = landed_blocks(&blocks[moved], item_indent, landed_indent, keys);
    let edited: Vec<NoteBlock> = rest[..at]
        .iter()
        .map(|note_block| (*note_block).clone())
        .chain(landed)
        .chain(rest[at..].iter().map(|note_block| (*note_block).clone()))
        .collect();
    let planned = note.finish(&edited, selection, selection);
    if planned.patch.put.is_empty() {
        return Err(Refusal::ChangesNothing);
    }
    Ok(planned)
}

fn landing_place(
    moved: &[NoteBlock],
    rest: &[&NoteBlock],
    landing: Landing,
    in_place: usize,
) -> Result<usize, Refusal> {
    let place_in_rest = |block: BlockId| {
        if moved
            .iter()
            .any(|note_block| note_block.block.id() == block)
        {
            return Err(Refusal::NoLanding);
        }
        rest.iter()
            .position(|note_block| note_block.block.id() == block)
            .ok_or(Refusal::NoLanding)
    };
    match landing {
        Landing::InPlace => Ok(in_place),
        Landing::Before(block) => place_in_rest(block),
        Landing::After(block) => Ok(place_in_rest(block)? + 1),
    }
}

fn indent_landed(moved: &[NoteBlock], block_before: Option<&NoteBlock>, wanted: Indent) -> u8 {
    let item = &moved[0].block;
    let deepest_moved = moved
        .iter()
        .map(|note_block| note_block.block.indent().get())
        .max()
        .unwrap_or_else(|| item.indent().get());
    let by_rule = if item.kind().is_list_item() {
        block_before.map_or(0, |before| before.block.indent().get() + 1)
    } else {
        Indent::DEEPEST
    };
    wanted
        .get()
        .min(by_rule)
        .min(Indent::DEEPEST - (deepest_moved - item.indent().get()))
}

fn indent_at_most(depth: u8) -> Indent {
    Indent::new(depth.min(Indent::DEEPEST))
        .unwrap_or_else(|_| unreachable!("an indent of 8 or shallower"))
}

fn landed_blocks(
    moved: &[NoteBlock],
    item_indent: u8,
    landed_indent: u8,
    keys: Option<(Option<&OrderKey>, Option<&OrderKey>)>,
) -> Vec<NoteBlock> {
    let mut order_key = keys.and_then(|(low, _)| low.cloned());
    moved
        .iter()
        .map(|note_block| {
            let block = &note_block.block;
            let depth = block.indent().get() - item_indent + landed_indent;
            let indent = indent_at_most(depth);
            let key = keys.map(|(_, high)| {
                let key = OrderKey::between(order_key.as_ref(), high);
                order_key = Some(key.clone());
                key
            });
            NoteBlock {
                note: note_block.note,
                block: rebuilt(block, |parts| {
                    parts.indent = indent;
                    if let Some(key) = key {
                        parts.order_key = key;
                    }
                }),
            }
        })
        .collect()
}
