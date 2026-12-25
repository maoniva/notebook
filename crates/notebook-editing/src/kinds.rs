use notebook_model::{BlockId, Kind, TextSelection};

use crate::edit::{LoadedRun, PlannedEdit, Refusal};
use crate::note_blocks::{plan_in_each_note, rebuilt};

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
    first_and_last: (BlockId, BlockId),
    selection: TextSelection,
    new_kind: impl Fn(Kind) -> Kind,
) -> Result<PlannedEdit, Refusal> {
    plan_in_each_note(run, first_and_last, selection, |note, changed| {
        let mut edited = note.blocks.to_vec();
        for note_block in &mut edited[changed] {
            let kind = new_kind(note_block.block.kind());
            if kind != note_block.block.kind() {
                note_block.block = rebuilt(&note_block.block, |parts| parts.kind = kind);
            }
        }
        Ok(edited)
    })
}
