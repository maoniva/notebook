use std::ops::Range;

use notebook_model::{BlockId, Indent, NoteBlock, Selection};

use crate::edit::{IndentStep, LoadedRun, PlannedEdit, Refusal};
use crate::note_blocks::{NoteBlocks, is_list_item, plan_in_each_note, rebuilt};

pub fn plan_indents(
    run: LoadedRun<'_>,
    first_and_last: (BlockId, BlockId),
    selection: Selection,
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
    for index in changed.clone() {
        if index < moved_with_parent_until {
            continue;
        }
        let block = &blocks[index].block;
        if !is_list_item(block.kind()) {
            if let Some(indent) = step.applied_to(block.indent()) {
                set_indent(&mut edited[index], indent);
            }
            continue;
        }
        let with_child_blocks = index..child_blocks_end(note, index)?;
        let Some(moved) = moved_indents(blocks, with_child_blocks.clone(), step) else {
            continue;
        };
        if step == IndentStep::Deeper && moved[0].get() > deepest_list_item(note, &edited, index)? {
            continue;
        }
        for (place, indent) in with_child_blocks.clone().zip(moved) {
            set_indent(&mut edited[place], indent);
        }
        moved_with_parent_until = with_child_blocks.end;
    }
    Ok(edited)
}

fn child_blocks_end(note: &NoteBlocks<'_>, list_item: usize) -> Result<usize, Refusal> {
    let parent_indent = note.blocks[list_item].block.indent();
    match note.blocks[list_item + 1..]
        .iter()
        .position(|note_block| note_block.block.indent() <= parent_indent)
    {
        Some(after) => Ok(list_item + 1 + after),
        None if note.ends_note() => Ok(note.blocks.len()),
        None => Err(Refusal::NeighbourNotLoaded),
    }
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
