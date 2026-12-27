use std::io::Write;
use std::path::PathBuf;
use std::time::Instant;

use crate::generated_library::refuse_protected_data_folder;
use notebook_app::wall_clock;
use notebook_library::OpenLibrary;
use notebook_store::{Direction, FingerprintedTextLayoutEnvironment, LaunchPlace, LaunchRequest};
use notebook_store_sqlite::start_storage_thread;

const BLOCKS_PER_SCREEN: u32 = 46;
const LAYOUT_ENVIRONMENT: FingerprintedTextLayoutEnvironment = FingerprintedTextLayoutEnvironment {
    text_width: 640,
    text_size: 13,
    layout_fingerprint: *b"measured",
};

/// Times reading the library file at `library_file`, as `measure-reading` does, writing a line to `out` for each
/// step.
///
/// # Errors
///
/// Returns why when the library file lies in a protected data folder, when storage fails, the library holds no notebook, or `out` cannot be written.
pub fn time_reads(library_file: PathBuf, out: &mut dyn Write) -> Result<(), String> {
    refuse_protected_data_folder(&library_file)?;
    let storage = start_storage_thread().map_err(|error| error.to_string())?;
    let started = Instant::now();
    let mut library = OpenLibrary::open(storage, library_file);
    finish_step(
        &mut library,
        out,
        &ReadStep {
            name: "open",
            started,
            blocks_before: None,
        },
    )?;

    let started = Instant::now();
    library.read_at_launch(LaunchRequest {
        opens_at: LaunchPlace::WhereItWas,
        notebook: None,
        note_order: None,
        environment: LAYOUT_ENVIRONMENT,
        blocks_before: BLOCKS_PER_SCREEN,
        blocks_after: BLOCKS_PER_SCREEN,
        now: wall_clock(),
    });
    finish_step(
        &mut library,
        out,
        &ReadStep {
            name: "launch read",
            started,
            blocks_before: Some(0),
        },
    )?;
    if library.notebook().is_none() {
        return Err("the library holds no notebook".to_owned());
    }

    while !library.reaches_start() {
        let blocks_before = library.loaded_blocks().len();
        let started = Instant::now();
        library.read_more(Direction::Backward, BLOCKS_PER_SCREEN);
        finish_step(
            &mut library,
            out,
            &ReadStep {
                name: "screen read",
                started,
                blocks_before: Some(blocks_before),
            },
        )?;
        library.unload(Direction::Forward, blocks_before, &[]);
    }
    Ok(())
}

struct ReadStep<'a> {
    name: &'a str,
    started: Instant,
    blocks_before: Option<usize>,
}

fn finish_step(
    library: &mut OpenLibrary,
    out: &mut dyn Write,
    step: &ReadStep<'_>,
) -> Result<(), String> {
    let ReadStep {
        name,
        started,
        blocks_before,
    } = *step;
    library.wait_for_replies();
    let milliseconds = started.elapsed().as_secs_f64() * 1000.0;
    if let Some(failure) = library.failure() {
        return Err(failure.to_string());
    }
    let written = match blocks_before {
        Some(before) => writeln!(
            out,
            "{name}: ms={milliseconds:.3} blocks={}",
            library.loaded_blocks().len() - before
        ),
        None => writeln!(out, "{name}: ms={milliseconds:.3}"),
    };
    written.map_err(|error| error.to_string())
}
