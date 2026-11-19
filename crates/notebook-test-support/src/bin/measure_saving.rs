//! Times saving 3 unsaved blocks of a library file, as the desktop program saves them in a 1200 by 900 window:
//! `measure-saving <library-file>`.
//!
//! It opens the file and takes the read at launch around its saved viewport anchor. Then, 100 times, it edits the
//! anchor's block and the two after it, adding a letter to the end of each, and saves them with the viewport anchor,
//! waiting for storage to answer, as the app does on the interface thread. It writes `save: ms=.. blocks=3` to
//! standard output for each save. The time runs from asking for the save to taking in its answer.

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use notebook_editing::Patch;
use notebook_library::{OpenLibrary, ViewToSave};
use notebook_model::{Block, NoteBlock, Selection, TextOffset, TextPosition, Time};
use notebook_store::{FingerprintedTextLayoutEnvironment, LaunchRequest, ViewportAnchorToSave};
use notebook_store_sqlite::start_storage_thread;

const BLOCKS_PER_SCREEN: u32 = 36;
const BLOCKS_PER_SAVE: usize = 3;
const SAVES: u32 = 100;
const WAIT_BETWEEN_SAVES: Duration = Duration::from_millis(20);
const LAYOUT_ENVIRONMENT: FingerprintedTextLayoutEnvironment = FingerprintedTextLayoutEnvironment {
    text_width: 640,
    text_size: 17,
    layout_fingerprint: *b"measured",
};

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [library_file] = arguments.as_slice() else {
        eprintln!("usage: measure-saving <library-file>");
        return ExitCode::from(2);
    };
    match measure_saving(PathBuf::from(library_file)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("measure-saving: {message}");
            ExitCode::FAILURE
        }
    }
}

fn measure_saving(library_file: PathBuf) -> Result<(), String> {
    let storage = start_storage_thread().map_err(|error| error.to_string())?;
    let mut library = OpenLibrary::open(storage, library_file);
    library.read_at_launch(LaunchRequest {
        environment: LAYOUT_ENVIRONMENT,
        blocks_before: BLOCKS_PER_SCREEN,
        blocks_after: BLOCKS_PER_SCREEN,
        now: wall_clock(),
    });
    library.wait_for_replies();
    if let Some(failure) = library.failure() {
        return Err(failure.to_string());
    }
    let notebook = library.notebook().ok_or("the library holds no notebook")?;
    let notebook_id = notebook.id;
    let anchor = notebook
        .anchor
        .ok_or("the library holds no saved viewport anchor")?;
    let first = library
        .loaded_blocks()
        .iter()
        .position(|note_block| note_block.block.id() == anchor.block)
        .ok_or("the anchor's block is not loaded")?;
    for save in 0..SAVES {
        std::thread::sleep(WAIT_BETWEEN_SAVES);
        let edited = edited_blocks(&library, first, save)?;
        let patch = Patch {
            put_notes: Vec::new(),
            selection: Selection::caret(TextPosition {
                block: anchor.block,
                offset: TextOffset::START,
            }),
            put: edited,
            remove: Vec::new(),
            remove_notes: Vec::new(),
        };
        library.apply(&patch, wall_clock());
        let view = ViewToSave {
            environment: LAYOUT_ENVIRONMENT,
            note_heights: Vec::new(),
            viewport_anchor: Some(ViewportAnchorToSave {
                notebook: notebook_id,
                block: anchor.block,
                distance_below_viewport_top: 0,
                height_above_in_note: None,
            }),
        };
        let started = Instant::now();
        if !library.save(Some(view), wall_clock()) {
            return Err("nothing was unsaved".to_owned());
        }
        let milliseconds = started.elapsed().as_secs_f64() * 1000.0;
        if let Some(failure) = library.failure() {
            return Err(failure.to_string());
        }
        println!("save: ms={milliseconds:.3} blocks={BLOCKS_PER_SAVE}");
    }
    Ok(())
}

fn edited_blocks(library: &OpenLibrary, first: usize, save: u32) -> Result<Vec<NoteBlock>, String> {
    let letter = char::from(b'a' + u8::try_from(save % 26).unwrap_or(0));
    library
        .loaded_blocks()
        .get(first..first + BLOCKS_PER_SAVE)
        .ok_or("fewer than 3 blocks are loaded from the anchor's block")?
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

fn wall_clock() -> Time {
    let since_epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    Time::from_unix_millis(i64::try_from(since_epoch.as_millis()).unwrap_or(i64::MAX))
}
