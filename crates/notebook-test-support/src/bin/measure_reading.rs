//! Times reading a library file on the storage thread, as the desktop program reads it in a 1200 by 900 window at
//! its default text size of 13 px, whose body lines are 20 px: `measure-reading <library-file>`.
//!
//! It opens the file, takes the read at launch with one screen of blocks on either side of the viewport anchor, and
//! then reads one screen of blocks after another towards the start of the notebook until it reaches the start. For
//! each step it writes a line to standard output: `open: ms=..`, `launch read: ms=.. blocks=..` and
//! `screen read: ms=.. blocks=..`. The time runs from sending the request to taking in its reply.

use std::path::PathBuf;
use std::process::ExitCode;

use notebook_app::program_words_or_usage;
use notebook_test_support::time_reads;

const USAGE: &str = "usage: measure-reading <library-file>";

fn main() -> ExitCode {
    let arguments = match program_words_or_usage(std::env::args().skip(1), &[], USAGE) {
        Ok(arguments) => arguments,
        Err(code) => return code,
    };
    let [library_file] = arguments.as_slice() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    match time_reads(PathBuf::from(library_file), &mut std::io::stdout()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("measure-reading: {message}");
            ExitCode::FAILURE
        }
    }
}
