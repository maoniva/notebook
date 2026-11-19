use notebook_editing::{NotePlace, Patch};
use notebook_model::{NoteBlock, NoteId, Time};
use notebook_store::NoteSummary;

/// Applies `patch` to `blocks`, loaded blocks next to each other in notebook order.
///
/// It puts each block the patch puts in place of the block of the same id, or among the blocks of its note at its
/// order key, and then removes the blocks the patch removes, so a patch that replaces every block of a note still
/// finds the note.
///
/// A block put into a note with no loaded block goes where the patch puts that note back or adds it: next to the note
/// it names, or after every loaded block for a note at the end. It is not placed when the patch puts no such note
/// back or the note it names has no loaded block either.
pub fn apply_patch(blocks: &mut Vec<NoteBlock>, patch: &Patch) {
    for put in &patch.put {
        let same_id = blocks
            .iter()
            .position(|note_block| note_block.block.id() == put.block.id());
        if let Some(place) = same_id {
            let kept_in_place = blocks[place].note == put.note
                && blocks[place].block.order_key() == put.block.order_key();
            if kept_in_place {
                blocks[place] = put.clone();
                continue;
            }
            blocks.remove(place);
        }
        let in_note = |note_block: &NoteBlock| note_block.note == put.note;
        let Some(first) = blocks.iter().position(in_note) else {
            if let Some(place) = place_of_put_note(blocks, patch, put.note) {
                blocks.insert(place, put.clone());
            }
            continue;
        };
        let after_note = blocks[first..]
            .iter()
            .position(|note_block| !in_note(note_block))
            .map_or(blocks.len(), |other| first + other);
        let place = blocks[first..after_note]
            .iter()
            .position(|note_block| note_block.block.order_key() > put.block.order_key())
            .map_or(after_note, |later| first + later);
        blocks.insert(place, put.clone());
    }
    blocks.retain(|note_block| !patch.remove.contains(&note_block.block.id()));
}

fn place_of_put_note(blocks: &[NoteBlock], patch: &Patch, note: NoteId) -> Option<usize> {
    let put_note = patch
        .put_notes
        .iter()
        .find(|put_note| put_note.note == note)?;
    match put_note.place {
        NotePlace::After(other) => blocks
            .iter()
            .rposition(|note_block| note_block.note == other)
            .map(|last| last + 1),
        NotePlace::Before(other) => blocks
            .iter()
            .position(|note_block| note_block.note == other),
        NotePlace::AtEnd => Some(blocks.len()),
    }
}

pub fn move_note_summaries(
    notes: &mut Vec<NoteSummary>,
    removed_notes: &mut Vec<NoteSummary>,
    patch: &Patch,
    time: Time,
) {
    for removed in &patch.remove_notes {
        if let Some(place) = notes.iter().position(|summary| summary.id == *removed) {
            removed_notes.push(notes.remove(place));
        }
    }
    for put_note in &patch.put_notes {
        let place_of = |other: NoteId| notes.iter().position(|summary| summary.id == other);
        let place = match put_note.place {
            NotePlace::After(other) => place_of(other).map(|place| place + 1),
            NotePlace::Before(other) => place_of(other),
            NotePlace::AtEnd => Some(notes.len()),
        };
        let Some(place) = place else {
            continue;
        };
        let kept = removed_notes
            .iter()
            .position(|summary| summary.id == put_note.note);
        let summary = kept.map_or_else(
            || new_note_summary(put_note.note, notes[..place].last(), time),
            |kept| removed_notes.remove(kept),
        );
        notes.insert(place, summary);
    }
}

fn new_note_summary(note: NoteId, note_before: Option<&NoteSummary>, time: Time) -> NoteSummary {
    let just_after_note_before =
        note_before.map(|before| Time::from_unix_millis(before.created.unix_millis() + 1));
    NoteSummary {
        id: note,
        created: just_after_note_before.map_or(time, |after| after.max(time)),
        modified: time,
        block_count: 0,
        text_bytes: 0,
        large_heading_count: 0,
        small_heading_count: 0,
        height: None,
    }
}
