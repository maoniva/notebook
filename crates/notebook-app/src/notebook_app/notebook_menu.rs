use drawing::DisplayList;
use geometry::{Point, Rect};
use host_contract::{EventOutcome, HostEvent, HostRequest, HostTime};
use notebook_notes_sidebar::{NotebookDialogKind, NotebookSwitcher, SwitcherChoice, SwitcherPlace};

use super::NotebookApp;

impl NotebookApp {
    pub(super) fn make_notebook_switcher(&mut self) {
        if let Some(state) = self.host_state {
            self.sidebars.notebook_switcher = Some(NotebookSwitcher::new(
                super::toolbar::theme_for(state).for_pointer(state.abilities.primary_pointer),
            ));
        }
    }

    pub(super) fn place_notebook_switcher(
        &mut self,
        place: Option<interface_kit::SidebarPlace>,
        time: HostTime,
    ) {
        let Some(state) = self.host_state else {
            return;
        };
        let Some(switcher) = self.sidebars.notebook_switcher.as_mut() else {
            return;
        };
        let (Some(place), Some(notebook)) = (place, self.library.notebook()) else {
            switcher.hide(time);
            return;
        };
        let (name, note_count) = (notebook.name.as_str(), notebook.notes.len());
        switcher.place(
            SwitcherPlace {
                content: place.content,
                shown: place.shown,
                within: Rect::new(Point::new(0.0, 0.0), state.area.size),
                name,
                note_count,
            },
            &mut self.fonts,
        );
    }

    pub(super) fn notebook_menu_takes_event(&mut self, event: &HostEvent) -> Option<EventOutcome> {
        let response = self
            .sidebars
            .notebook_switcher
            .as_mut()?
            .menu_takes_event(event)?;
        if response.redraw {
            self.requests.push(HostRequest::Frame);
        }
        match response.choice {
            Some(SwitcherChoice::Action(action)) => {
                self.end_composition_for_own_change();
                self.apply_action(action, event.time);
            }
            Some(SwitcherChoice::NewNotebook) => {
                self.open_notebook_dialog(NotebookDialogKind::New, event.time);
            }
            Some(SwitcherChoice::RenameNotebook) => {
                self.open_notebook_dialog(NotebookDialogKind::Rename, event.time);
            }
            Some(SwitcherChoice::DeleteNotebook) => {
                self.open_notebook_dialog(NotebookDialogKind::Delete, event.time);
            }
            None => {}
        }
        response.taken.then_some(EventOutcome::Handled)
    }

    pub(super) fn notebook_switcher_takes_press(
        &mut self,
        event: &HostEvent,
    ) -> Option<EventOutcome> {
        let pressed = self
            .sidebars
            .notebook_switcher
            .as_ref()
            .is_some_and(|switcher| switcher.is_pressed_by(event));
        if !pressed {
            return None;
        }
        self.open_notebook_menu(false, event.time);
        Some(EventOutcome::Handled)
    }

    pub(super) fn open_notebook_menu(&mut self, by_key: bool, time: HostTime) {
        let notebooks = self.library.notebooks();
        let current = self.model.current_notebook();
        if let Some(switcher) = self.sidebars.notebook_switcher.as_mut() {
            switcher.open_menu((&notebooks, current), (by_key, time), &mut self.fonts);
            self.requests.push(HostRequest::Frame);
        }
    }

    pub(super) fn close_notebook_menu(&mut self) {
        let time = self.last_event_time;
        if let Some(switcher) = self.sidebars.notebook_switcher.as_mut()
            && switcher.menu_is_open()
        {
            switcher.close_menu(time);
            self.requests.push(HostRequest::Frame);
        }
    }

    pub(super) fn notebook_menu_contains(&self, point: Point) -> bool {
        self.sidebars
            .notebook_switcher
            .as_ref()
            .is_some_and(|switcher| switcher.menu_contains(point))
    }

    pub(super) fn draw_notebook_menu(&self, time: HostTime, display_list: &mut DisplayList) {
        if let Some(switcher) = self.sidebars.notebook_switcher.as_ref() {
            switcher.draw_menu(time, display_list);
        }
    }
}
