use geometry::Rect;
use host_contract::{HostRequest, HostTime};
use interface_kit::{Ease, Eased};
use notebook_editor::SearchMode;
use notebook_notes_sidebar::NotesSidebarControls;

use super::NotebookShell;
use super::toolbar::theme_for;
use crate::environment::paper;
use crate::theme::{FOOT_FOLLOWS_KEYBOARD, SEARCH_FIELD_GROWS};

/// How far the notes sidebar controls have moved towards where they go. Nothing is held while the sidebar is put away, so
/// they are where they go when it comes back.
#[derive(Clone, Copy, Debug, Default)]
pub struct ControlsMoving {
    keyboard: Option<Eased>,
    search_grown: Option<Eased>,
}

impl NotebookShell {
    pub(super) fn place_notes_sidebar_controls(
        &mut self,
        content: Rect,
        shows: bool,
        time: HostTime,
    ) {
        let controls = if shows || self.model.open_sidebars().notes {
            self.notes_sidebar_controls_over(content, time)
        } else {
            self.sidebars.controls_moving = ControlsMoving::default();
            None
        };
        self.sidebars.controls = controls;
        self.place_notebook_switcher(controls.as_ref().filter(|_| shows));
    }

    fn notes_sidebar_controls_over(
        &mut self,
        content: Rect,
        time: HostTime,
    ) -> Option<NotesSidebarControls> {
        let state = self.host_state.as_ref()?;
        let theme = theme_for(state).for_pointer(state.abilities.primary_pointer);
        let paper = paper(state);
        let area = &state.area;
        let on_strip = self.sidebars.laid_out_strip().is_some();
        let covered_bottom = if on_strip { area.covered.bottom } else { 0.0 };
        let keyboard = area.keyboard.filter(|_| on_strip).map_or(0.0, |keyboard| {
            (area.size.height - keyboard.origin.y).max(0.0)
        });
        let search_mode = self.model.search_mode();
        let grown = if search_mode == SearchMode::On {
            1.0
        } else {
            0.0
        };
        if state.preferences.reduce_motion {
            self.sidebars.controls_moving.search_grown = None;
        }
        let moving = &mut self.sidebars.controls_moving;
        let rising = towards(
            &mut moving.keyboard,
            f64::from(keyboard),
            FOOT_FOLLOWS_KEYBOARD,
            time,
        );
        let growing = towards(&mut moving.search_grown, grown, SEARCH_FIELD_GROWS, time);
        if !(rising.is_still(time) && growing.is_still(time)) {
            self.requests.push(HostRequest::Frame);
        }
        Some(NotesSidebarControls {
            content,
            covered_bottom,
            keyboard: geometry::pixels_from_f64(rising.value(time)),
            search_mode,
            search_grown: geometry::pixels_from_f64(growing.value(time)),
            search_found: self
                .search_found()
                .map(|(found, gone)| found.len() - gone.len()),
            paper,
            theme,
        })
    }
}

fn towards(held: &mut Option<Eased>, goal: f64, ease: Ease, time: HostTime) -> Eased {
    let eased = held.get_or_insert_with(|| Eased::still_easing(goal, ease));
    if eased.goal().total_cmp(&goal).is_ne() {
        eased.head_for(goal, time);
    }
    *eased
}
