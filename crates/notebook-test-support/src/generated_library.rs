use std::error::Error;
use std::ffi::OsString;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use notebook_store::{RequestNumber, StorageAnswer, StorageRequest, StoreError};
use notebook_store_sqlite::start_storage_thread;

use crate::recipe::Recipe;

/// The start of the name of every app's data folder, which a generated library is never written into.
const APP_DATA_FOLDER_PREFIX: &str = "com.avinoam.";

/// Why a generated library could not be made.
#[derive(Debug)]
pub enum GeneratedLibraryError {
    /// The path is inside an app's data folder, such as `com.avinoam.notebook-rust`.
    InAppDataFolder(PathBuf),
    /// A file or folder could not be made, removed or renamed.
    Io(io::Error),
    /// Storage refused the library.
    Store(StoreError),
    /// The storage thread ended before it answered.
    StorageEnded,
}

impl fmt::Display for GeneratedLibraryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InAppDataFolder(path) => write!(
                f,
                "{} is inside an app's data folder, where a generated library is never written",
                path.display()
            ),
            Self::Io(error) => write!(f, "{error}"),
            Self::Store(error) => write!(f, "storage refused the library: {error}"),
            Self::StorageEnded => f.write_str("the storage thread ended before it answered"),
        }
    }
}

impl Error for GeneratedLibraryError {}

impl From<io::Error> for GeneratedLibraryError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// Writes the library of `recipe` to a library file at `path`, replacing any file there.
///
/// The file is written beside `path` and then moved onto it, so a reader never sees half a library.
///
/// # Errors
///
/// Returns an error when `path` is inside an app's data folder, when the file cannot be written, or when storage
/// refuses the library.
pub fn make_generated_library(recipe: &Recipe, path: &Path) -> Result<(), GeneratedLibraryError> {
    let path = std::path::absolute(path)?;
    if path
        .iter()
        .any(|part| part.to_string_lossy().starts_with(APP_DATA_FOLDER_PREFIX))
    {
        return Err(GeneratedLibraryError::InAppDataFolder(path));
    }
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let partial_path = with_suffix(&path, ".partial");
    remove_library_file(&partial_path)?;
    write_library_file(recipe, &partial_path)?;
    remove_library_file(&path)?;
    std::fs::rename(&partial_path, &path)?;
    Ok(())
}

fn write_library_file(recipe: &Recipe, path: &Path) -> Result<(), GeneratedLibraryError> {
    let storage = start_storage_thread()?;
    let requests = [
        StorageRequest::Open(path.to_path_buf()),
        StorageRequest::Save(Box::new(recipe.content())),
        StorageRequest::Close,
    ];
    let request_count = requests.len();
    for (number, request) in (1..).zip(requests) {
        storage
            .send(RequestNumber(number), request)
            .map_err(|_ended| GeneratedLibraryError::StorageEnded)?;
    }
    for _ in 0..request_count {
        let reply = storage
            .wait_for_reply()
            .ok_or(GeneratedLibraryError::StorageEnded)?;
        match reply.answer {
            Ok(StorageAnswer::Opened | StorageAnswer::Saved | StorageAnswer::Closed) => {}
            Ok(other) => unreachable!("storage answered {other:?} to an open, a save or a close"),
            Err(error) => return Err(GeneratedLibraryError::Store(error)),
        }
    }
    Ok(())
}

/// Removes a library file and the files SQLite keeps beside it, when they exist.
fn remove_library_file(path: &Path) -> io::Result<()> {
    for file in [
        path.to_path_buf(),
        with_suffix(path, "-wal"),
        with_suffix(path, "-shm"),
    ] {
        match std::fs::remove_file(&file) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
    }
    Ok(())
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = OsString::from(path.as_os_str());
    name.push(suffix);
    PathBuf::from(name)
}
