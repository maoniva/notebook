use notebook_model::IgnoredWords;

/// The words ignored of the library after a merge: every word either side holds, so that words ignored on two devices
/// are both kept.
///
/// No side takes a word back, so the merge needs no base and is the same whichever side is which.
#[must_use]
pub fn merge_ignored_words(local: &IgnoredWords, remote: &IgnoredWords) -> IgnoredWords {
    local
        .iter()
        .chain(remote.iter())
        .map(str::to_owned)
        .collect()
}
