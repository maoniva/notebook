use notebook_model::{
    NoteOrder, NoteSummary, Time, TimeZone, time_or_day_words, written_day_words,
};

/// The date a note list row shows for `note` in `note_order` when it is `now` in `zone`.
///
/// It is its written day in the written order when it has one, as "Nov 22" or "Nov 22, 2025", and otherwise the time
/// that places it, as [`time_or_day_words`] writes it: its created time in the written and created orders and its
/// modified time in the modified order.
#[must_use]
pub fn row_date_in_order(
    note: &NoteSummary,
    note_order: NoteOrder,
    now: Time,
    zone: &TimeZone,
) -> String {
    match (note_order, note.written) {
        (NoteOrder::Written, Some(day)) => written_day_words(day, now, zone),
        (NoteOrder::Written | NoteOrder::Created, _) => time_or_day_words(note.created, now, zone),
        (NoteOrder::Modified, _) => time_or_day_words(note.modified, now, zone),
    }
}
