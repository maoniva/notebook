use std::io::Write;
use std::path::Path;

use notebook_sync::{PartWorkAnswer, SyncPartWork};

use crate::generated_library::refuse_protected_data_folder;
use crate::sync_harness::{open_library_file_to_read, run_sync_part_work};

/// Writes what the library file at `library_file` holds of sync, read through the sync engine's own part work.
///
/// The lines are `joined: 1` or `joined: 0`, whether it is on a library, and `agreed records: <count>`, as the tools
/// that check a device synced print them. The file is opened only to read, so nothing in it changes.
///
/// # Errors
///
/// Says why when the file lies in a protected data folder, does not exist, is not a library of this version with the
/// sync engine's file part at its version, or cannot be read.
pub fn report_sync_library(library_file: &Path, out: &mut dyn Write) -> Result<(), String> {
    refuse_protected_data_folder(library_file)?;
    if !library_file.exists() {
        return Err(format!("{} does not exist", library_file.display()));
    }
    let cannot_read =
        |reason: String| format!("{} cannot be read: {reason}", library_file.display());
    let (_storage, part_work) = open_library_file_to_read(library_file).map_err(cannot_read)?;
    let run = |work| {
        run_sync_part_work(&part_work, work)
            .and_then(|answer| answer.map_err(|error| error.to_string()))
            .map_err(cannot_read)
    };
    let joined = match run(SyncPartWork::ReadSyncLibrary)? {
        PartWorkAnswer::SyncLibrary(row) => row.library.is_some(),
        other => return Err(cannot_read(format!("reading sync_library gave {other:?}"))),
    };
    let agreed = match run(SyncPartWork::CountAgreed)? {
        PartWorkAnswer::AgreedCount(count) => count,
        other => {
            return Err(cannot_read(format!(
                "counting the agreed records gave {other:?}"
            )));
        }
    };
    writeln!(
        out,
        "joined: {}\nagreed records: {agreed}",
        u8::from(joined)
    )
    .map_err(|error| error.to_string())
}
