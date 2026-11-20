//! Makes a generated library from a recipe: `generate-library <recipe> [--path <file> | --if-missing]`, and prints
//! its path. `generate-library --text <text-file> --path <file>` makes one of a single note instead, with a body block
//! for each line of the text file.
//!
//! The library goes to the recipe's default path under `/var/tmp/notebook-rust/` unless `--path` names another.
//! With `--if-missing`, a library already at the default path is kept, so a task that needs one runs this to learn
//! where it is.

use std::process::ExitCode;

use notebook_test_support::generate_library;

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    generate_library(&arguments)
}
