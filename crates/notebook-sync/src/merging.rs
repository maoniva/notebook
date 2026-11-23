use notebook_merge::{
    BlockMerge, NamedNotebook, block_kept_beside, merge_block, merge_note, merge_notebook,
    order_key_clash, unique_notebook_names,
};
use notebook_model::{BlockId, Id, NoteBlock, NoteId, OrderKey};
use notebook_store::{ChangeNumber, Content, ContentId, NotebookToPut, RemoteItem};

mod fields;
mod recently_deleted;

use fields::{named_notebook, note_fields, note_to_put, notebook_fields, time_of};
use recently_deleted::{
    brought_back_from_recently_deleted, kept_from_recently_deleted, not_deleted,
    note_edited_elsewhere,
};

use crate::part_work::{MergeReading, ReadRecord, ReceiptRecord, RecordToRead};
use crate::payloads::{content_from_payload, payload};
use crate::pulling::{PulledRecord, ServerCopy};
use crate::sync_tables::{Agreed, parent_of as sync_parent};

/// The items of the remote change a slice makes, each with what its receipt stores once it is written.
///
/// Each record is merged with the rules of `notebook-merge` against what was agreed and this device's copy as
/// stored. A server's copy this device wrote is a push of its own whose reply it never stored, as when the reply
/// was lost: that copy is the base, so this device's copy, changed only on top of it since, wins. A merge that
/// differs from the server's copy stays queued, to be pushed: overlapping text kept as a second block, written
/// together with the server's text of the block or not at all, a notebook
/// name numbered, an order key repaired. A notebook or block of this device's that the merge
/// renames or moves is an item of its own, before the record that made it move. `random` gives the random bytes of
/// a new block's id.
///
/// A record deleted on one side and changed on the other comes back ("Deleting" in `docs/design/sync.md`). A note
/// this device deleted that the server's copy brings back brings back with it its notebook and its blocks from their
/// bases, when this device deleted them too. A deletion the server sends of a record this device changed is not
/// applied: the record stays queued, with nothing agreed, so that it is pushed against the server's tombstone, and
/// so does a block of a note kept that way and a notebook still holding a note. A block another device changed, in
/// a note this device moved to Recently Deleted, is an edit of that note, which is then not deleted; and in a note
/// this device deleted for good, brings the note back whole, as an edit of it does, even when that block alone
/// shows the edit.
/// `deleted_in_page` names what the server deleted in the page the slice is of.
pub fn merged_slice(
    slice: &[PulledRecord],
    reading: &MergeReading,
    deleted_in_page: &[ContentId],
    random: &mut dyn FnMut() -> [u8; 12],
) -> Vec<(RemoteItem, ReceiptRecord)> {
    let merged_in_slice: Vec<_> = (slice.iter())
        .filter(|pulled| brings_news(pulled, reading))
        .map(|pulled| pulled.id)
        .collect();
    let notes_edited_elsewhere: Vec<_> = (slice.iter())
        .filter_map(|pulled| note_edited_elsewhere(pulled, reading))
        .collect();
    let notes_deleted_for_good = notes_deleted_for_good_here(reading, &notes_edited_elsewhere);
    let mut merging = SliceMerge {
        notes_deleted_for_good,
        reading,
        deleted_in_page,
        in_slice: slice.iter().map(|pulled| pulled.id).collect(),
        arriving_places: slice.iter().filter_map(arriving_place).collect(),
        items: brought_back_from_recently_deleted(
            reading,
            &notes_edited_elsewhere,
            &merged_in_slice,
        ),
        merged_in_slice,
        notes_edited_elsewhere,
        notebooks: reading
            .notebooks
            .iter()
            .map(|(notebook, _)| named_notebook(notebook))
            .collect(),
        random,
    };
    let notes_first = merging.bring_back_notes_deleted_for_good(slice);
    for pulled in slice
        .iter()
        .filter(|pulled| !notes_first.contains(&pulled.id))
    {
        if let Some(read) = reading.records.iter().find(|read| read.id == pulled.id) {
            merging.take(pulled, read);
        }
    }
    merging.items
}

