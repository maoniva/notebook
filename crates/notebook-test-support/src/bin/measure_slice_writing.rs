//! Times writing a slice of 32 changed blocks in one save on the storage thread, with every trigger of the library
//! file in place: `measure-slice-writing <library-file>`.
//!
//! It opens the file, reads 32 blocks from its saved viewport anchor on, then, 100 times, adds a letter to the end of
//! each and saves the 32 in one request, waiting for its reply. It writes `slice: ms=.. blocks=32` to standard output
//! for each write. A remote change of one slice writes as many blocks in one transaction (`docs/design/sync.md`,
//! "Applying a slice").

use std::path::PathBuf;
use std::process::ExitCode;

use notebook_test_support::time_slice_writes;

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [library_file] = arguments.as_slice() else {
        eprintln!("usage: measure-slice-writing <library-file>");
        return ExitCode::from(2);
    };
    match time_slice_writes(PathBuf::from(library_file), &mut std::io::stdout()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("measure-slice-writing: {message}");
            ExitCode::FAILURE
        }
    }
}
