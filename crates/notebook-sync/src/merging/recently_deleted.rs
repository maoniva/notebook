use notebook_merge::moved_to_recently_deleted;
use notebook_model::NoteId;
use notebook_store::{Content, ContentId, NoteToPut, RemoteItem};

use crate::merging::fields::note_fields;
use crate::part_work::{MergeReading, ReadRecord, ReceiptRecord};
use crate::payloads::{content_from_payload, payload};
use crate::pulling::PulledRecord;

pub fn brought_back_from_recently_deleted(
    reading: &MergeReading,
    notes_edited_elsewhere: &[NoteId],
    merged_in_slice: &[ContentId],
) -> Vec<(RemoteItem, ReceiptRecord)> {
    notes_edited_elsewhere
        .iter()
        .filter(|note| !merged_in_slice.contains(&ContentId::Note(**note)))
        .filter_map(|note| {
            reading
                .related
                .iter()
                .find(|read| read.id == ContentId::Note(*note))
        })
        .filter(|read| moved_to_recently_deleted_here(read))
        .filter_map(|read| match read.stored.content {
            Some(Content::Note(note)) => Some((read, note)),
            _ => None,
        })
        .map(|(read, note)| {
            let value = Content::Note(not_deleted(note));
            let base = read.agreed.as_ref().map(|agreed| &agreed.base);
            let stays_queued = base != Some(&payload(&value));
            let item = RemoteItem::alone(
                read.id,
                Some(value),
                read.stored.change_number,
                stays_queued,
            );
            (item, ReceiptRecord::Unchanged)
        })
        .collect()
}

pub fn kept_from_recently_deleted(read: &ReadRecord, notes_edited_elsewhere: &[NoteId]) -> bool {
    matches!(read.id, ContentId::Note(note) if notes_edited_elsewhere.contains(&note))
        && moved_to_recently_deleted_here(read)
}

pub const fn not_deleted(note: NoteToPut) -> NoteToPut {
    NoteToPut {
        deleted: None,
        ..note
    }
}

pub fn note_edited_elsewhere(pulled: &PulledRecord, reading: &MergeReading) -> Option<NoteId> {
    let copy = pulled.copy.as_ref().filter(|copy| !copy.written_here)?;
    let Content::Block(note_block) = &copy.content else {
        return None;
    };
    let agreed = reading
        .records
        .iter()
        .find(|read| read.id == pulled.id)
        .and_then(|read| read.agreed.as_ref());
    let unchanged = agreed
        .is_some_and(|agreed| agreed.version == Some(copy.version) || agreed.base == copy.payload);
    (!unchanged).then_some(note_block.note)
}

fn moved_to_recently_deleted_here(read: &ReadRecord) -> bool {
    let Some(Content::Note(local)) = &read.stored.content else {
        return false;
    };
    let base = read
        .agreed
        .as_ref()
        .and_then(|agreed| content_from_payload(read.id, &agreed.base).ok());
    let Some(Content::Note(base)) = base else {
        return false;
    };
    read.stored.change_number.is_some()
        && moved_to_recently_deleted(&note_fields(&base), &note_fields(local))
}
