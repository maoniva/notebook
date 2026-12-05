use notebook_model::{NotebookId, Time};

use crate::plain_fields::merge_plain;

/// A note's synced fields, without its blocks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoteFields {
    /// The notebook it is in.
    pub notebook: NotebookId,
    /// When a person began it.
    pub created: Time,
    /// When a person last changed it, on any device.
    pub modified: Time,
    /// The day a person says it was written, as days since the Unix epoch.
    pub written: Option<i32>,
    /// When it was moved to Recently Deleted, or `None` for a note in its notebook.
    pub deleted: Option<Time>,
}

/// Merges `local`, this device's copy of a note, and `remote`, the server's, three ways against `base`.
///
/// The notebook, created and written are plain fields. Modified is the later of the two copies. The deleted state is
/// a plain field, except that the note is not deleted when one side moved it to Recently Deleted and the other
/// edited it in its notebook or restored it.
#[must_use]
pub fn merge_note(
    base: Option<&NoteFields>,
    local: &NoteFields,
    remote: &NoteFields,
) -> NoteFields {
    NoteFields {
        notebook: merge_plain(
            base.map(|base| &base.notebook),
            &local.notebook,
            &remote.notebook,
        ),
        created: merge_plain(
            base.map(|base| &base.created),
            &local.created,
            &remote.created,
        ),
        modified: local.modified.max(remote.modified),
        written: merge_plain(
            base.map(|base| &base.written),
            &local.written,
            &remote.written,
        ),
        deleted: merge_deleted(base, local, remote),
    }
}

/// Whether `side`, one side's copy of a note, moved it to Recently Deleted since `base`: it is deleted, and was not
/// deleted at that time in the base.
#[must_use]
pub fn moved_to_recently_deleted(base: &NoteFields, side: &NoteFields) -> bool {
    side.deleted.is_some() && side.deleted != base.deleted
}

fn merge_deleted(
    base: Option<&NoteFields>,
    local: &NoteFields,
    remote: &NoteFields,
) -> Option<Time> {
    let plain = merge_plain(
        base.map(|base| &base.deleted),
        &local.deleted,
        &remote.deleted,
    );
    let Some(base) = base else {
        return plain;
    };
    let moved_to_deleted = |side: &NoteFields| moved_to_recently_deleted(base, side);
    let restored = |side: &NoteFields| side.deleted.is_none() && base.deleted.is_some();
    let edited_in_its_notebook = |side: &NoteFields| {
        side.deleted.is_none() && base.deleted.is_none() && side.modified != base.modified
    };
    let kept_by = |side: &NoteFields| restored(side) || edited_in_its_notebook(side);
    if (moved_to_deleted(local) && kept_by(remote)) || (moved_to_deleted(remote) && kept_by(local))
    {
        None
    } else {
        plain
    }
}
