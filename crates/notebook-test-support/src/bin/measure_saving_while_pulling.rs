//! Times typing and saving on the test host while the sync engine pulls and applies another device's library of the
//! large generated library's size: `measure-saving-while-pulling <library-file> <other-device's-library-file>`.
//!
//! The other device's file is made at the second path and pushed to an in-memory server first; the first file, with
//! its saved viewport anchor, is then opened in the app on the test host, which joins that library and types and
//! saves while it pulls. It writes `key: ms=..`, `save: ms=..` and `taking in: ms=.. messages=..` to standard output
//! for each letter, save and wake that took in the engine's messages, and `pulled: notebooks=.. blocks=..` at the end.

use std::path::Path;
use std::process::ExitCode;

use notebook_app::program_words_or_usage;
use notebook_test_support::time_saving_while_pulling;

const USAGE: &str =
    "usage: measure-saving-while-pulling <library-file> <other-device's-library-file>";

fn main() -> ExitCode {
    let arguments = match program_words_or_usage(std::env::args().skip(1), &[], USAGE) {
        Ok(arguments) => arguments,
        Err(code) => return code,
    };
    let [library_file, other_library_file] = arguments.as_slice() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    match time_saving_while_pulling(
        Path::new(library_file),
        Path::new(other_library_file),
        &mut std::io::stdout(),
    ) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("measure-saving-while-pulling: {message}");
            ExitCode::FAILURE
        }
    }
}
