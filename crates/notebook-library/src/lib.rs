//! The open library in memory: the loaded blocks, and the reads that load more.
//!
//! [`OpenLibrary`] holds one run of loaded blocks, next to each other in notebook order, and asks the storage
//! thread for more at either end, or for blocks of a note far away to load in their place. It sends requests without waiting, and waits for their replies only when its
//! caller asks it to.

mod open_library;

pub use open_library::{LibraryError, NoteEnds, OpenLibrary, OpenNotebook};
