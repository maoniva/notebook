use notebook_merge::{
    BlockMerge, NamedNotebook, NoteFields, NotebookFields, block_kept_beside, merge_block,
    merge_note, merge_notebook, order_key_clash, unique_notebook_names,
};
use notebook_model::{BlockId, Id, NoteBlock, OrderKey, Time};
use notebook_store::{Content, ContentId, NoteToPut, NotebookToPut, RemoteItem};

use crate::part_work::{MergeReading, ReadRecord, ReceiptRecord, RecordToRead};
use crate::payloads::{content_from_payload, payload};
use crate::pulling::{PulledRecord, ServerCopy};
use crate::sync_tables::Agreed;

/// The items of the remote change a slice makes, each with what its receipt stores once it is written.
///
/// Each record is merged with the rules of `notebook-merge` against what was agreed and this device's copy as
/// stored. A merge that differs from the server's copy stays queued, to be pushed: overlapping text kept as a second
/// block, a notebook name numbered, an order key repaired. A notebook or block of this device's that the merge
/// renames or moves is an item of its own, before the record that made it move. `random` gives the random bytes of
/// a new block's id.
pub fn merged_slice(
    slice: &[PulledRecord],
    reading: &MergeReading,
    random: &mut dyn FnMut() -> [u8; 12],
) -> Vec<(RemoteItem, ReceiptRecord)> {
    let mut merging = SliceMerge {
        reading,
        in_slice: slice.iter().map(|pulled| pulled.id).collect(),
        notebooks: reading
            .notebooks
            .iter()
            .map(|(notebook, _)| named_notebook(notebook))
            .collect(),
        items: Vec::new(),
        random,
    };
    for pulled in slice {
        if let Some(read) = reading.records.iter().find(|read| read.id == pulled.id) {
            merging.take(pulled, read);
        }
    }
    merging.items
}

struct SliceMerge<'a> {
    reading: &'a MergeReading,
    in_slice: Vec<ContentId>,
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
        let local = read.stored.content.as_ref();
        let base = read.agreed.as_ref().map(|agreed| &agreed.base);
        let unchanged_here =
            read.stored.change_number.is_none() || local.map(payload).as_ref() == base;
        let merged = match local {
            Some(local) if !unchanged_here => merged_content(read, local, &copy.content),
            None if !unchanged_here => Merged::Value(None),
            _ => Merged::Value(Some(copy.content.clone())),
        };
        let value = match merged {
            Merged::Value(Some(Content::Notebook(notebook))) => {
                Some(Content::Notebook(self.named(notebook)))
            }
            Merged::Value(Some(Content::Block(block))) => {
                Some(Content::Block(self.placed(block).0))
            }
            Merged::Value(value) => value,
            Merged::KeptBoth { server, local } => {
                Some(Content::Block(self.kept_both(server, &local)))
            }
        };
        self.push(read, value, copy);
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
            },
            receipt,
        ));
    }

    fn take_deletion(&mut self, pulled: &PulledRecord, read: &ReadRecord) {
        let local = read.stored.content.as_ref();
        let base = read.agreed.as_ref().map(|agreed| &agreed.base);
        let unchanged_here =
            read.stored.change_number.is_none() || local.map(payload).as_ref() == base;
        let (value, stays_queued) = if unchanged_here {
            (None, false)
        } else {
            (local.cloned(), local.is_some())
        };
        if local.is_none() && read.agreed.is_none() {
            return;
        }
        self.items.push((
            RemoteItem {
                id: pulled.id,
                value,
                read_change_number: read.stored.change_number,
                stays_queued,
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
        let (server, next) = self.placed(server);
        let random = (self.random)();
        let mut id_random = [0; 10];
        id_random.copy_from_slice(&random[..10]);
        let id = BlockId::new(Id::new(time_of(local.block.id()), id_random));
        let kept = block_kept_beside(local, id, server.block.order_key(), next.as_ref());
        self.push_beside(ContentId::Block(id), Content::Block(kept), None);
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
            },
            ReceiptRecord::Unchanged,
        ));
    }
}

/// What a merge of `pulled` reads: the record, and the place of the server's copy when it is a block.
pub fn record_to_read(pulled: &PulledRecord) -> RecordToRead {
    let server_place = match pulled.copy.as_ref().map(|copy| &copy.content) {
        Some(Content::Block(note_block)) => {
            Some((note_block.note, note_block.block.order_key().clone()))
        }
        _ => None,
    };
    RecordToRead {
        id: pulled.id,
        server_place,
    }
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

fn named_notebook(notebook: &NotebookToPut) -> NamedNotebook {
    NamedNotebook {
        id: notebook.id,
        name: notebook.name.clone(),
        created: notebook.created,
    }
}

fn notebook_fields(notebook: &NotebookToPut) -> NotebookFields {
    NotebookFields {
        name: notebook.name.clone(),
        created: notebook.created,
    }
}

const fn note_fields(note: &NoteToPut) -> NoteFields {
    NoteFields {
        notebook: note.notebook,
        created: note.created,
        modified: note.modified,
        written: note.written,
        deleted: note.deleted,
    }
}

const fn note_to_put(remote: &NoteToPut, merged: &NoteFields) -> NoteToPut {
    NoteToPut {
        id: remote.id,
        notebook: merged.notebook,
        created: merged.created,
        modified: merged.modified,
        written: merged.written,
        deleted: merged.deleted,
    }
}

fn time_of(id: BlockId) -> Time {
    let bytes = id.id().to_bytes();
    let mut millis = [0; 8];
    millis[2..].copy_from_slice(&bytes[..6]);
    Time::from_unix_millis(i64::from_be_bytes(millis))
}
