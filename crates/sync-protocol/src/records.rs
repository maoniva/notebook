use std::collections::HashSet;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::byte_fields::bounded_bytes;
use crate::identifiers::{RecordKind, RecordName, Writer};
use crate::json::{at_most, required};
use crate::limits::{
    FETCH_NAMES, PAYLOAD_BYTES, PULL_PAGE_RECORDS, PUSH_RECORDS, SERVER_PUSH_PAYLOAD_BYTES,
};
use crate::numbers::{Generation, Sequence, Version};

bounded_bytes!(
    "A record's payload, sealed: at most 1,048,576 bytes.",
    RecordPayload,
    0,
    PAYLOAD_BYTES
);

bounded_bytes!(
    "The sealed parent a record may carry for the server, 1 to 256 bytes. This client always sends none.",
    SealedParent,
    1,
    256
);

/// Where a pull starts: the generation, the last write seen, and the oldest deletion it can still be told of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cursor {
    /// The library's generation.
    pub generation: Generation,
    /// The last write the device has seen.
    pub seq: Sequence,
    /// The oldest deletion the cursor can still be told of.
    pub floor: Sequence,
}

/// A record to save: created with no expected version, updated against the version the device last saw.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RecordSave {
    /// The record's name.
    pub name: RecordName,
    /// The record's kind.
    pub kind: RecordKind,
    /// The sealed parent, always `None` from this client.
    #[serde(deserialize_with = "required")]
    pub parent: Option<SealedParent>,
    /// The device that writes it.
    pub writer: Writer,
    /// The version the save is made against, or `None` to create the record.
    #[serde(deserialize_with = "required")]
    pub expected_version: Option<Version>,
    /// The sealed payload.
    pub payload: RecordPayload,
}

/// A record to delete, against the version the device last saw.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RecordDeletion {
    /// The record's name.
    pub name: RecordName,
    /// The version the deletion is made against.
    #[serde(deserialize_with = "required")]
    pub expected_version: Option<Version>,
}

/// Why a push is refused before it is sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BatchProblem {
    /// It saves and deletes more than 400 records.
    TooManyRecords,
    /// It names one record twice.
    NamesARecordTwice,
    /// Its sealed payloads come to more than the server takes.
    TooManyPayloadBytes,
}

impl fmt::Display for BatchProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooManyRecords => write!(f, "has more than {PUSH_RECORDS} records"),
            Self::NamesARecordTwice => write!(f, "names a record twice"),
            Self::TooManyPayloadBytes => {
                write!(f, "has more than {SERVER_PUSH_PAYLOAD_BYTES} payload bytes")
            }
        }
    }
}

impl std::error::Error for BatchProblem {}

/// The saves and deletions of one push, checked against the server's limits.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "PushRequestFields")]
pub struct PushRequest {
    generation: Generation,
    saves: Vec<RecordSave>,
    deletions: Vec<RecordDeletion>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PushRequestFields {
    generation: Generation,
    saves: Vec<RecordSave>,
    deletions: Vec<RecordDeletion>,
}

impl TryFrom<PushRequestFields> for PushRequest {
    type Error = BatchProblem;

    fn try_from(fields: PushRequestFields) -> Result<Self, BatchProblem> {
        Self::new(fields.generation, fields.saves, fields.deletions)
    }
}

impl PushRequest {
    /// The push, or the problem that keeps the server from taking it.
    ///
    /// # Errors
    ///
    /// The first [`BatchProblem`] found.
    pub fn new(
        generation: Generation,
        saves: Vec<RecordSave>,
        deletions: Vec<RecordDeletion>,
    ) -> Result<Self, BatchProblem> {
        let names: Vec<&RecordName> = saves
            .iter()
            .map(|save| &save.name)
            .chain(deletions.iter().map(|deletion| &deletion.name))
            .collect();
        if names.len() > PUSH_RECORDS {
            return Err(BatchProblem::TooManyRecords);
        }
        if names.iter().collect::<HashSet<_>>().len() != names.len() {
            return Err(BatchProblem::NamesARecordTwice);
        }
        let payload_bytes: usize = saves.iter().map(|save| save.payload.bytes().len()).sum();
        if payload_bytes > SERVER_PUSH_PAYLOAD_BYTES {
            return Err(BatchProblem::TooManyPayloadBytes);
        }
        Ok(Self {
            generation,
            saves,
            deletions,
        })
    }

    /// The generation it is made in.
    #[must_use]
    pub const fn generation(&self) -> Generation {
        self.generation
    }

    /// The records it saves.
    #[must_use]
    pub fn saves(&self) -> &[RecordSave] {
        &self.saves
    }

