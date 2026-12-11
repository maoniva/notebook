use geometry::{Rect, Size};
use notebook_model::NoteId;

use crate::headers::{HeaderNote, InfoSidebarLook, ShownHeader, shown_headers};

/// The info sidebar's headers as they show at a moment, as the app keeps them.
///
/// The app places a note's actions from them, while the sidebar's views draw, describe and take the presses and keys
/// of the same headers.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InfoSidebar {
    headers: Vec<ShownHeader>,
    clip: Rect,
    note_actions_size: Size,
}

impl InfoSidebar {
    /// The headers of `notes` as `look` lays them out.
    #[must_use]
    pub fn new(notes: &[HeaderNote], look: &InfoSidebarLook) -> Self {
        Self {
            headers: shown_headers(notes, look),
            clip: look.clip(),
            note_actions_size: look.note_actions_size(),
        }
    }

    /// Where the Note Actions button of `note`'s header shows, while its header does.
    #[must_use]
    pub fn note_actions_button(&self, note: NoteId) -> Option<Rect> {
        let header = self.headers.iter().find(|header| header.note == note)?;
        header
            .note_actions_rect(self.note_actions_size)
            .overlap(self.clip)
    }
}
