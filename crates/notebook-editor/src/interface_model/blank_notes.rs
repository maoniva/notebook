use notebook_editing::{Edit, LoadedRun, UndoOrRedo};
use notebook_model::{NoteId, TextSelection};

use super::applying::Applying;
use super::{ContentChange, InterfaceModel, LoadedNotebook, StepPatch};

impl InterfaceModel {
    pub(super) fn remove_blank_note_left(
        &self,
        before: Option<TextSelection>,
        applying: &mut Applying<'_, impl LoadedNotebook>,
    ) {
        let (Some(before), Some(after)) = (before, self.text_selection()) else {
            return;
        };
        let only_makes_notes = applying.changes().iter().all(|change| match change {
            ContentChange::EndUndoStep => true,
            ContentChange::Redo => matches!(
                applying.step(UndoOrRedo::Redo),
                StepPatch::Ready(patch) if !patch.put_notes.is_empty()
            ),
            ContentChange::Undo => {
                matches!(applying.step(UndoOrRedo::Undo), StepPatch::NoteDeletion(_))
            }
            ContentChange::Edit { planned, .. } => !planned.patch.put_notes.is_empty(),
            _ => false,
        });
        if !only_makes_notes {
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
            .all(|note_block| note_block.block.is_blank())
}