    /// The records it deletes.
    #[must_use]
    pub fn deletions(&self) -> &[RecordDeletion] {
        &self.deletions
    }
}

/// A live record as the server holds it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServerRecord {
    /// The record's name.
    pub name: RecordName,
    /// The record's kind.
    pub kind: RecordKind,
    /// The sealed parent, if its writer sent one.
    #[serde(deserialize_with = "required")]
    pub parent: Option<SealedParent>,
    /// The device that wrote this copy.
    pub writer: Writer,
    /// The version of this copy.
    pub version: Version,
    /// The sealed payload.
    pub payload: RecordPayload,
}

/// What the server did with one save or deletion of a push.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "camelCase", deny_unknown_fields)]
pub enum PushResult {
    /// Saved at a new version.
    Saved {
        /// The record's name.
        name: RecordName,
        /// Its new version.
        version: Version,
    },
    /// Deleted, or already gone.
    Deleted {
        /// The record's name.
        name: RecordName,
    },
    /// Refused, because the server's copy is not the expected version.
    Conflict {
        /// The record's name.
        name: RecordName,
        /// The server's copy.
        server: ServerRecord,
    },
    /// Refused, because the record to update does not exist.
    NotFound {
        /// The record's name.
        name: RecordName,
    },
    /// Refused, because the record is deleted: a save against this version brings it back.
    Tombstone {
        /// The record's name.
        name: RecordName,
        /// The version of the deletion.
        version: Version,
    },
}

/// The results of a push, one for each save and deletion.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PushReply {
    /// The results.
    #[serde(deserialize_with = "at_most::<_, _, PUSH_RECORDS>")]
    pub results: Vec<PushResult>,
}

/// A request for the next page of changes after a cursor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PullRequest {
    /// Where the page starts.
    pub cursor: Cursor,
}

/// A page of changes: records written and records deleted after the cursor.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PullReply {
    /// The live records changed.
    #[serde(deserialize_with = "at_most::<_, _, PULL_PAGE_RECORDS>")]
    pub records: Vec<ServerRecord>,
    /// The records deleted, by name.
    #[serde(deserialize_with = "at_most::<_, _, PULL_PAGE_RECORDS>")]
    pub deletions: Vec<RecordName>,
    /// Where the next page starts.
    pub cursor: Cursor,
    /// Whether another page follows.
    pub more_coming: bool,
}

/// A request for records by name, 1 to 64 of them, each once.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "FetchRequestFields")]
pub struct FetchRequest {
    generation: Generation,
    names: Vec<RecordName>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FetchRequestFields {
    generation: Generation,
    names: Vec<RecordName>,
}

/// Why a fetch is refused before it is sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FetchProblem {
    /// It names no record.
    NamesNone,
    /// It names more than 64 records.
    NamesTooMany,
    /// It names one record twice.
    NamesARecordTwice,
}

impl fmt::Display for FetchProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NamesNone => write!(f, "names is empty"),
            Self::NamesTooMany => write!(f, "names more than {FETCH_NAMES} records"),
            Self::NamesARecordTwice => write!(f, "names a record twice"),
        }
    }
}

impl std::error::Error for FetchProblem {}

impl TryFrom<FetchRequestFields> for FetchRequest {
    type Error = FetchProblem;

    fn try_from(fields: FetchRequestFields) -> Result<Self, FetchProblem> {
        Self::new(fields.generation, fields.names)
    }
}

impl FetchRequest {
    /// The fetch, or the problem that keeps the server from taking it.
    ///
    /// # Errors
    ///
    /// The first [`FetchProblem`] found.
    pub fn new(generation: Generation, names: Vec<RecordName>) -> Result<Self, FetchProblem> {
        if names.is_empty() {
            return Err(FetchProblem::NamesNone);
        }
        if names.len() > FETCH_NAMES {
            return Err(FetchProblem::NamesTooMany);
        }
        if names.iter().collect::<HashSet<_>>().len() != names.len() {
            return Err(FetchProblem::NamesARecordTwice);
        }
        Ok(Self { generation, names })
    }

    /// The generation it is made in.
    #[must_use]
    pub const fn generation(&self) -> Generation {
        self.generation
    }

    /// The names it asks for.
    #[must_use]
    pub fn names(&self) -> &[RecordName] {
        &self.names
    }
}

/// What the server holds under one name asked for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "camelCase", deny_unknown_fields)]
pub enum FetchResult {
    /// The live record.
    Current {
        /// The record.
        record: ServerRecord,
    },
    /// The record is deleted.
    Deleted {
        /// The record's name.
        name: RecordName,
    },
    /// No record has the name.
    NotFound {
        /// The record's name.
        name: RecordName,
    },
}

/// The results of a fetch, one for each name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FetchReply {
    /// The results.
    #[serde(deserialize_with = "at_most::<_, _, FETCH_NAMES>")]
    pub results: Vec<FetchResult>,
}
