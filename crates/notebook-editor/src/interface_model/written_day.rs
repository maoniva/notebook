use notebook_model::NoteId;

use super::applying::Applying;
use super::{ContentChange, LoadedNotebook};

pub fn set(
    note: NoteId,
    day: Option<i32>,
    applying: &mut Applying<'_, impl LoadedNotebook>,
) -> bool {
    applying.change(ContentChange::SetWrittenDay { note, day });
    true
}
