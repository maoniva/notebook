use std::io::Write;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use crate::generated_library::refuse_protected_data_folder;
use notebook_app::wall_clock;
use notebook_model::{Block, NoteBlock};
use notebook_store::{
    Content, ContentId, FingerprintedTextLayoutEnvironment, LaunchPlace, LaunchRequest,
    PartWorkSender, RemoteChange, RemoteItem, RequestNumber, Storage, StorageAnswer,
    StorageRequest,
};
use notebook_store_sqlite::start_storage_thread_with_file_parts;
use notebook_sync::{
    Agreed, PartWorkAnswer, ReadRecord, ReceiptRecord, RecordToRead, SLICE_RECORDS, SYNC_FILE_PART,
    SyncPartWork, SyncPartWorkJob, SyncReceipt, payload,
};
use sync_protocol::{Cursor, Generation, Sequence, Version};

/// The slice sizes measured, smallest first, so that how the time grows with the size shows.
pub const MEASURED_SLICE_SIZES: [usize; 4] = [4, 8, 16, 32];
const CHANGES_PER_SIZE: u32 = 100;
const WAIT_BETWEEN_CHANGES: Duration = Duration::from_millis(20);
const LAYOUT_ENVIRONMENT: FingerprintedTextLayoutEnvironment = FingerprintedTextLayoutEnvironment {
    text_width: 640,
    text_size: 17,
    layout_fingerprint: *b"measured",
};

/// [`time_slice_writes`] as a program on a device runs it, to `slice-writing.sqlite` in `data_folder`: it writes each
/// line to standard error after `program`'s name, and gives the exit code the program ends with.
#[must_use]
pub fn report_slice_writes(
    data_folder: Option<&std::path::Path>,
    program: &str,
) -> std::process::ExitCode {
    let Some(data_folder) = data_folder else {
        eprintln!("{program}: there is no data folder");
        return std::process::ExitCode::FAILURE;
    };
    let mut lines = Vec::new();
    let measured = time_slice_writes(data_folder.join("slice-writing.sqlite"), &mut lines);
    for line in String::from_utf8_lossy(&lines).lines() {
        eprintln!("{program}: {line}");
    }
    match measured {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{program}: measure slice writing: {message}");
            std::process::ExitCode::FAILURE
        }
    }
}

/// Times applying remote changes of changed blocks on the storage thread, as `measure-slice-writing` does.
///
/// For each of [`MEASURED_SLICE_SIZES`] it sends 100 `ApplyRemoteChange` requests, each with as many blocks and the
/// sync engine's receipt, which stores a base and a version for each and the cursor.
///
/// It uses the library file at `library_file`, with the sync engine's file part. It writes a line
/// `budgeted slice: blocks=..` with [`SLICE_RECORDS`] first, then a line `slice: ms=.. blocks=..` for each change,
/// timed from sending the request to taking in its reply. The change numbers each change names are read in part
/// work before the timing starts, as the sync thread reads them before it merges.
///
/// # Errors
///
/// Returns why when the library file lies in a protected data folder, when storage fails, the library holds no notebook, fewer blocks than the largest size are read from
/// its saved viewport anchor on, or storage refuses an item.
pub fn time_slice_writes(library_file: PathBuf, out: &mut dyn Write) -> Result<(), String> {
    refuse_protected_data_folder(&library_file)?;
    let largest = MEASURED_SLICE_SIZES.into_iter().max().unwrap_or(0);
    let (storage, part_work) = start_storage_thread_with_file_parts(vec![SYNC_FILE_PART])
        .map_err(|error| error.to_string())?;
    let mut asker = Asker {
        storage,
        part_work,
        next_number: 0,
        next_sequence: 1,
    };
    asker.ask(StorageRequest::Open(library_file))?;
    let launched = match asker.ask(StorageRequest::ReadAtLaunch(LaunchRequest {
        opens_at: LaunchPlace::WhereItWas,
        notebook: None,
        note_order: None,
        environment: LAYOUT_ENVIRONMENT,
        blocks_before: 0,
        blocks_after: u32::try_from(largest).unwrap_or(u32::MAX),
        now: wall_clock(),
    }))? {
        StorageAnswer::ReadAtLaunch(Some(launched)) => launched,
        other => return Err(format!("the launch read found no notebook: {other:?}")),
    };
    let mut blocks = launched.blocks;
    if blocks.len() < largest {
        return Err(format!(
            "only {} blocks are read from the anchor on",
            blocks.len()
        ));
    }
    blocks.truncate(largest);
    writeln!(out, "budgeted slice: blocks={SLICE_RECORDS}").map_err(|error| error.to_string())?;
    for size in MEASURED_SLICE_SIZES {
        for change in 0..CHANGES_PER_SIZE {
            std::thread::sleep(WAIT_BETWEEN_CHANGES);
            blocks = with_a_letter_added(&blocks, change)?;
            let milliseconds = asker.time_remote_change(&blocks[..size])?;
            writeln!(out, "slice: ms={milliseconds:.3} blocks={size}")
                .map_err(|error| error.to_string())?;
        }
    }
    asker.ask(StorageRequest::Close)?;
    Ok(())
}

