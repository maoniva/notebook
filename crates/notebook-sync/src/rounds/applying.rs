use notebook_model::{Block, BlockId, BlockParts, Indent, Kind, NoteBlock, NoteId, OrderKey};
use notebook_store::{Content, ContentId, RemoteChange, RemoteItem};
use notebook_sync_contract::{RemoteChangeNumber, ToApp};
use sync_protocol::Cursor;

use super::{
    AfterApplying, Applying, Awaited, NOTES_READ_FOR_BLOCKS, RoundState, RoundStep, SLICE_ATTEMPTS,
    SyncRounds,
};
use crate::merging::{merged_slice, record_to_read};
use crate::part_work::{MergeReading, PartWorkAnswer, ReceiptRecord, SyncPartWork, SyncReceipt};
use crate::pulling::{PulledRecord, slice_length};
use notebook_sync_contract::SyncStatus;

impl SyncRounds {
    pub(super) fn start_applying(
        &mut self,
        records: Vec<PulledRecord>,
        cursor: Option<Cursor>,
        then: AfterApplying,
    ) {
        let applying = Applying {
            deleted_in_page: records
                .iter()
                .filter(|pulled| pulled.copy.is_none())
                .map(|pulled| pulled.id)
                .collect(),
            waiting: records,
            slice: Vec::new(),
            attempts: 0,
            cursor,
            cursor_stored: false,
            then,
            awaited: Awaited::ReadForMerge,
        };
        self.next_slice(applying);
    }

    pub(super) fn next_slice(&mut self, mut applying: Applying) {
        if applying.waiting.is_empty() {
            self.finish_page(applying);
            return;
        }
        let rest = applying.waiting.split_off(slice_length(&applying.waiting));
        applying.slice = std::mem::replace(&mut applying.waiting, rest);
        applying.attempts = 0;
        self.read_slice(applying);
    }

    pub(super) fn read_slice(&mut self, mut applying: Applying) {
        let records = applying.slice.iter().map(record_to_read).collect();
        applying.awaited = Awaited::ReadForMerge;
        self.state = RoundState::Applying(applying);
        self.steps
            .push_back(RoundStep::RunPartWork(SyncPartWork::ReadForMerge(records)));
    }

    pub(super) fn take_applying_answer(&mut self, mut applying: Applying, answer: PartWorkAnswer) {
        match (applying.awaited, answer) {
            (Awaited::ReadForMerge, PartWorkAnswer::ForMerge(reading)) => {
                self.send_remote_change(applying, &reading);
            }
            (Awaited::NotesWithoutBlocks, PartWorkAnswer::NotesWithoutBlocks(notes)) => {
                self.give_empty_blocks(applying, &notes);
            }
            (Awaited::CursorWritten, PartWorkAnswer::Done) => {
                applying.cursor_stored = true;
                self.after_page(applying.then);
            }
            _ => self.end_round(SyncStatus::Unavailable),
        }
    }

    pub(super) fn send_remote_change(&mut self, mut applying: Applying, reading: &MergeReading) {
        for note in notes_touched(&applying.slice, reading) {
            if !self.progress.notes_touched.contains(&note) {
                self.progress.notes_touched.push(note);
            }
        }
        let mut items = Vec::new();
        let mut records = Vec::new();
        let sources = &mut self.sources;
        let mut nonce = || {
            let mut nonce = [0; 12];
            sources.fill_random(&mut nonce);
            nonce
        };
        for (item, receipt) in merged_slice(
            &applying.slice,
            reading,
            &applying.deleted_in_page,
            &mut nonce,
        ) {
            records.push((item.id, receipt));
            items.push(item);
        }
        if items.is_empty() {
            self.next_slice(applying);
            return;
        }
        let ends_page = applying.waiting.is_empty();
        let cursor = applying
            .cursor
            .filter(|_| ends_page && !self.cursor_waits());
        let change = RemoteChangeNumber(self.next_change);
        self.next_change += 1;
        applying.awaited = Awaited::ChangeApplied(change);
        applying.cursor_stored = cursor.is_some();
        self.state = RoundState::Applying(applying);
        self.steps.push_back(RoundStep::Tell(ToApp::RemoteChange {
            change,
            remote_change: RemoteChange {
                items,
                receipt: Box::new(SyncReceipt { records, cursor }),
            },
        }));
    }

