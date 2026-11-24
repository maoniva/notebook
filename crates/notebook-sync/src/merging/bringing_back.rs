use notebook_model::NoteId;
use notebook_store::{ChangeNumber, Content, ContentId, RemoteItem};

use super::SliceMerge;
use crate::part_work::{MergeReading, ReceiptRecord};
use crate::payloads::content_from_payload;
use crate::pulling::{PulledRecord, ServerCopy};
use crate::sync_tables::parent_of as sync_parent;

pub(super) fn notes_deleted_for_good_here(
    reading: &MergeReading,
    notes_edited_elsewhere: &[NoteId],
) -> Vec<NoteId> {
    let mut notes: Vec<NoteId> = Vec::new();
    for note in notes_edited_elsewhere {
        let deleted_here = (reading.records.iter().chain(&reading.related)).any(|read| {
            read.id == ContentId::Note(*note)
                && read.stored.content.is_none()
                && read.stored.change_number.is_some()
                && read.agreed.is_some()
        });
        if deleted_here && !notes.contains(note) {
            notes.push(*note);
        }
    }
    notes
}

impl SliceMerge<'_> {
    pub(super) fn of_a_note_deleted_for_good(&self, id: ContentId, copy: &ServerCopy) -> bool {
        let note = match (id, &copy.content) {
            (ContentId::Note(note), _) => note,
            (_, Content::Block(note_block)) => note_block.note,
            _ => return false,
        };
        self.notes_deleted_for_good.contains(&note)
    }

    pub(super) fn bring_back_notes_deleted_for_good(
        &mut self,
        slice: &[PulledRecord],
    ) -> Vec<ContentId> {
        let mut taken = Vec::new();
        for note in self.notes_deleted_for_good.clone() {
            let id = ContentId::Note(note);
            let pulled = slice.iter().find(|pulled| pulled.id == id);
            let read = self.reading.records.iter().find(|read| read.id == id);
            if let (Some(pulled), Some(read)) = (pulled, read)
                && self.merged_in_slice.contains(&id)
            {
                self.take(pulled, read);
                taken.push(id);
            } else if let Some((id, value, change_number)) = self.deleted_here(id) {
                self.bring_back_parent(&value);
                self.push_brought_back(id, value, change_number);
                self.bring_back_blocks(note);
            }
        }
        taken
    }

    pub(super) fn bring_back_parent(&mut self, content: &Content) {
        let Some(parent) = sync_parent(content) else {
            return;
        };
        if let Some((id, value, change_number)) = self.deleted_here(parent) {
            self.push_brought_back(id, value, change_number);
        }
    }

    pub(super) fn bring_back_blocks(&mut self, note: NoteId) {
        let blocks: Vec<_> = (self.reading.related.iter())
            .filter_map(|related| self.deleted_here(related.id))
            .filter(|(_, value, _)| {
                matches!(value, Content::Block(note_block) if note_block.note == note)
            })
            .collect();
        for (id, value, change_number) in blocks {
            self.push_brought_back(id, value, change_number);
        }
    }

    pub(super) fn deleted_here(
        &self,
        id: ContentId,
    ) -> Option<(ContentId, Content, Option<ChangeNumber>)> {
        if self.merged_in_slice.contains(&id) {
            return None;
        }
        let related = self.related(id)?;
        let change_number = related.stored.change_number?;
        if related.stored.content.is_some() {
            return None;
        }
        let base = &related.agreed.as_ref()?.base;
        let value = content_from_payload(id, base).ok()?;
        Some((id, value, Some(change_number)))
    }

    pub(super) fn push_brought_back(
        &mut self,
        id: ContentId,
        value: Content,
        read_change_number: Option<ChangeNumber>,
    ) {
        self.items.push((
            RemoteItem {
                id,
                value: Some(value),
                read_change_number,
                stays_queued: false,
                written_with_next: false,
            },
            ReceiptRecord::Unchanged,
        ));
    }
}