struct Asker {
    storage: Storage,
    part_work: PartWorkSender,
    next_number: u64,
    next_sequence: u64,
}

impl Asker {
    fn ask(&mut self, request: StorageRequest) -> Result<StorageAnswer, String> {
        self.next_number += 1;
        let number = RequestNumber(self.next_number);
        self.storage
            .send(number, request)
            .map_err(|error| error.to_string())?;
        let reply = self
            .storage
            .wait_for_reply()
            .ok_or("the storage thread ended")?;
        reply.answer.map_err(|error| error.to_string())
    }

    fn read_for_merge(&self, ids: Vec<ContentId>) -> Result<Vec<ReadRecord>, String> {
        let (answer, answered) = mpsc::channel();
        let records = ids
            .into_iter()
            .map(|id| RecordToRead {
                id,
                server_place: None,
                server_parent: None,
                deleted_on_server: false,
            })
            .collect();
        let job = SyncPartWorkJob::new(SyncPartWork::ReadForMerge(records), move |read| {
            let _ignored = answer.send(read);
        });
        self.part_work
            .send(Box::new(job))
            .map_err(|error| error.to_string())?;
        match answered.recv().map_err(|error| error.to_string())? {
            Ok(PartWorkAnswer::ForMerge(reading)) => Ok(reading.records),
            other => Err(format!("the read for a merge gave {other:?}")),
        }
    }

    fn time_remote_change(&mut self, blocks: &[NoteBlock]) -> Result<f64, String> {
        let ids: Vec<ContentId> = blocks
            .iter()
            .map(|note_block| ContentId::Block(note_block.block.id()))
            .collect();
        let read = self.read_for_merge(ids)?;
        let mut items = Vec::with_capacity(blocks.len());
        let mut records = Vec::with_capacity(blocks.len());
        for (note_block, read) in blocks.iter().zip(read) {
            let content = Content::Block(note_block.clone());
            records.push((
                read.id,
                ReceiptRecord::Agreed(Agreed {
                    version: Version::new(self.next_sequence),
                    base: payload(&content),
                }),
            ));
            items.push(RemoteItem::alone(
                read.id,
                Some(content),
                read.stored.change_number,
                false,
            ));
        }
        let receipt = SyncReceipt {
            records,
            cursor: Sequence::new(self.next_sequence).map(|seq| Cursor {
                generation: Generation::SMALLEST,
                seq,
                floor: Sequence::SMALLEST,
            }),
        };
        self.next_sequence += 1;
        let started = Instant::now();
        let answer = self.ask(StorageRequest::ApplyRemoteChange(Box::new(RemoteChange {
            items,
            receipt: Box::new(receipt),
        })))?;
        let milliseconds = started.elapsed().as_secs_f64() * 1000.0;
        match answer {
            StorageAnswer::RemoteChangeWritten(written) if written.refused.is_empty() => {
                Ok(milliseconds)
            }
            other => Err(format!("storage did not write every item: {other:?}")),
        }
    }
}

fn with_a_letter_added(blocks: &[NoteBlock], change: u32) -> Result<Vec<NoteBlock>, String> {
    let letter = char::from(b'a' + u8::try_from(change % 26).unwrap_or(0));
    blocks
        .iter()
        .map(|note_block| {
            let mut parts = note_block.block.clone().into_parts();
            parts.text.push(letter);
            Ok(NoteBlock {
                note: note_block.note,
                block: Block::new(parts).map_err(|error| error.to_string())?,
            })
        })
        .collect()
}
