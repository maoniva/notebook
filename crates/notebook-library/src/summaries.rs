use notebook_editing::LoadedRun;
use notebook_editing::Patch;
use notebook_model::{Block, Kind, NoteBlock, NoteId, Time, note_preview};
use notebook_store::NoteSummary;

/// A patch applied at `time`, with the blocks `before` it that it puts or removes.
#[derive(Clone, Copy)]
pub struct AppliedPatch<'a> {
    pub patch: &'a Patch,
    pub before: &'a [NoteBlock],
    pub time: Time,
}

/// Keeps the summaries of the notes the patch changes in step with their blocks: the counts and no saved note height.
/// The summary of a note the patch removes goes into `removed_notes`, and comes back from it for a note the patch
/// puts back. A note the patch adds gets a summary created at its time, or just after the note before it when that
/// note was created later, so that the notes stay in the order they were created.
pub fn change_summaries(
    notes: &mut Vec<NoteSummary>,
    removed_notes: &mut Vec<NoteSummary>,
    applied: &AppliedPatch<'_>,
) {
    let AppliedPatch {
        patch,
        before,
        time,
    } = *applied;
    for old in before {
        change_summary(notes, old.note, &old.block, Change::Taken);
    }
    crate::patches::move_note_summaries(notes, removed_notes, patch, time);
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

/// Works the note preview of each note `patch` changed out again from the loaded blocks `run`, after the patch is
/// applied to them, where the run holds the note's start and so its first line that is not blank. A note whose start
/// is not loaded keeps the preview storage gave it, which its save will keep right.
pub fn follow_previews(
    notes: &mut [NoteSummary],
    patch: &Patch,
    before: &[NoteBlock],
    run: LoadedRun<'_>,
) {
    let changed = patch.put.iter().map(|put| put.note);
    for note in changed.chain(before.iter().map(|old| old.note)) {
        let Some(summary) = notes.iter_mut().find(|summary| summary.id == note) else {
            continue;
        };
        if let LoadedPreview::Known(preview) = loaded_preview(run, note) {
            summary.preview = preview;
        }
    }
}

enum LoadedPreview {
    Known(Option<String>),
    Unknown,
}

fn loaded_preview(run: LoadedRun<'_>, note: NoteId) -> LoadedPreview {
    let of_note = |note_block: &NoteBlock| note_block.note == note;
    let (Some(first), Some(last)) = (
        run.blocks.iter().position(of_note),
        run.blocks.iter().rposition(of_note),
    ) else {
        return LoadedPreview::Unknown;
    };
    if first == 0 && !run.reaches_start {
        return LoadedPreview::Unknown;
    }
    let preview = note_preview(
        run.blocks[first..=last]
            .iter()
            .map(|note_block| note_block.block.text()),
    );
    let more_unloaded = last + 1 == run.blocks.len() && !run.reaches_end;
    if preview.is_none() && more_unloaded {
        return LoadedPreview::Unknown;
    }
    LoadedPreview::Known(preview)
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
