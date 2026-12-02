//! Times the note list of a library file, as the desktop program shows it in a 1200 by 900 window with the notes
//! sidebar open: `measure-note-list <library-file>`.
//!
//! It turns the wheel over the note list from its end to its start, a line at a time, and writes `note list frame:
//! ms=..` to standard output for each line. Then it presses a row every few rows down the list, and writes `go to
//! note: ms=..` for each press. Each time is the app's part, on the test host: the input and the frame after it,
//! with every read from storage the app waits for.

use std::path::PathBuf;
use std::process::ExitCode;

use notebook_app::program_words_or_usage;
use notebook_test_support::time_note_list;

const USAGE: &str = "usage: measure-note-list <library-file>";

fn main() -> ExitCode {
    let arguments = match program_words_or_usage(std::env::args().skip(1), &[], USAGE) {
        Ok(arguments) => arguments,
        Err(code) => return code,
    };
    let [library_file] = arguments.as_slice() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    match time_note_list(PathBuf::from(library_file), &mut std::io::stdout()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("measure-note-list: {message}");
            ExitCode::FAILURE
        }
    }
}
