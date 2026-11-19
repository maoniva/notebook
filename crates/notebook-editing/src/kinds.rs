use notebook_model::{BlockId, Kind, Selection};

use crate::edit::{LoadedRun, Patch, PlannedEdit, Refusal};
use crate::note_blocks::{NoteBlocks, rebuilt};

pub const fn kind_given(new: Kind) -> impl Fn(Kind) -> Kind {
    move |old| match (old, new) {
        (Kind::Checkbox { .. }, Kind::Checkbox { .. }) => old,
        _ => new,
    }
}

pub const fn checked_given(checked: bool) -> impl Fn(Kind) -> Kind {
    move |old| match old {
        Kind::Checkbox { .. } => Kind::Checkbox { checked },
        other => other,
    }
}

pub fn plan_kinds(
    run: LoadedRun<'_>,
    (first, last): (BlockId, BlockId),
    selection: Selection,
    new_kind: impl Fn(Kind) -> Kind,
) -> Result<PlannedEdit, Refusal> {
    let place = |block: BlockId| {
        run.blocks
            .iter()
            .position(|note_block| note_block.block.id() == block)
            .ok_or(Refusal::BlockNotLoaded)
    };
    let changed = place(first)?..=place(last)?;
    if changed.is_empty() {
        return Err(Refusal::OffTheText);
    }
    let mut planned = PlannedEdit {
        patch: unchanged(selection),
        inverse: unchanged(selection),
    };
    let mut place_in_run = *changed.start();
    while changed.contains(&place_in_run) {
        let note = NoteBlocks::around(run, run.blocks[place_in_run].block.id())?;
        let note_start = place_in_run - note.index;
        let mut edited = note.blocks.to_vec();
        for (index, note_block) in edited.iter_mut().enumerate() {
            let kind = new_kind(note_block.block.kind());
            if changed.contains(&(note_start + index)) && kind != note_block.block.kind() {
                note_block.block = rebuilt(&note_block.block, |parts| parts.kind = kind);
            }
        }
        let in_note = note.finish(edited, selection, selection)?;
        planned.patch.put.extend(in_note.patch.put);
        planned.inverse.put.extend(in_note.inverse.put);
        place_in_run = note_start + note.blocks.len();
    }
    if planned.patch.put.is_empty() {
        return Err(Refusal::ChangesNothing);
    }
    Ok(planned)
}

const fn unchanged(selection: Selection) -> Patch {
    Patch {
        put_notes: Vec::new(),
        put: Vec::new(),
        remove: Vec::new(),
        remove_notes: Vec::new(),
        selection,
    }
}
