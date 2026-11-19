//! Generated libraries, and the programs that make one and time reading it.
//!
//! A generated library is made from a [`Recipe`]: [`Recipe::content`] gives everything it holds as one storage
//! save, and [`make_generated_library`] writes that into a library file. The same recipe always gives the same file.
//! The `generate-library` program does the same from the command line.

mod content;
mod generated_library;
mod random;
mod recipe;
mod text;

pub use generated_library::{GeneratedLibraryError, make_generated_library};
pub use recipe::{LongNote, Recipe};
