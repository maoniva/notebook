//! Times a change of each setting the notes are laid out at, in a library file as the desktop program shows it in a
//! 1200 by 900 window with the settings pane open: `measure-layout-settings <library-file>`.
//!
//! It changes the font, the weight, the line height, the text width, the spacings and the first line indent 20 times
//! each through the settings pane, and writes `change layout setting <setting>: ms=..` to standard output for each
//! change: the app's part on the test host, from the pointer's event to the end of the frame that lays the notes out
//! at the value.

use std::path::PathBuf;
use std::process::ExitCode;

use notebook_app::program_words_or_usage;
use notebook_test_support::time_layout_settings;

const USAGE: &str = "usage: measure-layout-settings <library-file>";

fn main() -> ExitCode {
    let arguments = match program_words_or_usage(std::env::args().skip(1), &[], USAGE) {
        Ok(arguments) => arguments,
        Err(code) => return code,
    };
    let [library_file] = arguments.as_slice() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    match time_layout_settings(PathBuf::from(library_file), &mut std::io::stdout()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("measure-layout-settings: {message}");
            ExitCode::FAILURE
        }
    }
}
