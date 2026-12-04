//! Times opening and closing the sidebars in a library file, as the desktop program shows it in a 1200 by 900
//! window: `measure-sidebars <library-file>`.
//!
//! It opens and closes the info sidebar and the notes sidebar with their keys 20 times each, and writes
//! `sidebar frame: ms=..` to standard output for each frame while a sidebar slides: the app's part on the test host.

use std::path::PathBuf;
use std::process::ExitCode;

use notebook_app::program_words_or_usage;
use notebook_test_support::time_sidebars;

const USAGE: &str = "usage: measure-sidebars <library-file>";

fn main() -> ExitCode {
    let arguments = match program_words_or_usage(std::env::args().skip(1), &[], USAGE) {
        Ok(arguments) => arguments,
        Err(code) => return code,
    };
    let [library_file] = arguments.as_slice() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    match time_sidebars(PathBuf::from(library_file), &mut std::io::stdout()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("measure-sidebars: {message}");
            ExitCode::FAILURE
        }
    }
}
