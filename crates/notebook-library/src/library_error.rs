use std::error::Error;
use std::fmt;

use notebook_store::StoreError;

/// Why the open library stopped reading.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LibraryError {
    /// Storage refused a request.
    Store(StoreError),
    /// The storage thread ended.
    StorageEnded,
}

impl fmt::Display for LibraryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Store(error) => write!(f, "storage refused a request: {error}"),
            Self::StorageEnded => f.write_str("the storage thread ended"),
        }
    }
}

impl Error for LibraryError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Store(error) => Some(error),
            Self::StorageEnded => None,
        }
    }
}
