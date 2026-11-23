use notebook_store::{Content, ContentId, RemoteItem};
use sync_protocol::{RecordName, ServerRecord, Version};

use crate::access::SyncAccess;
use crate::part_work::{ReadRecord, ReceiptRecord};
use crate::payloads::{content_from_payload, payload};
use crate::record_names::content_of_record_name;
use crate::sync_tables::Agreed;

/// A record pulled from the server and opened: its payload and what it holds, or that it was deleted there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PulledRecord {
    /// The notebook, note or block it is the record of.
    pub id: ContentId,
    /// The server's copy, or `None` when the record was deleted there.
    pub copy: Option<ServerCopy>,
}

/// The server's copy of a record, opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServerCopy {
    /// Its version.
    pub version: Version,
    /// Its payload.
    pub payload: Vec<u8>,
    /// What the payload holds.
    pub content: Content,
}

/// The records of a page, and those deleted, opened in order; a record this client cannot name or read is left out.
pub fn opened_records(
    access: &SyncAccess,
    records: &[ServerRecord],
    deletions: &[RecordName],
) -> Vec<PulledRecord> {
    let mut pulled: Vec<PulledRecord> = records
        .iter()
        .filter_map(|record| opened_record(access, record))
        .collect();
    pulled.extend(deletions.iter().filter_map(|name| {
        Some(PulledRecord {
            id: content_of_record_name(name.as_str())?,
            copy: None,
        })
    }));
    pulled
}

fn opened_record(access: &SyncAccess, record: &ServerRecord) -> Option<PulledRecord> {
    let id = content_of_record_name(record.name.as_str())?;
    let payload = access
        .payload_key
        .open(record.payload.bytes(), record.name.as_str().as_bytes())?;
    let content = content_from_payload(id, &payload).ok()?;
    Some(PulledRecord {
        id,
        copy: Some(ServerCopy {
            version: record.version,
            payload,
            content,
        }),
    })
}

/// The item a pulled record makes of the record as read, with what the receipt stores once it is written; `None`
/// when there is nothing to take in, as for this device's own push coming back.
///
/// The merge here keeps only what one side changed: the server's copy when this device's is unchanged since what
/// was agreed, and this device's, staying queued, when both changed (`docs/design/sync.md`, "Merge rules").
pub fn merged(pulled: &PulledRecord, read: &ReadRecord) -> Option<(RemoteItem, ReceiptRecord)> {
    let agreed_version = read.agreed.as_ref().and_then(|agreed| agreed.version);
    let server_version = pulled.copy.as_ref().map(|copy| copy.version);
    if server_version.is_some() && server_version == agreed_version {
        return None;
    }
    let local = read.stored.content.as_ref();
    let local_payload = local.map(payload);
    let base = read.agreed.as_ref().map(|agreed| &agreed.base);
    let server_payload = pulled.copy.as_ref().map(|copy| &copy.payload);
    let receipt = pulled.copy.as_ref().map_or(ReceiptRecord::Gone, |copy| {
        ReceiptRecord::Agreed(Agreed {
            version: Some(copy.version),
            base: copy.payload.clone(),
        })
    });
    let unchanged_here = read.stored.change_number.is_none() || local_payload.as_ref() == base;
    let (value, stays_queued) = if unchanged_here {
        (pulled.copy.as_ref().map(|copy| copy.content.clone()), false)
    } else if local_payload.as_ref() == server_payload {
        (local.cloned(), false)
    } else {
        (local.cloned(), true)
    };
    if local.is_none() && value.is_none() && read.agreed.is_none() {
        return None;
    }
    Some((
        RemoteItem {
            id: pulled.id,
            value,
            read_change_number: read.stored.change_number,
            stays_queued,
        },
        receipt,
    ))
}
