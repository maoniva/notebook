//! Times switching notebooks in a library file, as the desktop program shows it in a 1200 by 900 window with the
//! notes sidebar open: `measure-notebook-switching <library-file>`.
//!
//! It adds a second notebook to the file, then switches between it and the first 40 times through the notebook
//! switcher, and writes `switch notebook: ms=..` to standard output for each: the app's part on the test host, from
//! the press on the menu item to the frame after it, with the save and the read the app waits for.

use std::path::PathBuf;
use std::process::ExitCode;

use notebook_app::program_words_or_usage;
use notebook_test_support::time_notebook_switching;

const USAGE: &str = "usage: measure-notebook-switching <library-file>";

fn main() -> ExitCode {
    let arguments = match program_words_or_usage(std::env::args().skip(1), &[], USAGE) {
        Ok(arguments) => arguments,
        Err(code) => return code,
    };
    let [library_file] = arguments.as_slice() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    match time_notebook_switching(PathBuf::from(library_file), &mut std::io::stdout()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("measure-notebook-switching: {message}");
            ExitCode::FAILURE
        }
    }
}
