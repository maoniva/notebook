use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use notebook_sync_net::{DevelopmentAccess, NetworkServer, SyncServerAddress};
use sync_protocol::{LibraryId, LibraryKey, sha256};

use crate::sync_harness::join_library;

/// The folders an access file may be written in, so that a scratch library's access never lands in an app's own data
/// folder.
const SCRATCH_ROOT: &str = "/var/tmp";

/// Starts a new library on the server at `address` and writes an access file for each of `devices` devices.
///
/// Each device is joined to the library and signed in, and its access written to `device-<n>.access` in `folder`,
/// which a program is given with `NOTEBOOK_SYNC_ACCESS`. It returns the files' paths.
///
/// The library's id and key are made from the time and the process, which is enough for a scratch library on a
/// local Worker and nothing more.
///
/// # Errors
///
/// Says why when the folder is outside `/var/tmp`, a request is refused, or a file cannot be written.
pub fn make_sync_access(address: &str, folder: &Path, devices: u8) -> Result<Vec<PathBuf>, String> {
    if !folder.starts_with(SCRATCH_ROOT) {
        return Err(format!("{} is not under {SCRATCH_ROOT}", folder.display()));
    }
    let address = SyncServerAddress::parse(address).map_err(|refused| refused.to_string())?;
    let since_epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let seed = sha256(format!("{since_epoch} {}", std::process::id()).as_bytes());
    let library = LibraryId::new(seed[..16].try_into().unwrap_or([1; 16]));
    let library_key = LibraryKey::new(seed[16..].try_into().unwrap_or([2; 16]));
    let mut server = NetworkServer::new(address);
    std::fs::create_dir_all(folder)
        .map_err(|error| format!("{} cannot be made: {error}", folder.display()))?;
    (1..=devices)
        .map(|number| {
            let (signed, writer) = join_library(&mut server, library, &library_key, number)?;
            let access = DevelopmentAccess {
                signed,
                library_key,
                writer,
            };
            let path = folder.join(format!("device-{number}.access"));
            std::fs::write(&path, access.to_text())
                .map_err(|error| format!("{} cannot be written: {error}", path.display()))?;
            Ok(path)
        })
        .collect()
}
