use std::error::Error;
use std::fmt;

use crate::library_file::OLDEST_UPGRADABLE_VERSION;
use crate::{ContentId, DatabaseError, LIBRARY_FILE_VERSION};

/// Why storage could not do what it was asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StoreError {
    /// The file is a database, but not a Notebook library.
    NotALibrary,
    /// The file is a Notebook library of a version newer than this app reads.
    NewerVersion {
        /// The version number in the file.
        file_version: i64,
    },
    /// The file is a Notebook library of a version older than every upgrade step.
    TooOldToUpgrade {
        /// The version number in the file.
        file_version: i64,
    },
    /// The file holds a file part of a version newer than this app knows.
    NewerFilePart {
        /// The part's name.
        name: String,
        /// The part's version number in the file.
        part_version: i64,
        /// The newest version of the part this app knows.
        known_version: i64,
    },
    /// A file opened only to read is a Notebook library of an older version, which would need an upgrade.
    OlderVersionToRead {
        /// The version number in the file.
        file_version: i64,
    },
    /// A file opened only to read holds a file part of an older version, which would need its steps run.
    OlderFilePartToRead {
        /// The part's name.
        name: String,
        /// The part's version number in the file.
        part_version: i64,
        /// The version of the part this app knows.
        known_version: i64,
    },
    /// The database failed, with its own message.
    Database(DatabaseError),
    /// A row breaks a rule that `notebook-model` enforces, so it cannot be read.
    BadRow(String),
    /// A request came before a library file was opened.
    NotOpen,
    /// A request named a block that is not in the library.
    UnknownBlock,
    /// A request named a note that is not in the library.
    UnknownNote,
    /// A request named a notebook that is not in the library.
    UnknownNotebook,
    /// A remote change's item is to be written only with the item after it, and is its last.
    UnpairedRemoteItem(ContentId),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotALibrary => f.write_str("the file is not a Notebook library"),
            Self::NewerVersion { file_version } => write!(
                f,
                "the library file is version {file_version}, newer than version {LIBRARY_FILE_VERSION}, the newest this app reads"
            ),
            Self::TooOldToUpgrade { file_version } => write!(
                f,
                "the library file is version {file_version}, and this app upgrades only from version {OLDEST_UPGRADABLE_VERSION}"
            ),
            Self::NewerFilePart {
                name,
                part_version,
                known_version,
            } => write!(
                f,
                "the library file holds the part {name} at version {part_version}, newer than version \
                 {known_version}, the newest this app reads"
            ),
            Self::OlderVersionToRead { file_version } => write!(
                f,
                "the library file is version {file_version}, older than version {LIBRARY_FILE_VERSION}, and a file \
                 opened only to read is not upgraded"
            ),
            Self::OlderFilePartToRead {
                name,
                part_version,
                known_version,
            } => write!(
                f,
                "the library file holds the part {name} at version {part_version}, older than version \
                 {known_version}, and a file opened only to read is not brought up to it"
            ),
            Self::Database(error) => error.fmt(f),
            Self::BadRow(reason) => write!(f, "a row of the library file cannot be read: {reason}"),
            Self::NotOpen => f.write_str("no library file is open"),
            Self::UnknownBlock => f.write_str("the block is not in the library"),
            Self::UnknownNote => f.write_str("the note is not in the library"),
            Self::UnknownNotebook => f.write_str("the notebook is not in the library"),
            Self::UnpairedRemoteItem(id) => write!(
                f,
                "the remote change's item {id:?} is to be written with the item after it, and none comes after it"
            ),
        }
    }
}

impl Error for StoreError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Database(error) => Some(error),
            _ => None,
        }
    }
}

impl From<DatabaseError> for StoreError {
    fn from(error: DatabaseError) -> Self {
        Self::Database(error)
    }
}