    pub(super) fn take_change_applied(
        &mut self,
        change: RemoteChangeNumber,
        refused: &[ContentId],
    ) {
        if matches!(self.state, RoundState::DroppingStarter { change: Some(dropped), .. } if dropped == change)
            && let RoundState::DroppingStarter { page, .. } =
                std::mem::replace(&mut self.state, RoundState::Resting)
        {
            self.applied_starter_drop(page);
            return;
        }
        let RoundState::Applying(applying) = &self.state else {
            return;
        };
        let awaited = applying.awaited;
        if awaited == Awaited::BlocksGiven(change)
            && let RoundState::Applying(applying) =
                std::mem::replace(&mut self.state, RoundState::Resting)
        {
            self.finish_page(applying);
            return;
        }
        if awaited != Awaited::ChangeApplied(change) {
            return;
        }
        let RoundState::Applying(mut applying) =
            std::mem::replace(&mut self.state, RoundState::Resting)
        else {
            return;
        };
        if refused.is_empty() {
            self.next_slice(applying);
            return;
        }
        applying.cursor_stored = false;
        applying.attempts += 1;
        applying.slice.retain(|pulled| refused.contains(&pulled.id));
        if applying.attempts >= SLICE_ATTEMPTS {
            self.progress.cursor_held_back = true;
            self.next_slice(applying);
            return;
        }
        self.read_slice(applying);
    }

    pub(super) fn finish_page(&mut self, mut applying: Applying) {
        let pull_ends = !matches!(applying.then, AfterApplying::PullNext(_));
        if pull_ends && !self.progress.notes_touched.is_empty() {
            let touched = &mut self.progress.notes_touched;
            let rest = touched.split_off(touched.len().min(NOTES_READ_FOR_BLOCKS));
            let notes = std::mem::replace(touched, rest);
            applying.awaited = Awaited::NotesWithoutBlocks;
            self.state = RoundState::Applying(applying);
            self.steps
                .push_back(RoundStep::RunPartWork(SyncPartWork::ReadNotesWithoutBlocks(
                    notes,
                )));
            return;
        }
        match applying.cursor {
            Some(cursor) if !applying.cursor_stored && !self.cursor_waits() => {
                applying.awaited = Awaited::CursorWritten;
                self.state = RoundState::Applying(applying);
                self.steps
                    .push_back(RoundStep::RunPartWork(SyncPartWork::WriteCursor(cursor)));
            }
            _ => self.after_page(applying.then),
        }
    }

    /// Gives each of `notes`, which hold no block, one empty body block, as a remote change whose items stay queued.
    /// The block's id is the note's, so that two devices that give the same note one give it the same block.
    fn give_empty_blocks(&mut self, mut applying: Applying, notes: &[NoteId]) {
        if notes.is_empty() {
            self.finish_page(applying);
            return;
        }
        let items: Vec<RemoteItem> = notes
            .iter()
            .map(|note| {
                let block = empty_body_block(*note);
                RemoteItem::alone(
                    ContentId::Block(block.block.id()),
                    Some(Content::Block(block)),
                    None,
                    true,
                )
            })
            .collect();
        let records = items
            .iter()
            .map(|item| (item.id, ReceiptRecord::Unchanged))
            .collect();
        let change = RemoteChangeNumber(self.next_change);
        self.next_change += 1;
        applying.awaited = Awaited::BlocksGiven(change);
        self.state = RoundState::Applying(applying);
        self.steps.push_back(RoundStep::Tell(ToApp::RemoteChange {
            change,
            remote_change: RemoteChange {
                items,
                receipt: Box::new(SyncReceipt {
                    records,
                    cursor: None,
                }),
            },
        }));
    }

    pub(super) fn after_page(&mut self, then: AfterApplying) {
        match then {
            AfterApplying::PullNext(cursor) => self.pull(cursor),
            AfterApplying::Push(pass) => self.start_push_pass(pass),
            AfterApplying::DeleteUnconfirmed { after, cursor } => {
                self.read_unconfirmed(after, cursor);
            }
        }
    }
}

/// The notes a slice's records belong to or are, on the server or on this device, whose blocks it may change.
fn notes_touched(slice: &[PulledRecord], reading: &MergeReading) -> Vec<NoteId> {
    let server_copies = slice
        .iter()
        .filter_map(|pulled| pulled.copy.as_ref().map(|copy| &copy.content));
    let stored = reading
        .records
        .iter()
        .filter_map(|record| record.stored.content.as_ref());
    server_copies
        .chain(stored)
        .filter_map(|content| match content {
            Content::Note(note) => Some(note.id),
            Content::Block(note_block) => Some(note_block.note),
            Content::Notebook(_) => None,
        })
        .collect()
}

fn empty_body_block(note: NoteId) -> NoteBlock {
    NoteBlock {
        note,
        block: Block::new(BlockParts {
            id: BlockId::new(note.id()),
            order_key: OrderKey::between(None, None),
            kind: Kind::Body,
            indent: Indent::new(0).expect("0 is an indent"),
            text: String::new(),
            spans: Vec::new(),
        })
        .expect("an empty body block is a block"),
    }
}
