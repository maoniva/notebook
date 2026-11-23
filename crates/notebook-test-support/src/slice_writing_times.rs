use std::io::Write;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use notebook_app::wall_clock;
use notebook_model::{Block, NoteBlock};
use notebook_store::{
    FingerprintedTextLayoutEnvironment, LaunchRequest, RequestNumber, Save, Storage, StorageAnswer,
    StorageRequest,
};
use notebook_store_sqlite::start_storage_thread;

const BLOCKS_PER_SLICE: usize = 32;
const SLICES: u32 = 100;
const WAIT_BETWEEN_SLICES: Duration = Duration::from_millis(20);
const LAYOUT_ENVIRONMENT: FingerprintedTextLayoutEnvironment = FingerprintedTextLayoutEnvironment {
    text_width: 640,
    text_size: 17,
    layout_fingerprint: *b"measured",
};

/// Times writing 32 changed blocks in one save on the storage thread, 100 times, as `measure-slice-writing` does.
///
/// A remote change of one slice writes as many blocks in one transaction. It uses the library file at
/// `library_file`, and writes a line `slice: ms=.. blocks=32` to `out` for each write, timed from sending the
/// request to taking in its reply.
///
/// # Errors
///
/// Returns why when storage fails, the library holds no notebook, or fewer than 32 blocks are read from its saved
/// viewport anchor on.
pub fn time_slice_writes(library_file: PathBuf, out: &mut dyn Write) -> Result<(), String> {
    let storage = start_storage_thread().map_err(|error| error.to_string())?;
    let mut asker = Asker {
        storage,
        next_number: 0,
    };
    asker.ask(StorageRequest::Open(library_file))?;
    let launched = match asker.ask(StorageRequest::ReadAtLaunch(LaunchRequest {
        notebook: None,
        note_order: None,
        environment: LAYOUT_ENVIRONMENT,
        blocks_before: 0,
        blocks_after: u32::try_from(BLOCKS_PER_SLICE).unwrap_or(u32::MAX),
        now: wall_clock(),
    }))? {
        StorageAnswer::ReadAtLaunch(Some(launched)) => launched,
        other => return Err(format!("the launch read found no notebook: {other:?}")),
    };
    let mut blocks = launched.blocks;
    if blocks.len() < BLOCKS_PER_SLICE {
        return Err(format!(
            "only {} blocks are read from the anchor on",
            blocks.len()
        ));
    }
    blocks.truncate(BLOCKS_PER_SLICE);
    for slice in 0..SLICES {
        std::thread::sleep(WAIT_BETWEEN_SLICES);
        blocks = with_a_letter_added(&blocks, slice)?;
        let save = Save {
            blocks: blocks.clone(),
            ..Save::default()
        };
        let started = Instant::now();
        asker.ask(StorageRequest::Save(Box::new(save)))?;
        let milliseconds = started.elapsed().as_secs_f64() * 1000.0;
        writeln!(out, "slice: ms={milliseconds:.3} blocks={BLOCKS_PER_SLICE}")
            .map_err(|error| error.to_string())?;
    }
    asker.ask(StorageRequest::Close)?;
    Ok(())
}

struct Asker {
    storage: Storage,
    next_number: u64,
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
}

fn with_a_letter_added(blocks: &[NoteBlock], slice: u32) -> Result<Vec<NoteBlock>, String> {
    let letter = char::from(b'a' + u8::try_from(slice % 26).unwrap_or(0));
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
