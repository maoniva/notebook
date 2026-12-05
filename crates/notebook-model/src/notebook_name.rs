/// The name the app gives the first notebook of a library that holds none.
pub const FIRST_NOTEBOOK_NAME: &str = "Notebook";

/// Why a name typed for a notebook is not allowed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotebookNameProblem {
    /// It is empty, or only whitespace.
    Empty,
    /// Another notebook has it, without regard to case: the name as that notebook has it.
    Taken(String),
}

/// The name a notebook gets from `typed`, without the whitespace around it, or why it is not allowed beside the names
/// of `others`, the library's other notebooks.
///
/// Names are unique without regard to case, by the comparison the library file's index makes
/// ([`same_notebook_name`]). Nothing else about a name is refused: a notebook is not a folder, so a leading dot, a
/// slash or a colon harm nothing.
///
/// # Errors
///
/// Returns the problem when the name is empty or another notebook has it.
pub fn notebook_name<'a>(
    typed: &str,
    others: impl IntoIterator<Item = &'a str>,
) -> Result<String, NotebookNameProblem> {
    let name = typed.trim();
    if name.is_empty() {
        return Err(NotebookNameProblem::Empty);
    }
    if let Some(taken) = others
        .into_iter()
        .find(|other| same_notebook_name(name, other))
    {
        return Err(NotebookNameProblem::Taken(taken.to_owned()));
    }
    Ok(name.to_owned())
}

/// Whether two notebook names are the same name: their keys ([`notebook_name_key`]) are equal.
#[must_use]
pub fn same_notebook_name(first: &str, second: &str) -> bool {
    notebook_name_key(first) == notebook_name_key(second)
}

/// The key notebook names are compared and sorted by: the name with the letters A to Z taken as their lower case, as
/// SQLite's `NOCASE` compares them. Every other character stays as it is.
#[must_use]
pub fn notebook_name_key(name: &str) -> String {
    name.to_ascii_lowercase()
}
