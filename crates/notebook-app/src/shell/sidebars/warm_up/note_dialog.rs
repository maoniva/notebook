use drawing::DisplayList;
use geometry::{Point, Rect};
use host_contract::{HostState, HostTime};
use interface_kit::Dialog;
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
        let theme = theme_for(state).for_pointer(state.abilities.primary_pointer);
        let asks = NoteDialogAsks::Delete {
            note: sample_notes(self.wall_time(time))[0].id,
            preview: Some(SAMPLE_PREVIEWS[0].to_owned()),
        };
        let content = NotesSidebarDialog::note(asks).content;
        let mut dialog = Dialog::show(content, theme, HostTime(time.0.saturating_sub(WHOLE_SLIDE)));
        let area = Rect::new(Point::new(0.0, 0.0), state.area.size);
        dialog.place(area, area, &mut self.fonts);
        dialog.draw(time, display_list);
    }
}
