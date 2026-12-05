use notebook_store::{ChangeNumber, ContentId};
use sync_protocol::{
    CLIENT_PUSH_PAYLOAD_BYTES, Generation, PUSH_RECORDS, PushReply, PushRequest, PushResult,
    RecordDeletion, RecordKind, RecordName, RecordPayload, RecordSave, ServerRecord,
};

use crate::access::SyncAccess;
use crate::part_work::{PushedRecord, QueuedRecord};
use crate::payloads::payload;
use crate::record_names::{record_kind, record_name};
use crate::sync_tables::Agreed;

#[derive(Clone, Debug, PartialEq, Eq)]
struct SentRecord {
    name: RecordName,
    id: ContentId,
    change_number: ChangeNumber,
    payload: Option<Vec<u8>>,
}

/// The saves and deletions of one push, built from rows of the change queue, and the rows that needed nothing sent.
#[derive(Debug, Default)]
pub struct PushBatch {
    saves: Vec<(RecordSave, SentRecord)>,
    deletions: Vec<(RecordDeletion, SentRecord)>,
    settled: Vec<PushedRecord>,
    sealed_bytes: usize,
    closed: bool,
}

impl PushBatch {
    /// Whether it holds as many records or bytes as a push may, or a record that did not fit closed it.
    pub const fn is_full(&self) -> bool {
        self.closed
            || self.saves.len() + self.deletions.len() >= PUSH_RECORDS
            || self.sealed_bytes >= CLIENT_PUSH_PAYLOAD_BYTES
    }

    /// Whether it sends nothing.
    pub const fn sends_nothing(&self) -> bool {
        self.saves.is_empty() && self.deletions.is_empty()
    }

    /// The rows that needed nothing sent, settled.
    pub fn take_settled(&mut self) -> Vec<PushedRecord> {
        std::mem::take(&mut self.settled)
    }

    /// Adds the record of `queued`: a save of its payload sealed under `nonce`, a deletion, or nothing to send when
    /// its payload is what was agreed or it never reached the server.
    ///
    /// A payload sealed past [`sync_protocol::PAYLOAD_BYTES`] is left out, neither sent nor settled, so it stays queued. A save that
    /// would take a batch that sends something past [`CLIENT_PUSH_PAYLOAD_BYTES`] is left out too and closes the
    /// batch, so it waits for the next push.
    ///
    /// A record `sent_unchanged` is sent even when its payload is what was agreed, as one brought back beside a
    /// record answered `tombstone`.
    pub fn add(
        &mut self,
        access: &SyncAccess,
        queued: QueuedRecord,
        nonce: [u8; 12],
        sent_unchanged: bool,
    ) {
        let QueuedRecord { change, agreed, .. } = queued;
        let id = change.id;
        let change_number = change.change_number;
        let name =
            RecordName::parse(&record_name(id)).expect("a record name the client makes is valid");
        let expected_version = agreed.as_ref().and_then(|agreed| agreed.version);
        match (change.content.as_ref().map(payload), agreed) {
            (Some(plain), Some(agreed))
                if !sent_unchanged && agreed.version.is_some() && plain == agreed.base =>
            {
                self.settled.push(PushedRecord::Settled {
                    id,
                    change_number,
                    forget: false,
                });
            }
            (Some(plain), _) => {
                let sealed = access
                    .payload_key
                    .seal(nonce, &plain, name.as_str().as_bytes());
                let sealed_length = sealed.len();
                let Some(payload) = RecordPayload::new(sealed) else {
                    return;
                };
                if !self.sends_nothing()
                    && self.sealed_bytes + sealed_length > CLIENT_PUSH_PAYLOAD_BYTES
                {
                    self.closed = true;
                    return;
                }
                self.sealed_bytes += sealed_length;
                let save = RecordSave {
                    name: name.clone(),
                    kind: RecordKind::parse(record_kind(id))
                        .expect("a record kind the client makes is valid"),
                    parent: None,
                    writer: access.writer.clone(),
                    expected_version,
                    payload,
                };
                self.saves.push((
                    save,
                    SentRecord {
                        name,
                        id,
                        change_number,
                        payload: Some(plain),
                    },
                ));
            }
            (None, None) => self.settled.push(PushedRecord::Settled {
                id,
                change_number,
                forget: true,
            }),
            (None, Some(_)) => {
                let deletion = RecordDeletion {
                    name: name.clone(),
                    expected_version,
                };
                self.deletions.push((
                    deletion,
                    SentRecord {
                        name,
                        id,
                        change_number,
                        payload: None,
                    },
                ));
            }
        }
    }

    /// The push request, with notebooks saved before notes and notes before blocks, so the other device meets each
    /// before what names it.
    pub fn request(&mut self, generation: Generation) -> PushRequest {
        self.saves.sort_by_key(|(_, sent)| kind_rank(sent.id));
        let saves = self.saves.iter().map(|(save, _)| save.clone()).collect();
        let deletions = self
            .deletions
            .iter()
            .map(|(deletion, _)| deletion.clone())
            .collect();
        PushRequest::new(generation, saves, deletions)
            .expect("a batch holds at most 400 records and 2,000,000 sealed bytes")
    }

    /// What to store of the push's `reply`, the server's copies of the records that conflicted, and the records
    /// answered `tombstone`.
    pub fn results(self, reply: PushReply) -> PushResults {
        let sent: Vec<SentRecord> = self
            .saves
            .into_iter()
            .map(|(_, sent)| sent)
            .chain(self.deletions.into_iter().map(|(_, sent)| sent))
            .collect();
        let mut pushed = self.settled;
        let mut conflicts = Vec::new();
        let mut tombstoned = Vec::new();
        for result in reply.results {
            let name = match &result {
                PushResult::Saved { name, .. }
                | PushResult::Deleted { name }
                | PushResult::Conflict { name, .. }
                | PushResult::NotFound { name }
                | PushResult::Tombstone { name, .. } => name,
            };
            let Some(record) = sent.iter().find(|sent| sent.name == *name) else {
                continue;
            };
            match result {
                PushResult::Saved { version, .. } => pushed.push(PushedRecord::Saved {
                    id: record.id,
                    change_number: record.change_number,
                    agreed: Agreed {
                        version: Some(version),
                        base: record.payload.clone().unwrap_or_default(),
                    },
                }),
                PushResult::Deleted { .. } => pushed.push(PushedRecord::Settled {
                    id: record.id,
                    change_number: record.change_number,
                    forget: true,
                }),
                PushResult::Conflict { server, .. } => conflicts.push(server),
                PushResult::NotFound { .. } => pushed.push(PushedRecord::VersionMoved {
                    id: record.id,
                    version: None,
                }),
                PushResult::Tombstone { version, .. } => {
                    tombstoned.push(record.id);
                    pushed.push(PushedRecord::VersionMoved {
                        id: record.id,
                        version: Some(version),
                    });
                }
            }
        }
        PushResults {
            pushed,
            conflicts,
            tombstoned,
        }
    }
}

/// What a push's reply says to do.
#[derive(Debug)]
pub struct PushResults {
    /// What to store of each record.
    pub pushed: Vec<PushedRecord>,
    /// The server's copies of the records that conflicted.
    pub conflicts: Vec<ServerRecord>,
    /// The records answered `tombstone`.
    pub tombstoned: Vec<ContentId>,
}

const fn kind_rank(id: ContentId) -> u8 {
    match id {
        ContentId::Notebook(_) => 0,
        ContentId::Note(_) => 1,
        ContentId::Block(_) => 2,
    }
}
