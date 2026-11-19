//! Times saving 3 unsaved blocks of a library file, as the desktop program saves them in a 1200 by 900 window:
//! `measure-saving <library-file>`.
//!
//! It opens the file and takes the read at launch around its saved viewport anchor. Then, 100 times, it edits the
//! anchor's block and the two after it, adding a letter to the end of each, and saves them with the viewport anchor,
//! waiting for storage to answer, as the app does on the interface thread. It writes `save: ms=.. blocks=3` to
//! standard output for each save. The time runs from asking for the save to taking in its answer.

use std::path::PathBuf;
use std::process::ExitCode;

use notebook_test_support::time_saves;

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [library_file] = arguments.as_slice() else {
        eprintln!("usage: measure-saving <library-file>");
        return ExitCode::from(2);
    };
    match time_saves(PathBuf::from(library_file), &mut std::io::stdout()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("measure-saving: {message}");
            ExitCode::FAILURE
        }
    }
}
