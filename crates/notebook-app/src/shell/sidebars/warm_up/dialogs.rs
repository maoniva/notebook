use host_contract::HostTime;
use interface_kit::DialogContent;
use notebook_notes_sidebar::{NoteDialogAsks, NotesSidebarDialog};

use super::{SAMPLE_PREVIEWS, sample_notes};
use crate::shell::NotebookShell;

impl NotebookShell {
    /// What the dialog of a warm-up's view shows, which lies over the whole app, or `None` in every other view and
    /// outside a warm-up.
    #[must_use]
    pub const fn warm_up_dialog(&self) -> Option<&DialogContent> {
        self.sidebars.warm_up_dialog.as_ref()
    }

    pub(super) fn open_note_dialog_for_warm_up(&mut self, time: HostTime) {
        let asks = NoteDialogAsks::Delete {
            note: sample_notes(self.wall_time(time))[0].id,
            preview: Some(SAMPLE_PREVIEWS[0].to_owned()),
        };
        self.sidebars.warm_up_dialog = Some(NotesSidebarDialog::note(asks).content);
    }
}
