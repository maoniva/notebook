use notebook_merge::{NamedNotebook, NoteFields, NotebookFields};
use notebook_model::{BlockId, Time};
use notebook_store::{NoteToPut, NotebookToPut};

pub fn named_notebook(notebook: &NotebookToPut) -> NamedNotebook {
    NamedNotebook {
        id: notebook.id,
        name: notebook.name.clone(),
        created: notebook.created,
    }
}

pub fn notebook_fields(notebook: &NotebookToPut) -> NotebookFields {
    NotebookFields {
        name: notebook.name.clone(),
        created: notebook.created,
    }
}

pub const fn note_fields(note: &NoteToPut) -> NoteFields {
    NoteFields {
        notebook: note.notebook,
        created: note.created,
        modified: note.modified,
        written: note.written,
        deleted: note.deleted,
    }
}

pub const fn note_to_put(remote: &NoteToPut, merged: &NoteFields) -> NoteToPut {
    NoteToPut {
        id: remote.id,
        notebook: merged.notebook,
        created: merged.created,
        modified: merged.modified,
        written: merged.written,
        deleted: merged.deleted,
    }
}

pub fn time_of(id: BlockId) -> Time {
    let bytes = id.id().to_bytes();
    let mut millis = [0; 8];
    millis[2..].copy_from_slice(&bytes[..6]);
    Time::from_unix_millis(i64::from_be_bytes(millis))
}
