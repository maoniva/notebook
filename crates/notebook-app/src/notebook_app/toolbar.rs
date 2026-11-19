use drawing::DisplayList;
use geometry::{Point, Rect};
use host_contract::{Appearance, EventOutcome, HostRequest, HostState, HostTime, PointerEvent};
use interface_kit::Theme;
use notebook_editor::formats_throughout;
use notebook_model::Formats;
use notebook_toolbar::Toolbar;

use super::NotebookApp;

#[derive(Debug, Default)]
pub struct ShownToolbar {
    toolbar: Option<Toolbar>,
    drawn: bool,
}

impl NotebookApp {
    pub(super) fn open_toolbar(&mut self, state: HostState) {
        self.toolbar.toolbar = Some(Toolbar::new(&mut self.fonts, theme_for(state)));
    }

    pub(super) fn toolbar_takes_pointer(
        &mut self,
        pointer: &PointerEvent,
        time: HostTime,
    ) -> Option<EventOutcome> {
        if !self.toolbar_shown() {
            return None;
        }
        let response = self.toolbar.toolbar.as_mut()?.handle_pointer(pointer);
        if response.redraw {
            self.requests.push(HostRequest::Frame);
        }
        if let Some(action) = response.action {
            return Some(self.run_action(action, time));
        }
        response.taken.then_some(EventOutcome::Handled)
    }

    pub(super) fn toolbar_contains(&self, point: Point) -> bool {
        self.toolbar_shown()
            && self
                .toolbar
                .toolbar
                .as_ref()
                .is_some_and(|toolbar| toolbar.contains(point))
    }

    pub(super) fn draw_toolbar(&mut self, state: HostState, display_list: &mut DisplayList) {
        let shown = self.toolbar_shown();
        let formats = self.selection_formats();
        let Some(toolbar) = self.toolbar.toolbar.as_mut() else {
            return;
        };
        self.toolbar.drawn = shown;
        if !shown {
            return;
        }
        toolbar.set_theme(theme_for(state));
        toolbar.place_in(state.area.size);
        toolbar.show_formats(formats);
        toolbar.draw(display_list);
    }

    /// The controls the last frame drew, the toolbar's and the new note control, each by the name of its action,
    /// with where it is.
    ///
    /// A frame holds the controls as shapes and glyphs, so this is how a script finds a control to press.
    #[must_use]
    pub fn drawn_controls(&self) -> Vec<(&'static str, Rect)> {
        let mut controls = match &self.toolbar.toolbar {
            Some(toolbar) if self.toolbar.drawn => toolbar.control_rects(),
            _ => Vec::new(),
        };
        controls.extend(self.drawn_new_note_control());
        controls
    }

    pub(super) fn toolbar_shown(&self) -> bool {
        self.selection
            .is_some_and(|selection| selection.caret_position().is_none())
    }

    fn selection_formats(&self) -> Formats {
        self.selection.map_or(Formats::NONE, |selection| {
            formats_throughout(self.library.loaded_blocks(), selection)
        })
    }
}

pub(super) const fn theme_for(state: HostState) -> Theme {
    match state.preferences.appearance {
        Appearance::Light => Theme::LIGHT,
        Appearance::Dark => Theme::DARK,
    }
}
