/// How many characters of its text a note preview keeps, as `docs/design/storage.md` cuts it.
pub const NOTE_PREVIEW_CHARACTERS: usize = 60;

/// The note preview of a note whose block texts are `texts`, in order: the first that is not blank, without the
/// whitespace at its ends, cut at [`NOTE_PREVIEW_CHARACTERS`] characters, or `None` for a blank note.
///
/// It is the rule the library file's triggers keep `notes.preview` by.
#[must_use]
pub fn note_preview<'a>(texts: impl IntoIterator<Item = &'a str>) -> Option<String> {
    texts
        .into_iter()
        .map(str::trim)
        .find(|text| !text.is_empty())
        .map(|text| text.chars().take(NOTE_PREVIEW_CHARACTERS).collect())
}
