//! Makes a generated library from a recipe: `generate-library <recipe> [--path <file>]`.
//!
//! The library goes to the recipe's default path under `/var/tmp/notebook-rust/` unless `--path` names another.

use std::path::PathBuf;
use std::process::ExitCode;

use notebook_test_support::{Recipe, make_generated_library};

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let (recipe, path) = match arguments.as_slice() {
        [name] => (Recipe::named(name), None),
        [name, flag, path] if flag == "--path" => (Recipe::named(name), Some(PathBuf::from(path))),
        _ => (None, None),
    };
    let Some(recipe) = recipe else {
        let names: Vec<&str> = Recipe::ALL.iter().map(|recipe| recipe.name).collect();
        eprintln!(
            "usage: generate-library <{}> [--path <file>]",
            names.join("|")
        );
        return ExitCode::from(2);
    };
    let path = path.unwrap_or_else(|| recipe.default_path());
    match make_generated_library(&recipe, &path) {
        Ok(()) => {
            println!("{}", path.display());
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("generate-library: {error}");
            ExitCode::FAILURE
        }
    }
}
