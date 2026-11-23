use notebook_model::{BlockId, Id, NoteId, NotebookId};
use notebook_store::ContentId;

const UUID_LENGTH: usize = 36;
const HYPHEN_PLACES: [usize; 4] = [8, 13, 18, 23];

/// The kind the server is told for the record of `content`: `notebook`, `note` or `block`.
#[must_use]
pub const fn record_kind(content: ContentId) -> &'static str {
    match content {
        ContentId::Notebook(_) => "notebook",
        ContentId::Note(_) => "note",
        ContentId::Block(_) => "block",
    }
}

/// The name of the record of `content`: its kind, a dot, and its id as a UUID in lowercase, such as
/// `block.0190a4b2-6c00-7000-8000-000000000001`.
#[must_use]
pub fn record_name(content: ContentId) -> String {
    let id = match content {
        ContentId::Notebook(notebook) => notebook.id(),
        ContentId::Note(note) => note.id(),
        ContentId::Block(block) => block.id(),
    };
    format!("{}.{id}", record_kind(content))
}

/// What the record named `name` is the record of, or `None` for a name this client never makes.
#[must_use]
pub fn content_of_record_name(name: &str) -> Option<ContentId> {
    let (kind, uuid) = name.split_once('.')?;
    let id = id_of_uuid(uuid)?;
    match kind {
        "notebook" => Some(ContentId::Notebook(NotebookId::new(id))),
        "note" => Some(ContentId::Note(NoteId::new(id))),
        "block" => Some(ContentId::Block(BlockId::new(id))),
        _ => None,
    }
}

fn id_of_uuid(uuid: &str) -> Option<Id> {
    let characters = uuid.as_bytes();
    if characters.len() != UUID_LENGTH {
        return None;
    }
    let mut digits = Vec::with_capacity(32);
    for (place, &character) in characters.iter().enumerate() {
        match (HYPHEN_PLACES.contains(&place), character) {
            (true, b'-') => {}
            (false, b'0'..=b'9') => digits.push(character - b'0'),
            (false, b'a'..=b'f') => digits.push(character - b'a' + 10),
            _ => return None,
        }
    }
    let mut bytes = [0; 16];
    for (byte, [high, low]) in bytes.iter_mut().zip(digits.as_chunks::<2>().0) {
        *byte = (high << 4) | low;
    }
    Some(Id::from_bytes(bytes))
}
