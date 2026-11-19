//! The open library in memory: loaded blocks, unsaved edits, and when to save.
//!
//! [`OpenLibrary`] holds one run of loaded blocks, next to each other in notebook order, and asks the storage
//! thread for more at either end. It sends requests without waiting, and waits for their replies only when its
//! caller asks it to.

mod open_library;

pub use open_library::{LibraryError, OpenLibrary, OpenNotebook};
