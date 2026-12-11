//! Times frames in which nothing changed over a library file, as the desktop program shows it in a 1200 by 900
//! window with both sidebars open: `measure-unchanged-frames <library-file>`.
//!
//! It writes `unchanged frame: ms=..` to standard output for each of 1,000 frames, after 1,000 not timed: the app's
//! part on the test host.

use std::path::PathBuf;
use std::process::ExitCode;

use notebook_app::program_words_or_usage;
use notebook_test_support::time_unchanged_frames;

const USAGE: &str = "usage: measure-unchanged-frames <library-file>";

fn main() -> ExitCode {
    let arguments = match program_words_or_usage(std::env::args().skip(1), &[], USAGE) {
        Ok(arguments) => arguments,
        Err(code) => return code,
    };
    let [library_file] = arguments.as_slice() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    match time_unchanged_frames(PathBuf::from(library_file), &mut std::io::stdout()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("measure-unchanged-frames: {message}");
            ExitCode::FAILURE
        }
    }
}
