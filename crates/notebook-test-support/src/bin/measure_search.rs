//! Times searching a library file from the notes sidebar's search field, as the desktop program shows it in a 1200
//! by 900 window: `measure-search <library-file>`.
//!
//! It types a few searches into the field a letter at a time and writes `search letter: ms=..` to standard output for
//! each letter: the app's part on the test host and the search on the storage thread, from the letter to the frame
//! that shows the answer.

use std::path::PathBuf;
use std::process::ExitCode;

use notebook_app::program_words_or_usage;
use notebook_test_support::time_search;

const USAGE: &str = "usage: measure-search <library-file>";

fn main() -> ExitCode {
    let arguments = match program_words_or_usage(std::env::args().skip(1), &[], USAGE) {
        Ok(arguments) => arguments,
        Err(code) => return code,
    };
    let [library_file] = arguments.as_slice() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    match time_search(PathBuf::from(library_file), &mut std::io::stdout()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("measure-search: {message}");
            ExitCode::FAILURE
        }
    }
}
