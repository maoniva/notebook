use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;

use notebook_library::LibraryFileRefused;

const OPTION_START: &str = "--";
const WRONG_ARGUMENTS: u8 = 2;

/// A word given to a program that starts with `--` and is none of the options the program takes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnknownOption(pub String);

impl std::fmt::Display for UnknownOption {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "unknown option {}", self.0)
    }
}

impl std::error::Error for UnknownOption {}

/// The words given to a program after its own name, in order, when each that starts with `--` is one of `options`,
/// so that a word such as `--help` is never taken for a file.
///
/// # Errors
///
/// Refuses the first word that starts with `--` and is none of `options`.
pub fn program_words(
    words: impl IntoIterator<Item = String>,
    options: &[&str],
) -> Result<Vec<String>, UnknownOption> {
    let words: Vec<String> = words.into_iter().collect();
    let unknown = words
        .iter()
        .find(|word| word.starts_with(OPTION_START) && !options.contains(&word.as_str()))
        .cloned();
    unknown.map_or(Ok(words), |unknown| Err(UnknownOption(unknown)))
}

/// The words as [`program_words`] gives them, for a program's `main`.
///
/// # Errors
///
/// For an unknown option, writes it and `usage` to standard error and gives the exit code 2, which a program
/// returns for wrong arguments.
pub fn program_words_or_usage(
    words: impl IntoIterator<Item = String>,
    options: &[&str],
    usage: &str,
) -> Result<Vec<String>, ExitCode> {
    program_words(words, options).map_err(|unknown| {
        eprintln!("{unknown}; {usage}");
        ExitCode::from(WRONG_ARGUMENTS)
    })
}

/// The library file named by a program's `arguments`, which start with the program itself as it was run, the way
/// `std::env::args_os` gives them: none, or the one argument after the program.
///
/// # Errors
///
/// Refuses arguments that name more than one library file, or that hold a word starting `--`.
pub fn named_library_file(
    arguments: impl IntoIterator<Item = OsString>,
) -> Result<Option<PathBuf>, LibraryFileRefused> {
    let mut arguments = arguments.into_iter();
    let program = arguments.next().map(PathBuf::from).unwrap_or_default();
    let program = program
        .file_name()
        .unwrap_or(program.as_os_str())
        .to_string_lossy()
        .into_owned();
    let named: Vec<OsString> = arguments.collect();
    if let Err(UnknownOption(option)) = program_words(
        named.iter().map(|word| word.to_string_lossy().into_owned()),
        &[],
    ) {
        return Err(LibraryFileRefused::UnknownOption { program, option });
    }
    let mut named = named.into_iter();
    let first = named.next().map(PathBuf::from);
    if named.next().is_some() {
        return Err(LibraryFileRefused::MoreThanOneNamed { program });
    }
    Ok(first)
}
