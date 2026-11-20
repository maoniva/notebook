//! Generated libraries, the programs that make one, place its viewport anchor and time reading and saving it, and
//! the script runner.
//!
//! A generated library is made from a [`Recipe`]: [`Recipe::content`] gives everything it holds as one storage
//! save, and [`make_generated_library`] writes that into a library file. The same recipe always gives the same file.
//! The `generate-library` program does the same from the command line.
//!
//! A script is a text file of input and expectations run against `notebook-app` on the test host, in the format
//! `docs/design/scripts.md` gives. [`run_script_file`] runs one, and its failure names the file, the line and what
//! differed. The crate's test program runs every script in its `scripts` folder. [`run_script_file_on`] runs one on
//! another [`ScriptHost`], such as a real host's window that the `notebook-script-driver` program drives.

mod content;
mod generated_library;
mod random;
mod recipe;
mod saving_times;
mod script;
mod text;

pub use content::note_of_lines;
pub use generated_library::{GeneratedLibraryError, make_generated_library, make_library_file};
pub use recipe::{LongNote, Recipe};
pub use saving_times::time_saves;
pub use script::{
    InputMethodInput, OpenScriptHost, ScriptFailure, ScriptHost, assert_script_file_passes,
    run_script, run_script_file, run_script_file_on, run_script_on, save_viewport_anchor,
    start_storage_that_answers_at_once,
};
