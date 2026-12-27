use notebook_model::{BlockId, Id, NoteId, NotebookId};
use notebook_store::ContentId;

/// The kind the server is told for the record of `content`: `notebook`, `note`, `block`, `settings` or
/// `ignoredwords`.
#[must_use]
pub const fn record_kind(content: ContentId) -> &'static str {
    match content {
        ContentId::Notebook(_) => "notebook",
        ContentId::Note(_) => "note",
        ContentId::Block(_) => "block",
        ContentId::LibrarySettings => "settings",
        ContentId::IgnoredWords => "ignoredwords",
    }
}

/// The name of the record of `content`: its kind, a dot, and its id as a UUID in lowercase, such as
/// `block.0190a4b2-6c00-7000-8000-000000000001`.
///
/// The library's settings have the same name in every library, and so do its ignored words.
#[must_use]
pub fn record_name(content: ContentId) -> String {
    format!("{}.{}", record_kind(content), content.id())
}

/// What the record named `name` is the record of, or `None` for a name this client never makes.
#[must_use]
pub fn content_of_record_name(name: &str) -> Option<ContentId> {
    let (kind, uuid) = name.split_once('.')?;
    let id: Id = uuid.parse().ok()?;
    match kind {
        "notebook" => Some(ContentId::Notebook(NotebookId::new(id))),
        "note" => Some(ContentId::Note(NoteId::new(id))),
        "block" => Some(ContentId::Block(BlockId::new(id))),
        "settings" => Some(ContentId::LibrarySettings).filter(|settings| settings.id() == id),
        "ignoredwords" => Some(ContentId::IgnoredWords).filter(|words| words.id() == id),
        _ => None,
    }
}
