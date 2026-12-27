use notebook_merge::{
    NamedNotebook, NoteFields, NotebookFields, merge_ignored_words, merge_synced_settings,
};
use notebook_store::{Content, NoteToPut, NotebookToPut, SyncedNotebook};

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

/// The server's copy `remote` of a notebook, whose synced settings are merged with those of `local`, this device's.
pub fn notebook_with_settings_merged(
    local: &SyncedNotebook,
    remote: &SyncedNotebook,
) -> SyncedNotebook {
    SyncedNotebook {
        notebook: remote.notebook.clone(),
        settings: merge_synced_settings(&local.settings, &remote.settings),
    }
}

/// The server's copy `remote`, whose synced settings or ignored words, if it holds any, are merged with those of
/// `local`, this device's.
pub fn with_library_values_merged(local: &Content, remote: &Content) -> Content {
    match (local, remote) {
        (Content::Notebook(local), Content::Notebook(remote)) => {
            Content::Notebook(notebook_with_settings_merged(local, remote))
        }
        (Content::LibrarySettings(local), Content::LibrarySettings(remote)) => {
            Content::LibrarySettings(merge_synced_settings(local, remote))
        }
        (Content::IgnoredWords(local), Content::IgnoredWords(remote)) => {
            Content::IgnoredWords(merge_ignored_words(local, remote))
        }
        _ => remote.clone(),
    }
}