fn notes_deleted_for_good_here(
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

struct SliceMerge<'a> {
    reading: &'a MergeReading,
    deleted_in_page: &'a [ContentId],
    in_slice: Vec<ContentId>,
    arriving_places: Vec<(NoteId, OrderKey)>,
    merged_in_slice: Vec<ContentId>,
    notes_edited_elsewhere: Vec<NoteId>,
    notes_deleted_for_good: Vec<NoteId>,
    notebooks: Vec<NamedNotebook>,
    items: Vec<(RemoteItem, ReceiptRecord)>,
    random: &'a mut dyn FnMut() -> [u8; 12],
}

enum Merged {
    Value(Option<Content>),
    KeptBoth { server: NoteBlock, local: NoteBlock },
}

impl SliceMerge<'_> {
    fn take(&mut self, pulled: &PulledRecord, read: &ReadRecord) {
        let agreed_version = read.agreed.as_ref().and_then(|agreed| agreed.version);
        let Some(copy) = &pulled.copy else {
            self.take_deletion(pulled, read);
            return;
        };
        if Some(copy.version) == agreed_version {
            return;
        }
        let read_against_own_push;
        let read = if copy.written_here {
            read_against_own_push = ReadRecord {
                agreed: Some(Agreed {
                    version: Some(copy.version),
                    base: copy.payload.clone(),
                }),
                ..read.clone()
            };
            &read_against_own_push
        } else {
            read
        };
        let local = read.stored.content.as_ref();
        let base = read.agreed.as_ref().map(|agreed| &agreed.base);
        let changed_here = changed_here(read);
        let brought_back = local.is_none()
            && changed_here
            && (base != Some(&copy.payload) || self.of_a_note_deleted_for_good(read.id, copy));
        let merged = match local {
            Some(local) if changed_here => merged_content(read, local, &copy.content),
            None if changed_here && !brought_back => Merged::Value(None),
            _ => Merged::Value(Some(copy.content.clone())),
        };
        if brought_back {
            self.bring_back_parent(&copy.content);
        }
        let value = match merged {
            Merged::Value(Some(Content::Notebook(notebook))) => {
                Some(Content::Notebook(self.named(notebook)))
            }
            Merged::Value(Some(Content::Block(block))) => {
                Some(Content::Block(self.placed(block).0))
            }
            Merged::Value(Some(Content::Note(note)))
                if kept_from_recently_deleted(read, &self.notes_edited_elsewhere) =>
            {
                Some(Content::Note(not_deleted(note)))
            }
            Merged::Value(value) => value,
            Merged::KeptBoth { server, local } => {
                Some(Content::Block(self.kept_both(server, &local)))
            }
        };
        self.push(read, value, copy);
        if brought_back && let ContentId::Note(note) = read.id {
            self.bring_back_blocks(note);
        }
    }

    fn of_a_note_deleted_for_good(&self, id: ContentId, copy: &ServerCopy) -> bool {
        let note = match (id, &copy.content) {
            (ContentId::Note(note), _) => note,
            (_, Content::Block(note_block)) => note_block.note,
            _ => return false,
        };
        self.notes_deleted_for_good.contains(&note)
    }

    /// Brings back whole each note this device deleted for good that the slice shows was edited elsewhere, before
    /// the slice's other records: from the server's copy when the slice brings news of the note, and with its
    /// notebook and its blocks from their bases otherwise. Gives the records it took from the slice.
    fn bring_back_notes_deleted_for_good(&mut self, slice: &[PulledRecord]) -> Vec<ContentId> {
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

    fn bring_back_parent(&mut self, content: &Content) {
        let Some(parent) = sync_parent(content) else {
            return;
        };
        if let Some((id, value, change_number)) = self.deleted_here(parent) {
            self.push_brought_back(id, value, change_number);
        }
    }

    fn bring_back_blocks(&mut self, note: NoteId) {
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

    fn deleted_here(&self, id: ContentId) -> Option<(ContentId, Content, Option<ChangeNumber>)> {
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

    fn related(&self, id: ContentId) -> Option<&ReadRecord> {
        self.reading.related.iter().find(|related| related.id == id)
    }

    fn push_brought_back(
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

    fn push(&mut self, read: &ReadRecord, value: Option<Content>, copy: &ServerCopy) {
        let receipt = ReceiptRecord::Agreed(Agreed {
            version: Some(copy.version),
            base: copy.payload.clone(),
        });
        let stays_queued = value.as_ref().map(payload).as_ref() != Some(&copy.payload);
        self.items.push((
            RemoteItem {
                id: read.id,
                value,
                read_change_number: read.stored.change_number,
                stays_queued,
                written_with_next: false,
            },
            receipt,
        ));
    }

    fn take_deletion(&mut self, pulled: &PulledRecord, read: &ReadRecord) {
        let Some(local) = read.stored.content.as_ref() else {
            if read.agreed.is_some() {
                self.push_gone(pulled.id, None, read.stored.change_number);
            }
            return;
        };
        if self.kept_from_deletion(read, local) {
            self.items.push((
                RemoteItem {
                    id: pulled.id,
                    value: Some(local.clone()),
                    read_change_number: read.stored.change_number,
                    stays_queued: true,
                    written_with_next: false,
                },
                ReceiptRecord::Gone,
            ));
            return;
        }
        if let ContentId::Note(note) = pulled.id {
            let blocks: Vec<_> = (self.reading.related.iter())
                .filter(|related| !self.in_slice.contains(&related.id))
                .filter(|related| {
                    matches!(&related.stored.content, Some(Content::Block(note_block)) if note_block.note == note)
                })
                .map(|related| (related.id, related.stored.change_number))
                .collect();
            for (block, change_number) in blocks {
                self.push_gone(block, None, change_number);
            }
        }
        self.push_gone(pulled.id, None, read.stored.change_number);
    }

    fn kept_from_deletion(&self, read: &ReadRecord, local: &Content) -> bool {
        if changed_here(read) {
            return true;
        }
        match local {
            Content::Block(note_block) => {
                let note = ContentId::Note(note_block.note);
                self.related(note).is_some_and(|related| {
                    related.stored.content.is_some()
                        && changed_here(related)
                        && (related.agreed.is_none() || self.deleted_in_page.contains(&note))
                })
            }
            Content::Note(note) => self.reading.related.iter().any(|related| {
                related.stored.change_number.is_some()
                    && matches!(&related.stored.content, Some(Content::Block(note_block)) if note_block.note == note.id)
            }),
            Content::Notebook(notebook) => self
                .reading
                .notebooks_holding_notes
                .contains(&notebook.id),
        }
    }

    fn push_gone(
        &mut self,
        id: ContentId,
        value: Option<Content>,
        read_change_number: Option<ChangeNumber>,
    ) {
        self.items.push((
            RemoteItem {
                id,
                value,
                read_change_number,
                stays_queued: false,
                written_with_next: false,
            },
            ReceiptRecord::Gone,
        ));
    }

    fn named(&mut self, mut notebook: NotebookToPut) -> NotebookToPut {
        self.notebooks.retain(|other| other.id != notebook.id);
        self.notebooks.push(named_notebook(&notebook));
        for (id, name) in unique_notebook_names(&self.notebooks) {
            if let Some(working) = self.notebooks.iter_mut().find(|other| other.id == id) {
                working.name.clone_from(&name);
            }
            if id == notebook.id {
                notebook.name = name;
            } else if !self.in_slice.contains(&ContentId::Notebook(id)) {
                self.rename_stored(id, name);
            }
        }
        notebook
    }

    fn rename_stored(&mut self, id: notebook_model::NotebookId, name: String) {
        let Some((stored, change_number)) = self
            .reading
            .notebooks
            .iter()
            .find(|(stored, _)| stored.id == id)
        else {
            return;
        };
        self.push_beside(
            ContentId::Notebook(id),
            Content::Notebook(NotebookToPut {
                name,
                ..stored.clone()
            }),
            *change_number,
        );
    }

    fn placed(&mut self, mut block: NoteBlock) -> (NoteBlock, Option<OrderKey>) {
        let order_key = block.block.order_key().clone();
        let Some(place) = self
            .reading
            .places
            .iter()
            .find(|place| place.note == block.note && place.order_key == order_key)
        else {
            return (block, None);
        };
        let holder = place.holder.as_ref().filter(|(holder, _)| {
            holder.id() != block.block.id()
                && !self.in_slice.contains(&ContentId::Block(holder.id()))
        });
        let Some((holder, change_number)) = holder else {
            return (block, place.next.clone());
        };
        let moved = order_key_clash(
            block.block.id(),
            holder.id(),
            &order_key,
            place.next.as_ref(),
        );
        if moved.id == block.block.id() {
            block.block = moved.applied_to(&block.block);
            return (block, place.next.clone());
        }
        let content = Content::Block(NoteBlock {
            note: block.note,
            block: moved.applied_to(holder),
        });
        self.push_beside(ContentId::Block(holder.id()), content, *change_number);
        (block, Some(moved.order_key))
    }

    fn kept_both(&mut self, server: NoteBlock, local: &NoteBlock) -> NoteBlock {
        let (server, stored_next) = self.placed(server);
        let after = server.block.order_key();
        let next = self
            .arriving_places
            .iter()
            .filter(|(note, order_key)| *note == server.note && order_key > after)
            .map(|(_, order_key)| order_key)
            .chain(stored_next.as_ref())
            .min()
            .cloned();
        let random = (self.random)();
        let id_random: [u8; 10] = random[..10].try_into().unwrap_or_default();
        let id = BlockId::new(Id::new(time_of(local.block.id()), id_random));
        let kept = block_kept_beside(local, id, after, next.as_ref());
        self.push_beside(ContentId::Block(id), Content::Block(kept), None);
        if let Some((kept_item, _)) = self.items.last_mut() {
            kept_item.written_with_next = true;
        }
        server
    }

    fn push_beside(
        &mut self,
        id: ContentId,
        value: Content,
        read_change_number: Option<notebook_store::ChangeNumber>,
    ) {
        self.items.push((
            RemoteItem {
                id,
                value: Some(value),
                read_change_number,
                stays_queued: true,
                written_with_next: false,
            },
            ReceiptRecord::Unchanged,
        ));
    }
}

/// What a merge of `pulled` reads: the record, the place of the server's copy when it is a block, and what the
/// server's copy belongs to.
pub fn record_to_read(pulled: &PulledRecord) -> RecordToRead {
    let server = pulled.copy.as_ref().map(|copy| &copy.content);
    let server_place = match server {
        Some(Content::Block(note_block)) => {
            Some((note_block.note, note_block.block.order_key().clone()))
        }
        _ => None,
    };
    RecordToRead {
        id: pulled.id,
        server_place,
        server_parent: server.and_then(sync_parent),
        deleted_on_server: pulled.copy.is_none(),
    }
}

fn brings_news(pulled: &PulledRecord, reading: &MergeReading) -> bool {
    let Some(copy) = &pulled.copy else {
        return true;
    };
    let agreed_version = reading
        .records
        .iter()
        .find(|read| read.id == pulled.id)
        .and_then(|read| read.agreed.as_ref())
        .and_then(|agreed| agreed.version);
    agreed_version != Some(copy.version)
}

fn arriving_place(pulled: &PulledRecord) -> Option<(NoteId, OrderKey)> {
    let Some(Content::Block(block)) = pulled.copy.as_ref().map(|copy| &copy.content) else {
        return None;
    };
    Some((block.note, block.block.order_key().clone()))
}

fn changed_here(read: &ReadRecord) -> bool {
    let base = read.agreed.as_ref().map(|agreed| &agreed.base);
    read.stored.change_number.is_some()
        && read.stored.content.as_ref().map(payload).as_ref() != base
}

fn merged_content(read: &ReadRecord, local: &Content, remote: &Content) -> Merged {
    let base = read
        .agreed
        .as_ref()
        .and_then(|agreed| content_from_payload(read.id, &agreed.base).ok());
    match (local, remote) {
        (Content::Notebook(local), Content::Notebook(remote)) => {
            let base = match &base {
                Some(Content::Notebook(base)) => Some(notebook_fields(base)),
                _ => None,
            };
            let merged = merge_notebook(
                base.as_ref(),
                &notebook_fields(local),
                &notebook_fields(remote),
            );
            Merged::Value(Some(Content::Notebook(NotebookToPut {
                id: remote.id,
                name: merged.name,
                created: merged.created,
            })))
        }
        (Content::Note(local), Content::Note(remote)) => {
            let base = match &base {
                Some(Content::Note(base)) => Some(note_fields(base)),
                _ => None,
            };
            let merged = merge_note(base.as_ref(), &note_fields(local), &note_fields(remote));
            Merged::Value(Some(Content::Note(note_to_put(remote, &merged))))
        }
        (Content::Block(local), Content::Block(remote)) => {
            let base = match base {
                Some(Content::Block(base)) => Some(base),
                _ => None,
            };
            match merge_block(base.as_ref(), local, remote) {
                BlockMerge::Merged(block) => Merged::Value(Some(Content::Block(block))),
                BlockMerge::KeptBoth { server, local } => Merged::KeptBoth { server, local },
            }
        }
        _ => Merged::Value(Some(remote.clone())),
    }
}
