use std::collections::{HashMap, HashSet};

use notebook_editing::{NotePlace, Patch};
use notebook_model::{BlockId, NoteBlock, NoteId, Time};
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
    let removed: HashSet<BlockId> = patch.remove.iter().copied().collect();
    let places: HashMap<BlockId, usize> = blocks
        .iter()
        .enumerate()
        .map(|(place, note_block)| (note_block.block.id(), place))
        .collect();
    let mut moved: HashMap<BlockId, &NoteBlock> = HashMap::new();
    let mut inserted: Vec<&NoteBlock> = Vec::new();
    for put in &patch.put {
        if let Some(&place) = places.get(&put.block.id()) {
            let kept_in_place = blocks[place].note == put.note
                && blocks[place].block.order_key() == put.block.order_key();
            if kept_in_place {
                blocks[place] = put.clone();
                continue;
            }
            moved.insert(put.block.id(), put);
        }
        inserted.push(put);
    }
    for group in note_groups(&inserted) {
        insert_into_note(blocks, patch, &group, &moved);
    }
    blocks.retain(|note_block| {
        let id = note_block.block.id();
        let old_copy = moved.get(&id).is_some_and(|put| *put != note_block);
        !old_copy && !removed.contains(&id)
    });
}

fn note_groups<'a>(inserted: &[&'a NoteBlock]) -> Vec<Vec<&'a NoteBlock>> {
    let mut groups: Vec<Vec<&NoteBlock>> = Vec::new();
    let mut group_of_note: HashMap<NoteId, usize> = HashMap::new();
    for put in inserted {
        let group = *group_of_note.entry(put.note).or_insert_with(|| {
            groups.push(Vec::new());
            groups.len() - 1
        });
        groups[group].push(put);
    }
    for group in &mut groups {
        group.sort_by(|one, other| one.block.order_key().cmp(other.block.order_key()));
    }
    groups
}

fn insert_into_note(
    blocks: &mut Vec<NoteBlock>,
    patch: &Patch,
    group: &[&NoteBlock],
    moved: &HashMap<BlockId, &NoteBlock>,
) {
    let note = group[0].note;
    let in_note = |note_block: &NoteBlock| note_block.note == note;
    let Some(first) = blocks.iter().position(in_note) else {
        if let Some(place) = place_of_put_note(blocks, patch, note) {
            blocks.splice(place..place, group.iter().map(|put| (*put).clone()));
        }
        return;
    };
    let after_note = blocks[first..]
        .iter()
        .position(|note_block| !in_note(note_block))
        .map_or(blocks.len(), |other| first + other);
    let kept: Vec<NoteBlock> = blocks
        .drain(first..after_note)
        .filter(|old| !moved.contains_key(&old.block.id()))
        .collect();
    let mut merged = Vec::with_capacity(kept.len() + group.len());
    let mut kept = kept.into_iter().peekable();
    for put in group {
        while let Some(earlier) = kept.next_if(|old| old.block.order_key() <= put.block.order_key())
        {
            merged.push(earlier);
        }
        merged.push((*put).clone());
    }
    merged.extend(kept);
    blocks.splice(first..first, merged);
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
