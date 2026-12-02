//! Times applying a remote change of one slice of changed blocks on the storage thread, with the sync engine's
//! receipt and every trigger of the library file in place: `measure-slice-writing <library-file>`.
//!
//! It opens the file with the sync engine's file part and reads 32 blocks from its saved viewport anchor on. Then, for
//! slices of 4, 8, 16 and 32 blocks in turn, 100 times each, it adds a letter to the end of each block, reads their
//! change numbers in part work, and sends the slice as one `ApplyRemoteChange`, waiting for its reply. It writes
//! `budgeted slice: blocks=..` with the sync engine's slice size, then `slice: ms=.. blocks=..` to standard output for
//! each change (`docs/design/sync.md`, "Applying a slice").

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
