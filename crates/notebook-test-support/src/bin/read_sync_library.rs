//! Prints whether a library file joined a library and how many records it agreed on with the server, read through
//! the sync engine's own part work: `read-sync-library <library-file>`. The tools that check a device synced call it
//! rather than reading the engine's tables themselves.

use std::path::Path;
use std::process::ExitCode;

use notebook_app::program_words_or_usage;
use notebook_test_support::report_sync_library;

const USAGE: &str = "usage: read-sync-library <library-file>";

fn main() -> ExitCode {
    let arguments = match program_words_or_usage(std::env::args().skip(1), &[], USAGE) {
        Ok(arguments) => arguments,
        Err(code) => return code,
    };
    let [path] = arguments.as_slice() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    match report_sync_library(Path::new(path), &mut std::io::stdout()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("read-sync-library: {message}");
            ExitCode::FAILURE
        }
    }
}
