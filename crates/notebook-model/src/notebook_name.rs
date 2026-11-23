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

/// Whether two notebook names are the same name: equal once the letters A to Z are taken as their lower case, as
/// SQLite's `NOCASE` compares them. Every other character equals only itself.
#[must_use]
pub const fn same_notebook_name(first: &str, second: &str) -> bool {
    first.eq_ignore_ascii_case(second)
}
