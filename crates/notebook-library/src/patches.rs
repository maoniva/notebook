use notebook_editing::{NotePlace, Patch};
use notebook_model::{NoteId, Time};
use notebook_store::NoteSummary;

pub fn move_note_summaries(
    notes: &mut Vec<NoteSummary>,
    removed_notes: &mut Vec<NoteSummary>,
    patch: &Patch,
    time: Time,
) {
    for removed in &patch.remove_notes {
        if let Some(place) = notes.iter().position(|summary| summary.id == *removed) {
            removed_notes.push(NoteSummary {
                block_count: 0,
                text_bytes: 0,
                large_heading_count: 0,
                small_heading_count: 0,
                ..notes.remove(place)
            });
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
        written: None,
        block_count: 0,
        text_bytes: 0,
        large_heading_count: 0,
        small_heading_count: 0,
        height: None,
        preview: None,
    }
}
