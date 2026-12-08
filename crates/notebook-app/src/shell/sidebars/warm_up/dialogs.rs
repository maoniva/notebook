use drawing::DisplayList;
use geometry::{Point, Rect, Size};
use host_contract::{HostState, HostTime};
use interface_kit::{Dialog, DialogContent};
use notebook_info_sidebar::{NoteActionsOpening, NoteActionsOverlay, NoteActionsShows, NoteDates};
use notebook_notes_sidebar::{NoteDialogAsks, NotesSidebarDialog};

use super::{SAMPLE_PREVIEWS, WHOLE_SLIDE, sample_notes};
use crate::shell::NotebookShell;
use crate::shell::toolbar::theme_for;

impl NotebookShell {
    pub(super) fn draw_note_dialog(
        &mut self,
        state: HostState,
        time: HostTime,
        display_list: &mut DisplayList,
    ) {
        let asks = NoteDialogAsks::Delete {
            note: sample_notes(self.wall_time(time))[0].id,
            preview: Some(SAMPLE_PREVIEWS[0].to_owned()),
        };
        let content = NotesSidebarDialog::note(asks).content;
        self.draw_dialog(content, state, time, display_list);
    }

    pub(super) fn draw_written_date_dialog(
        &mut self,
        state: HostState,
        time: HostTime,
        display_list: &mut DisplayList,
    ) {
        let now = self.wall_time(time);
        let note = &sample_notes(now)[0];
        let opening = NoteActionsOpening {
            note: note.id,
            from: Rect::new(Point::new(0.0, 0.0), Size::new(0.0, 0.0)),
            by_key: false,
            now,
        };
        let dates = NoteDates {
            created: note.created,
            modified: note.modified,
            written: note.written,
        };
        if let NoteActionsShows::Dialog(content) =
            NoteActionsOverlay::written_date_dialog(opening, dates).shows
        {
            self.draw_dialog(content, state, time, display_list);
        }
    }

    fn draw_dialog(
        &mut self,
        content: DialogContent,
        state: HostState,
        time: HostTime,
        display_list: &mut DisplayList,
    ) {
        let theme = theme_for(state).for_pointer(state.abilities.primary_pointer);
        let mut dialog = Dialog::show(content, theme, HostTime(time.0.saturating_sub(WHOLE_SLIDE)));
        let area = Rect::new(Point::new(0.0, 0.0), state.area.size);
        dialog.place(area, area, &mut self.fonts);
        dialog.draw(time, display_list);
    }
}
