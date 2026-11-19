use notebook_model::{
    Block, BlockId, BlockParts, Indent, Kind, NoteBlock, NoteId, OrderKey, Selection,
};

use crate::edit::{LoadedRun, NotePlace, Patch, PlannedEdit, PutNote, Refusal};
use crate::plan::caret_in;

pub fn plan_add_note(
    run: LoadedRun<'_>,
    note: NoteId,
    block: BlockId,
    selection: Selection,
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
