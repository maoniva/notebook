use notebook_model::{
    Block, BlockId, BlockParts, Indent, Kind, NoteBlock, NoteId, OrderKey, TextSelection,
};

use crate::edit::{Edit, LoadedRun, NotePlace, Patch, PlannedEdit, PutNote, Refusal};
use crate::note_blocks::NoteBlocks;
use crate::plan::caret_in;

pub fn plan_note_edit(
    run: LoadedRun<'_>,
    edit: &Edit,
    selection: TextSelection,
) -> Result<PlannedEdit, Refusal> {
    match edit {
        Edit::AddNote { note, block } => plan_add_note(run, *note, *block, selection),
        Edit::RemoveNote { note } => plan_remove_note(run, *note, selection),
        _ => Err(Refusal::ChangesNothing),
    }
}

fn plan_add_note(
    run: LoadedRun<'_>,
    note: NoteId,
    block: BlockId,
    selection: TextSelection,
) -> Result<PlannedEdit, Refusal> {
    if !run.reaches_end {
        return Err(Refusal::NeighbourNotLoaded);
    }
    let empty = Block::new(BlockParts {
        id: block,
        order_key: OrderKey::between(None, None),
        kind: Kind::Body,
        indent: Indent::new(0).expect("0 is an indent"),
        text: String::new(),
        spans: Vec::new(),
        sources: Vec::new(),
        annotations: Vec::new(),
    })
    .expect("an empty body block is in canonical form");
    Ok(PlannedEdit {
        patch: Patch {
            put_notes: vec![PutNote {
                note,
                place: NotePlace::AtEnd,
            }],
            put: vec![NoteBlock { note, block: empty }],
            remove: Vec::new(),
            remove_notes: Vec::new(),
            selection: caret_in(block, "", 0),
        },
        inverse: Patch {
            put_notes: Vec::new(),
            put: Vec::new(),
            remove: vec![block],
            remove_notes: vec![note],
            selection,
        },
    })
}

fn plan_remove_note(
    run: LoadedRun<'_>,
    note: NoteId,
    selection: TextSelection,
) -> Result<PlannedEdit, Refusal> {
    let first = run
        .blocks
        .iter()
        .position(|note_block| note_block.note == note)
        .ok_or(Refusal::BlockNotLoaded)?;
    let note_blocks = NoteBlocks::around(run, run.blocks[first].block.id())?;
    if !(note_blocks.starts_note() && note_blocks.ends_note()) {
        return Err(Refusal::NeighbourNotLoaded);
    }
    let blocks = note_blocks.blocks.to_vec();
    let after_last = first + blocks.len();
    let note_before = first
        .checked_sub(1)
        .and_then(|before| run.blocks.get(before))
        .map(|note_block| note_block.note);
    let note_after = run.blocks.get(after_last).map(|note_block| note_block.note);
    let place = match (note_before, note_after) {
        (Some(before), _) => NotePlace::After(before),
        (None, Some(after)) => NotePlace::Before(after),
        (None, None) => NotePlace::AtEnd,
    };
    Ok(PlannedEdit {
        patch: Patch {
            put_notes: Vec::new(),
            put: Vec::new(),
            remove: blocks
                .iter()
                .map(|note_block| note_block.block.id())
                .collect(),
            remove_notes: vec![note],
            selection,
        },
        inverse: Patch {
            put_notes: vec![PutNote { note, place }],
            put: blocks,
            remove: Vec::new(),
            remove_notes: Vec::new(),
            selection,
        },
    })
}
