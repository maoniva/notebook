use std::ops::Range;

use notebook_model::{BlockId, Indent, NoteBlock, TextSelection};

use crate::edit::{IndentStep, LoadedRun, PlannedEdit, Refusal};
use crate::note_blocks::{NoteBlocks, plan_in_each_note, rebuilt};

pub fn plan_indents(
    run: LoadedRun<'_>,
    first_and_last: (BlockId, BlockId),
    selection: TextSelection,
    step: IndentStep,
) -> Result<PlannedEdit, Refusal> {
    plan_in_each_note(run, first_and_last, selection, |note, changed| {
        indented_note(note, &changed, step)
    })
}

fn indented_note(
    note: &NoteBlocks<'_>,
    changed: &Range<usize>,
    step: IndentStep,
) -> Result<Vec<NoteBlock>, Refusal> {
    let blocks = note.blocks;
    let mut edited = blocks.to_vec();
    let mut moved_with_parent_until = 0;
    let mut first_list_item = None;
    let mut every_list_item_moves = true;
    for index in changed.clone() {
        if index < moved_with_parent_until {
            continue;
        }
        let block = &blocks[index].block;
        if !block.kind().is_list_item() {
            if let Some(indent) = step.applied_to(block.indent()) {
                set_indent(&mut edited[index], indent);
            }
            continue;
        }
        let with_child_blocks = index..note.child_blocks_end(index)?;
        let moved = moved_indents(blocks, with_child_blocks.clone(), step);
        if first_list_item.is_none() {
            first_list_item = Some((index, moved.clone()));
        }
        let Some(moved) = moved else {
            every_list_item_moves = false;
            continue;
        };
        moved_with_parent_until = with_child_blocks.end;
        for (place, indent) in with_child_blocks.zip(moved) {
            set_indent(&mut edited[place], indent);
        }
    }
    let Some((first, first_moved)) = first_list_item else {
        return Ok(edited);
    };
    let list_items_move = match step {
        IndentStep::Shallower => true,
        IndentStep::Deeper => {
            every_list_item_moves && may_go_deeper(note, &edited, first, first_moved.as_deref())?
        }
    };
    Ok(if list_items_move {
        edited
    } else {
        blocks.to_vec()
    })
}

fn may_go_deeper(
    note: &NoteBlocks<'_>,
    edited: &[NoteBlock],
    index: usize,
    moved: Option<&[Indent]>,
) -> Result<bool, Refusal> {
    let Some(moved) = moved else {
        return Ok(false);
    };
    Ok(moved[0].get() <= deepest_list_item(note, edited, index)?)
}

fn moved_indents(
    blocks: &[NoteBlock],
    moved: Range<usize>,
    step: IndentStep,
) -> Option<Vec<Indent>> {
    blocks[moved]
        .iter()
        .map(|note_block| step.applied_to(note_block.block.indent()))
        .collect()
}

const fn deepest_list_item(
    note: &NoteBlocks<'_>,
    edited: &[NoteBlock],
    index: usize,
) -> Result<u8, Refusal> {
    match index.checked_sub(1) {
        Some(before) => Ok(edited[before].block.indent().get() + 1),
        None if note.starts_note() => Ok(0),
        None => Err(Refusal::NeighbourNotLoaded),
    }
}

fn set_indent(note_block: &mut NoteBlock, indent: Indent) {
    note_block.block = rebuilt(&note_block.block, |parts| parts.indent = indent);
}
