//! The Graphite comparison off the screen, as a program: `graphite-comparison <library-file> [frames]`.
//!
//! It draws the app's real frame of the library in a desktop window and on an iPhone's screen with the engine it was
//! built with, a first frame and then `frames` more, 100 when none is named, and writes the report of
//! `compare_engine` to standard output. Build it with one of the features `vulkan`, `graphite-vulkan`, `metal` and
//! `graphite-metal` (`docs/tasks.md`).

use std::path::Path;
use std::process::ExitCode;

use notebook_graphite_comparison::compare_engine;

const USAGE: &str = "usage: graphite-comparison <library-file> [frames]";
const DEFAULT_FRAMES: usize = 100;

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let (library_file, frames) = match arguments.as_slice() {
        [library_file] => (library_file, Some(DEFAULT_FRAMES)),
        [library_file, frames] => (library_file, frames.parse().ok()),
        _ => (&String::new(), None),
    };
    let Some(frames) = frames.filter(|_| !library_file.is_empty()) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    match compare_engine(Path::new(library_file), frames, &mut std::io::stdout()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("graphite-comparison: {message}");
            ExitCode::FAILURE
        }
    }
}
