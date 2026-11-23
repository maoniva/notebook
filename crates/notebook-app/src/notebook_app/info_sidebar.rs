use std::time::Duration;

use host_contract::{HostRequest, HostState, HostTime, PointerButton, PointerEvent, PointerPhase};
use interface_kit::{ControlDescriptions, ControlId};
use notebook_drawing::screen_y_anywhere;
use notebook_editor::{Action, DatesRead, NamedAction};
use notebook_info_sidebar::{
    HEADER_HEIGHT, HeaderNote, InfoSidebar, InfoSidebarScene, NoteTextOnScreen,
    PIN_TOP_WITH_A_MOUSE,
};

use super::NotebookApp;
use super::toolbar::theme_for;

const RELATIVE_DATES_AGAIN_AFTER: Duration = Duration::from_secs(60);

impl NotebookApp {
    pub(super) fn place_info_sidebar_for_frame(&mut self, state: HostState, time: HostTime) {
        let place = self
            .info_sidebar_place()
            .filter(|place| place.shown.size.width > 0.0);
        let (Some(place), Some(view)) = (place, self.view.as_ref()) else {
            self.sidebars.info = None;
            self.wakes.relative_dates = None;
            return;
        };
        let picture = self.bounced_picture(state);
        let reach = u64::from(geometry::whole_pixels_covering(HEADER_HEIGHT))
            + u64::from(picture.bounce.unsigned_abs());
        let texts = view.note_texts_overlapping(
            view.viewport_offset().saturating_sub(reach),
            view.viewport_bottom() + reach,
        );
        let summaries = self.notes();
        let notes: Vec<HeaderNote> = texts
            .iter()
            .filter_map(|text| {
                let index = summaries
                    .iter()
                    .position(|summary| summary.id == text.note)?;
                let summary = &summaries[index];
                Some(HeaderNote {
                    text: NoteTextOnScreen {
                        note: text.note,
                        top: screen_y_anywhere(view, picture, text.top)?,
                        bottom: screen_y_anywhere(view, picture, text.bottom)?,
                    },
                    number: index + 1,
                    created: summary.created,
                    modified: summary.modified,
                    written: summary.written,
                })
            })
            .collect();
        let scene = InfoSidebarScene {
            notes: &notes,
            note_count: summaries.len(),
            content: place.content,
            shown: place.shown,
            pin_top: PIN_TOP_WITH_A_MOUSE,
            now: self.wall_time(time),
            dates_read: self.model.dates_read(),
            theme: theme_for(state).for_pointer(state.abilities.primary_pointer),
        };
        self.sidebars
            .info
            .get_or_insert_with(InfoSidebar::default)
            .build(&mut self.fonts, scene);
        self.wakes.relative_dates = (self.model.dates_read() == DatesRead::Relative).then(|| {
            self.wakes
                .relative_dates
                .filter(|due| *due > time)
                .unwrap_or(HostTime(time.0 + RELATIVE_DATES_AGAIN_AFTER))
        });
    }

    pub(super) fn info_sidebar_takes_pointer(
        &mut self,
        pointer: &PointerEvent,
        time: HostTime,
    ) -> bool {
        if self.note_actions_button_takes_pointer(pointer, time) {
            return true;
        }
        let on_date = self
            .sidebars
            .info
            .as_ref()
            .is_some_and(|info| info.date_holds(pointer.position));
        match pointer.phase {
            PointerPhase::Down if on_date && pointer.button == Some(PointerButton::Primary) => {
                self.sidebars.date_pressed = true;
                true
            }
            PointerPhase::Up | PointerPhase::Cancel if self.sidebars.date_pressed => {
                self.sidebars.date_pressed = false;
                if on_date && pointer.phase == PointerPhase::Up {
                    self.apply_action(Action::Named(NamedAction::ToggleRelativeDates), time);
                }
                true
            }
            _ => false,
        }
    }

    pub(super) fn follow_dates_read(&mut self, before: DatesRead) {
        let dates_read = self.model.dates_read();
        if dates_read != before {
            self.library
                .keep_dates_read_as_relative(dates_read == DatesRead::Relative);
            self.requests.push(HostRequest::Frame);
        }
    }

    pub(super) fn take_dates_read_at_open(&mut self) {
        if let Some(choices) = self.library.choices_at_open() {
            let dates_read = if choices.dates_read_as_relative {
                DatesRead::Relative
            } else {
                DatesRead::Full
            };
            self.model = self.model.clone().with_dates_read(dates_read);
        }
    }

    pub(super) fn relative_dates_are_due(&mut self, time: HostTime) -> bool {
        self.wakes
            .relative_dates
            .is_some_and(|due| due <= time)
            .then(|| self.wakes.relative_dates = None)
            .is_some()
    }

    pub(super) fn describe_info_sidebar(&self, descriptions: &mut ControlDescriptions) {
        if let Some(info) = self.sidebars.info.as_ref() {
            info.describe(
                (
                    ControlId::new("info sidebar", 0),
                    self.sidebars.note_actions.open_for(),
                ),
                descriptions,
            );
            self.sidebars
                .note_actions
                .describe(|note| info.note_actions_button_id(note), descriptions);
        }
    }

    pub(super) fn draw_info_sidebar(&self, display_list: &mut drawing::DisplayList) {
        if let (Some(info), Some(state)) = (self.sidebars.info.as_ref(), self.host_state) {
            info.draw(&theme_for(state), display_list);
        }
    }
}
