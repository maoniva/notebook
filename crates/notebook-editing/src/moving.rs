use std::ops::Range;

use notebook_model::{BlockId, NoteBlock, OrderKey, Selection};

use crate::edit::{LoadedRun, MoveDirection, PlannedEdit, Refusal};
use crate::note_blocks::{NoteBlocks, plan_in_each_note, rebuilt};

pub fn plan_block_moves(
    run: LoadedRun<'_>,
    first_and_last: (BlockId, BlockId),
    selection: Selection,
    direction: MoveDirection,
) -> Result<PlannedEdit, Refusal> {
    plan_in_each_note(run, first_and_last, selection, |note, touched| {
        let moved = touched.start..moved_end(note, &touched)?;
        let stepped_over = match direction {
            MoveDirection::Up => blocks_stepped_over_going_up(note, moved.start)?,
            MoveDirection::Down => blocks_stepped_over_going_down(note, moved.end)?,
        };
        Ok(match stepped_over {
            Some(stepped_over) => moved_past(note, moved, &stepped_over)?,
            None => note.blocks.to_vec(),
        })
    })
}

fn moved_end(note: &NoteBlocks<'_>, touched: &Range<usize>) -> Result<usize, Refusal> {
    let mut end = touched.end;
    let mut index = touched.start;
    while index < end {
        end = end.max(note.child_blocks_end(index)?);
        index += 1;
    }
    Ok(end)
}

fn blocks_stepped_over_going_down(
    note: &NoteBlocks<'_>,
    moved_end: usize,
) -> Result<Option<Range<usize>>, Refusal> {
    if moved_end == note.blocks.len() {
        return if note.ends_note() {
            Ok(None)
        } else {
            Err(Refusal::NeighbourNotLoaded)
        };
    }
    Ok(Some(moved_end..note.child_blocks_end(moved_end)?))
}

fn blocks_stepped_over_going_up(
    note: &NoteBlocks<'_>,
    moved_start: usize,
) -> Result<Option<Range<usize>>, Refusal> {
    let Some(before) = moved_start.checked_sub(1) else {
        return if note.starts_note() {
            Ok(None)
        } else {
            Err(Refusal::NeighbourNotLoaded)
        };
    };
    let indent_of = |index: usize| note.blocks[index].block.indent();
    let moved_indent = indent_of(moved_start);
    if note.blocks[before].block.kind().is_list_item() && indent_of(before) < moved_indent {
        return Ok(Some(before..moved_start));
    }
    let mut start = before;
    let mut shallowest_between = indent_of(before);
    for index in (0..before).rev() {
        let indent = indent_of(index);
        if shallowest_between <= moved_indent || indent < moved_indent {
            return Ok(Some(start..moved_start));
        }
        if note.blocks[index].block.kind().is_list_item() && indent < shallowest_between {
            start = index;
        }
        shallowest_between = shallowest_between.min(indent);
    }
    if shallowest_between <= moved_indent || note.starts_note() {
        Ok(Some(start..moved_start))
    } else {
        Err(Refusal::NeighbourNotLoaded)
    }
}

fn moved_past(
    note: &NoteBlocks<'_>,
    moved: Range<usize>,
    stepped_over: &Range<usize>,
) -> Result<Vec<NoteBlock>, Refusal> {
    let blocks = note.blocks;
    let key_at = |index: usize| blocks[index].block.order_key();
    let going_up = stepped_over.start < moved.start;
    let (low, high) = if going_up {
        let low = match stepped_over.start.checked_sub(1) {
            Some(index) => Some(key_at(index)),
            None if note.starts_note() => None,
            None => return Err(Refusal::NeighbourNotLoaded),
        };
        (low, Some(key_at(stepped_over.start)))
    } else {
        let high = match blocks.get(stepped_over.end) {
            Some(note_block) => Some(note_block.block.order_key()),
            None if note.ends_note() => None,
            None => return Err(Refusal::NeighbourNotLoaded),
        };
        (Some(key_at(stepped_over.end - 1)), high)
    };
    let mut order_key = low.cloned();
    let moved_blocks: Vec<NoteBlock> = blocks[moved.clone()]
        .iter()
        .map(|note_block| {
            let key = OrderKey::between(order_key.as_ref(), high);
            order_key = Some(key.clone());
            NoteBlock {
                note: note_block.note,
                block: rebuilt(&note_block.block, |parts| parts.order_key = key),
            }
        })
        .collect();
    let stepped = &blocks[stepped_over.clone()];
    let (first, second) = if going_up {
        (moved_blocks.as_slice(), stepped)
    } else {
        (stepped, moved_blocks.as_slice())
    };
    let outside = moved.start.min(stepped_over.start)..moved.end.max(stepped_over.end);
    Ok([
        &blocks[..outside.start],
        first,
        second,
        &blocks[outside.end..],
    ]
    .concat())
}
