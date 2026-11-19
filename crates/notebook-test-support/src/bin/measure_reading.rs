//! Times reading a library file on the storage thread, as the desktop program reads it in a 1200 by 900 window at
//! its default text size of 13 px, whose body lines are 20 px: `measure-reading <library-file>`.
//!
//! It opens the file, takes the read at launch with one screen of blocks on either side of the viewport anchor, and
//! then reads one screen of blocks after another towards the start of the notebook until it reaches the start. For
//! each step it writes a line to standard output: `open: ms=..`, `launch read: ms=.. blocks=..` and
//! `screen read: ms=.. blocks=..`. The time runs from sending the request to taking in its reply.

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use notebook_library::OpenLibrary;
use notebook_model::Time;
use notebook_store::{Direction, FingerprintedTextLayoutEnvironment, LaunchRequest};
use notebook_store_sqlite::start_storage_thread;

const BLOCKS_PER_SCREEN: u32 = 46;
const LAYOUT_ENVIRONMENT: FingerprintedTextLayoutEnvironment = FingerprintedTextLayoutEnvironment {
    text_width: 640,
    text_size: 13,
    layout_fingerprint: *b"measured",
};

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [library_file] = arguments.as_slice() else {
        eprintln!("usage: measure-reading <library-file>");
        return ExitCode::from(2);
    };
    match measure_reading(PathBuf::from(library_file)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("measure-reading: {message}");
            ExitCode::FAILURE
        }
    }
}

fn measure_reading(library_file: PathBuf) -> Result<(), String> {
    let storage = start_storage_thread().map_err(|error| error.to_string())?;
    let started = Instant::now();
    let mut library = OpenLibrary::open(storage, library_file);
    finish_step(&mut library, "open", started, None)?;

    let started = Instant::now();
    library.read_at_launch(LaunchRequest {
        environment: LAYOUT_ENVIRONMENT,
        blocks_before: BLOCKS_PER_SCREEN,
        blocks_after: BLOCKS_PER_SCREEN,
        now: wall_clock(),
    });
    finish_step(&mut library, "launch read", started, Some(0))?;
    if library.notebook().is_none() {
        return Err("the library holds no notebook".to_owned());
    }

    while !library.reaches_start() {
        let blocks_before = library.loaded_blocks().len();
        let started = Instant::now();
        library.read_more(Direction::Backward, BLOCKS_PER_SCREEN);
        finish_step(&mut library, "screen read", started, Some(blocks_before))?;
        library.unload(Direction::Forward, blocks_before, None);
    }
    Ok(())
}

fn finish_step(
    library: &mut OpenLibrary,
    step: &str,
    started: Instant,
    blocks_before: Option<usize>,
) -> Result<(), String> {
    library.wait_for_replies();
    let milliseconds = started.elapsed().as_secs_f64() * 1000.0;
    if let Some(failure) = library.failure() {
        return Err(failure.to_string());
    }
    match blocks_before {
        Some(before) => println!(
            "{step}: ms={milliseconds:.3} blocks={}",
            library.loaded_blocks().len() - before
        ),
        None => println!("{step}: ms={milliseconds:.3}"),
    }
    Ok(())
}

fn wall_clock() -> Time {
    let since_epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    Time::from_unix_millis(i64::try_from(since_epoch.as_millis()).unwrap_or(i64::MAX))
}
