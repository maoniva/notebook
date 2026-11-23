use notebook_editing::{Edit, LoadedRun};
use notebook_model::{NoteId, Selection};

use super::applying::Applying;
use super::{ContentChange, InterfaceModel, LoadedNotebook};

impl InterfaceModel {
    pub(super) fn remove_blank_note_left(
        &self,
        before: Option<Selection>,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) {
        let (Some(before), Some(after)) = (before, self.selection()) else {
            return;
        };
        if applying.changes().iter().any(|change| {
            !matches!(
                change,
                ContentChange::EditWithoutUndo(_) | ContentChange::EndUndoStep
            )
        }) {
            return;
        }
        applying.copy_blocks_once_edited();
        let run = applying.run();
        let Some(left) = run.note_of(before.head.block) else {
            return;
        };
        let still_in = [after.anchor.block, after.head.block]
            .iter()
            .any(|block| run.note_of(*block) == Some(left));
        if still_in || !is_whole_and_blank(run, left, applying) {
            return;
        }
        let Some(planned) = applying.plan(&Edit::RemoveNote { note: left }, after) else {
            return;
        };
        applying.change(ContentChange::RemoveBlankNote(planned));
    }
}

fn is_whole_and_blank(
    run: LoadedRun<'_>,
    note: NoteId,
    applying: &Applying<'_, impl LoadedNotebook>,
) -> bool {
    let Some(held) = applying.notes().iter().find(|held| held.note == note) else {
        return false;
    };
    let loaded = u64::try_from(run.blocks_of(note).count()).unwrap_or(u64::MAX);
    loaded == held.block_count
        && run
            .blocks_of(note)
            .all(|note_block| note_block.block.text().chars().all(char::is_whitespace))
}
