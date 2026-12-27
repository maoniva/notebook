use std::io::Write;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::generated_library::refuse_protected_data_folder;
use notebook_app::wall_clock;
use notebook_editing::Patch;
use notebook_library::{OpenLibrary, ViewToSave};
use notebook_model::{Block, NoteBlock, TextOffset, TextPosition, TextSelection};
use notebook_store::{
    FingerprintedTextLayoutEnvironment, LaunchPlace, LaunchRequest, ViewportAnchorToSave,
};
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

/// Times saving 3 unsaved blocks of the library file at `library_file` 100 times, as `measure-saving` does, writing
/// a line `save: ms=.. blocks=3` to `out` for each save.
///
/// # Errors
///
/// Returns why when the library file lies in a protected data folder, when storage fails, the library holds no notebook or no saved viewport anchor, or fewer than 3
/// blocks are loaded from the anchor's block.
pub fn time_saves(library_file: PathBuf, out: &mut dyn Write) -> Result<(), String> {
    refuse_protected_data_folder(&library_file)?;
    let storage = start_storage_thread().map_err(|error| error.to_string())?;
    let mut library = OpenLibrary::open(storage, library_file);
    library.read_at_launch(LaunchRequest {
        opens_at: LaunchPlace::WhereItWas,
        notebook: None,
        note_order: None,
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
        .viewport_anchor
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
            selection: TextSelection::caret(TextPosition::new(anchor.block, TextOffset::START)),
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
        writeln!(out, "save: ms={milliseconds:.3} blocks={BLOCKS_PER_SAVE}")
            .map_err(|error| error.to_string())?;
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
