//! The open library in memory: the loaded blocks, the reads that load more, and the one place a patch is applied.
//!
//! [`OpenLibrary`] holds one run of loaded blocks, next to each other in notebook order, and asks the storage
//! thread for more at either end, or for blocks of a note far away to load in their place. It sends requests
//! without waiting, and waits for their replies only when its caller asks it to. [`OpenLibrary::apply`] applies a
//! planned patch to the loaded blocks and to the notes' summaries, through [`apply_patch`], the one place a patch is
//! applied (ADR 0003).

mod open_library;
mod patches;

pub use open_library::{LibraryError, OpenLibrary, OpenNotebook};
pub use patches::apply_patch;
