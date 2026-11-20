use std::path::PathBuf;
use std::process::ExitCode;

use crate::{
    GeneratedLibraryError, Recipe, make_generated_library, make_library_file, note_of_lines,
};

/// Runs `generate-library` with `arguments`, those after the program's own name, as its program's documentation
/// says, and gives the exit code: 2 for arguments it does not take.
#[must_use]
pub fn generate_library(arguments: &[String]) -> ExitCode {
    if let [text_flag, text, path_flag, path] = arguments
        && text_flag == "--text"
        && path_flag == "--path"
    {
        return library_of_text(text, path);
    }
    let (recipe, path, if_missing) = match arguments {
        [name] => (Recipe::named(name), None, false),
        [name, flag] if flag == "--if-missing" => (Recipe::named(name), None, true),
        [name, flag, path] if flag == "--path" => {
            (Recipe::named(name), Some(PathBuf::from(path)), false)
        }
        _ => (None, None, false),
    };
    let Some(recipe) = recipe else {
        let names: Vec<&str> = Recipe::ALL.iter().map(|recipe| recipe.name).collect();
        eprintln!(
            "usage: generate-library <{}> [--path <file> | --if-missing] | --text <text-file> --path <file>",
            names.join("|")
        );
        return ExitCode::from(2);
    };
    let path = path.unwrap_or_else(|| recipe.default_path());
    finish(&path, made_or_kept(&recipe, &path, if_missing))
}

fn made_or_kept(
    recipe: &Recipe,
    path: &std::path::Path,
    if_missing: bool,
) -> Result<(), GeneratedLibraryError> {
    if if_missing && path.exists() {
        Ok(())
    } else {
        make_generated_library(recipe, path)
    }
}

fn library_of_text(text: &str, path: &str) -> ExitCode {
    let path = PathBuf::from(path);
    match std::fs::read_to_string(text) {
        Ok(text) => finish(&path, make_library_file(note_of_lines(&text), &path)),
        Err(error) => {
            eprintln!("generate-library: {text}: {error}");
            ExitCode::FAILURE
        }
    }
}

fn finish(path: &std::path::Path, made: Result<(), GeneratedLibraryError>) -> ExitCode {
    match made {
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
