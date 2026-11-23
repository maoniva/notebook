use notebook_sync_contract::SyncStatus;

use crate::script::recorded_storage::LibraryWrite;
use crate::script::steps::{BlockName, ReadStep, Step, block_name, read_step};
use crate::script::words::Values;
use crate::sync_harness::RoundEnd;

/// A step of a script of several devices, or about sync.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SyncStep {
    /// A round on one device, named, or on every device in turn until a turn changes nothing.
    Sync {
        device: Option<String>,
        end: RoundEnd,
    },
    /// The newest sync status the app was told, or none.
    ExpectSyncStatus(Option<SyncStatus>),
    /// The writes the app sent storage since the last such expectation.
    ExpectLibraryWrites(Vec<LibraryWrite>),
    /// A remote change from a scripted sync engine that puts the text in the block.
    RemoteChangePutsText { block: BlockName, text: String },
}

const SYNC_STATUSES: &[(&str, Option<SyncStatus>)] = &[
    ("none", None),
    ("up to date", Some(SyncStatus::UpToDate)),
    ("syncing", Some(SyncStatus::Syncing)),
    ("offline", Some(SyncStatus::Offline)),
    ("unavailable", Some(SyncStatus::Unavailable)),
];

pub const SYNC_STEPS: &[(&str, ReadStep)] = &[
    ("sync all", |_| {
        Ok(Step::Sync(SyncStep::Sync {
            device: None,
            end: RoundEnd::AtRest,
        }))
    }),
    ("sync", read_sync),
    ("on", read_on),
    ("expect sync status", |values| {
        Ok(Step::Sync(SyncStep::ExpectSyncStatus(values.one_of(
            "a sync status: none, up to date, syncing, offline or unavailable",
            SYNC_STATUSES,
        )?)))
    }),
    ("expect library writes", read_expect_library_writes),
    ("remote change puts", |values| {
        let block = block_name(values)?;
        values.exactly("text")?;
        let text = values.word("the block's text, in quotes")?.text.clone();
        Ok(Step::Sync(SyncStep::RemoteChangePutsText { block, text }))
    }),
];

fn read_sync(values: &mut Values) -> Result<Step, String> {
    let device = values.word("a device's name")?.text.clone();
    let end = if values.rest_is_empty() {
        RoundEnd::AtRest
    } else {
        for word in ["and", "crash", "before", "its", "bases", "are", "stored"] {
            values.exactly(word)?;
        }
        RoundEnd::CrashBeforeBasesAreStored
    };
    Ok(Step::Sync(SyncStep::Sync {
        device: Some(device),
        end,
    }))
}

fn read_on(values: &mut Values) -> Result<Step, String> {
    let named = values.word("a device's name and a colon, such as A:")?;
    let device = named
        .text
        .strip_suffix(':')
        .filter(|name| !name.is_empty() && !named.quoted)
        .ok_or_else(|| {
            format!(
                "expected a device's name and a colon, but found \"{}\"",
                named.text
            )
        })?
        .to_owned();
    let rest = values.rest();
    let step = read_step(rest)
        .unwrap_or_else(|| Err("the words after the device are not a step".to_owned()))?;
    Ok(Step::On {
        device,
        step: Box::new(step),
    })
}

fn read_expect_library_writes(values: &mut Values) -> Result<Step, String> {
    let mut writes = Vec::new();
    if values.next_is("none") {
        values.exactly("none")?;
        return Ok(Step::Sync(SyncStep::ExpectLibraryWrites(writes)));
    }
    loop {
        if values.next_is("save") {
            values.exactly("save")?;
            writes.push(LibraryWrite::Save);
        } else {
            for word in ["remote", "change", "writing"] {
                values.exactly(word)?;
            }
            let written = values.number("how many items it wrote")?;
            values.exactly("refusing")?;
            let refused = values.number("how many items it refused")?;
            writes.push(LibraryWrite::RemoteChange { written, refused });
        }
        if !values.next_is(",") {
            return Ok(Step::Sync(SyncStep::ExpectLibraryWrites(writes)));
        }
        values.exactly(",")?;
    }
}
