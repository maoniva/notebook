use std::process::ExitCode;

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
    match words
        .iter()
        .find(|word| word.starts_with(OPTION_START) && !options.contains(&word.as_str()))
    {
        Some(unknown) => Err(UnknownOption(unknown.clone())),
        None => Ok(words),
    }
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
