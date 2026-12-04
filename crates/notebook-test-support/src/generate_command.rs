use std::path::PathBuf;
use std::process::ExitCode;

use notebook_app::program_words_or_usage;

use crate::{
    GeneratedLibraryError, Recipe, make_generated_library, make_library_file, notes_of_lines,
};

const OPTIONS: [&str; 3] = ["--path", "--if-missing", "--text"];

fn usage() -> String {
    let names: Vec<&str> = Recipe::ALL.iter().map(|recipe| recipe.name).collect();
    format!(
        "usage: generate-library <{}> [--path <file> | --if-missing] | --text <text-file>... --path <file>",
        names.join("|")
    )
}

/// Runs `generate-library` with `arguments`, those after the program's own name, as its program's documentation
/// says, and gives the exit code: 2 for arguments it does not take.
#[must_use]
pub fn generate_library(arguments: &[String]) -> ExitCode {
    if let Err(code) = program_words_or_usage(arguments.to_vec(), &OPTIONS, &usage()) {
        return code;
    }
    if let Some((texts, path)) = texts_and_path(arguments) {
        return library_of_texts(&texts, path);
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
        eprintln!("{}", usage());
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

fn texts_and_path(arguments: &[String]) -> Option<(Vec<&String>, &String)> {
    let [texts @ .., path_flag, path] = arguments else {
        return None;
    };
    let texts: Vec<&String> = texts
        .chunks(2)
        .map(|pair| match pair {
            [flag, text] if flag == "--text" => Some(text),
            _ => None,
        })
        .collect::<Option<_>>()?;
    (path_flag == "--path" && !texts.is_empty()).then_some((texts, path))
}

fn library_of_texts(texts: &[&String], path: &str) -> ExitCode {
    let path = PathBuf::from(path);
    let mut read = Vec::new();
    for text in texts {
        match std::fs::read_to_string(text) {
            Ok(contents) => read.push(contents),
            Err(error) => {
                eprintln!("generate-library: {text}: {error}");
                return ExitCode::FAILURE;
            }
        }
    }
    let read: Vec<&str> = read.iter().map(String::as_str).collect();
    finish(&path, make_library_file(notes_of_lines(&read), &path))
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
