use notebook_editing::Patch;
use notebook_model::{Block, Kind, NoteBlock, NoteId, Time};
use notebook_store::NoteSummary;

/// Keeps the summaries of the notes `patch` changes in step with their blocks, given the blocks `before` it that it
/// puts or removes: the counts and no saved note height. The summary of a note `patch` removes goes into
/// `removed_notes`, and comes back from it for a note `patch` puts back.
pub fn change_summaries(
    notes: &mut Vec<NoteSummary>,
    removed_notes: &mut Vec<NoteSummary>,
    patch: &Patch,
    before: &[NoteBlock],
) {
    for old in before {
        change_summary(notes, old.note, &old.block, Change::Taken);
    }
    crate::patches::move_note_summaries(notes, removed_notes, patch);
    for put in &patch.put {
        change_summary(notes, put.note, &put.block, Change::Added);
    }
}

/// Sets `time` as when each note `patch` changes was modified, given the blocks `before` it that it puts or removes.
pub fn mark_modified(notes: &mut [NoteSummary], patch: &Patch, before: &[NoteBlock], time: Time) {
    let changed = patch.put.iter().map(|put| put.note);
    for note in changed.chain(before.iter().map(|old| old.note)) {
        if let Some(summary) = notes.iter_mut().find(|summary| summary.id == note) {
            summary.modified = time;
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Change {
    Taken,
    Added,
}

fn change_summary(notes: &mut [NoteSummary], note: NoteId, block: &Block, change: Change) {
    let Some(summary) = notes.iter_mut().find(|summary| summary.id == note) else {
        return;
    };
    let counted = |count: &mut u64, by: u64| {
        *count = match change {
            Change::Taken => count.saturating_sub(by),
            Change::Added => count.saturating_add(by),
        };
    };
    counted(&mut summary.block_count, 1);
    counted(
        &mut summary.text_bytes,
        u64::try_from(block.text().len()).unwrap_or(u64::MAX),
    );
    counted(
        &mut summary.large_heading_count,
        u64::from(block.kind() == Kind::LargeHeading),
    );
    counted(
        &mut summary.small_heading_count,
        u64::from(block.kind() == Kind::SmallHeading),
    );
    summary.height = None;
}
