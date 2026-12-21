use std::error::Error;
use std::ffi::OsString;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use notebook_store::{
    RequestNumber, Save, StorageAnswer, StorageRequest, StoreError, app_data_folders_holding,
};
use notebook_store_sqlite::start_storage_thread;

use crate::recipe::Recipe;

const GENERATED_LIBRARIES_FOLDER_VARIABLE: &str = "NOTEBOOK_GENERATED_LIBRARIES_FOLDER";

/// Why a generated library could not be made.
#[derive(Debug)]
pub enum GeneratedLibraryError {
    /// The path is inside an app's data folder, such as `com.maoniva.notebook`, by its name or through a link.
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
/// Returns an error when `path` is inside an app's data folder, by its name or through a link, when the file cannot be written, or when storage
/// refuses the library.
pub fn make_generated_library(recipe: &Recipe, path: &Path) -> Result<(), GeneratedLibraryError> {
    make_library_file(recipe.content(), path)
}

/// The library file of `recipe` made once for a whole run of `drive`, in the folder `NOTEBOOK_GENERATED_LIBRARIES_FOLDER`
/// names, so that each script copies it rather than making it again; `None` when the variable names no folder.
#[must_use]
pub fn library_made_once_for_the_run(recipe: &Recipe) -> Option<PathBuf> {
    std::env::var_os(GENERATED_LIBRARIES_FOLDER_VARIABLE)
        .map(|folder| PathBuf::from(folder).join(format!("{}.sqlite", recipe.name)))
}

/// Copies the library file at `file_to_copy` to `path`, replacing any file there.
///
/// # Errors
///
/// As [`make_generated_library`], and when `file_to_copy` lies in an app's data folder or cannot be read.
pub fn copy_library_file(file_to_copy: &Path, path: &Path) -> Result<(), GeneratedLibraryError> {
    for library_file in [file_to_copy, path] {
        let library_file = std::path::absolute(library_file)?;
        if !app_data_folders_holding(&library_file).is_empty() {
            return Err(GeneratedLibraryError::InAppDataFolder(library_file));
        }
    }
    remove_library_file_and_sqlite_files(path)?;
    std::fs::copy(file_to_copy, path).map_err(|error| {
        io::Error::new(error.kind(), format!("{}: {error}", file_to_copy.display()))
    })?;
    Ok(())
}

/// Writes `content` to a library file at `path`, replacing any file there, as [`make_generated_library`] does.
///
/// # Errors
///
/// As [`make_generated_library`].
pub fn make_library_file(content: Save, path: &Path) -> Result<(), GeneratedLibraryError> {
    let path = std::path::absolute(path)?;
    let refuse_in_app_data_folder = || {
        if app_data_folders_holding(&path).is_empty() {
            Ok(())
        } else {
            Err(GeneratedLibraryError::InAppDataFolder(path.clone()))
        }
    };
    refuse_in_app_data_folder()?;
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    refuse_in_app_data_folder()?;
    let partial_path = with_suffix(&path, ".partial");
    remove_library_file_and_sqlite_files(&partial_path)?;
    write_library_file(content, &partial_path)?;
    remove_library_file_and_sqlite_files(&path)?;
    std::fs::rename(&partial_path, &path)?;
    Ok(())
}

/// Refuses a library file in a protected data folder, such as `com.avinoam.notebook`, by its path or through a link,
/// before a measuring program opens or writes it.
///
/// # Errors
///
/// Says which protected data folder the file lies in.
pub fn refuse_protected_data_folder(library_file: &Path) -> Result<(), String> {
    app_data_folders_holding(library_file)
        .first()
        .map_or(Ok(()), |folder| {
            Err(format!(
                "{} lies in {folder}, a protected data folder, where no measuring program reads or writes",
                library_file.display()
            ))
        })
}

pub fn write_library_file(content: Save, path: &Path) -> Result<(), GeneratedLibraryError> {
    let storage = start_storage_thread()?;
    let requests = [
        StorageRequest::Open(path.to_path_buf()),
        StorageRequest::Save(Box::new(content)),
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

fn remove_library_file_and_sqlite_files(path: &Path) -> io::Result<()> {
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
