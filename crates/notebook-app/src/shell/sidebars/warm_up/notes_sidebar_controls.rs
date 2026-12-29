use drawing::DisplayList;
use geometry::{Point, Rect};
use host_contract::HostState;
use notebook_notes_sidebar::{NotebookSwitcher, NotesSidebarControls, SwitcherPlace};

use super::SAMPLE_PREVIEWS;
use crate::shell::NotebookShell;

const HALF_GROWN: f32 = 0.5;

impl NotebookShell {
    pub(super) fn draw_search_button_half_grown(
        &mut self,
        state: &HostState,
        display_list: &mut DisplayList,
    ) {
        let whole_pane = Rect::new(Point::new(0.0, 0.0), state.area.size);
        let content = (self.sidebars.controls).map_or(whole_pane, |controls| controls.content);
        let Some(controls_at_rest) = self.notes_sidebar_controls_over(content, self.frame_time)
        else {
            return;
        };
        let controls = NotesSidebarControls {
            search_grown: HALF_GROWN,
            ..controls_at_rest
        };
        let mut switcher = NotebookSwitcher::new(controls.theme);
        let place = SwitcherPlace {
            rect: controls.notebook_switcher(),
            width_at_rest: controls.notebook_switcher_at_rest().size.width,
            search_mode: controls.search_mode,
            name: SAMPLE_PREVIEWS[0],
        };
        switcher.place(place, &mut self.fonts);
        controls.draw_still(&switcher.look(false), display_list);
    }
}
