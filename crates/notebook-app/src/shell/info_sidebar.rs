use std::time::Duration;

use host_contract::{HostRequest, HostState, HostTime};
use interface_kit::{ControlId, HeaderBand, SidebarSide};
use notebook_drawing::screen_y_anywhere;
use notebook_editor::{Action, DatesRead, NamedAction};
use notebook_info_sidebar::{
    HEADER_HEIGHT, HeaderNote, InfoSidebar, InfoSidebarLook, NoteContentOnScreen,
    PIN_TOP_BELOW_COVERED_TOP, PIN_TOP_BELOW_HEADER_BAND,
};
use notebook_model::NoteId;

use super::NotebookShell;
use super::toolbar::theme_for;
use crate::environment::paper;

/// The info sidebar as a group, which its note headers and buttons are parts of.
pub const INFO_SIDEBAR: ControlId = ControlId::new("info sidebar", 0);

const RELATIVE_DATES_AGAIN_AFTER: Duration = Duration::from_secs(60);

impl NotebookShell {
    pub(super) fn place_info_sidebar_for_frame(&mut self, state: &HostState, time: HostTime) {
        let (Some(_), Some(view)) = (self.info_sidebar_place_shown(), self.view.as_ref()) else {
            self.sidebars.info = None;
            self.sidebars.info_sidebar_notes = Vec::new();
            self.sidebars.info_sidebar_look = InfoSidebarLook::HIDDEN;
            self.wakes.relative_dates = None;
            self.forget_pressed_switch_label();
            return;
        };
        let picture = self.bounced_picture(state);
        let reach = u64::from(geometry::whole_pixels_covering(HEADER_HEIGHT))
            + u64::from(picture.bounce.unsigned_abs());
        let contents = view.note_contents_overlapping(
            view.viewport_offset().saturating_sub(reach),
            view.viewport_bottom() + reach,
        );
        let summaries = self.notes();
        let notes: Vec<HeaderNote> = contents
            .iter()
            .filter_map(|content| {
                let index = summaries
                    .iter()
                    .position(|summary| summary.id == content.note)?;
                let summary = &summaries[index];
                Some(HeaderNote {
                    content_on_screen: NoteContentOnScreen {
                        note: content.note,
                        top: screen_y_anywhere(view, picture, content.top)?,
                        bottom: screen_y_anywhere(view, picture, content.bottom)?,
                    },
                    number: index + 1,
                    created: summary.created,
                    modified: summary.modified,
                    written: summary.written,
                })
            })
            .collect();
        self.place_info_sidebar_headers(state, time, notes, summaries.len());
    }

    pub(super) fn place_info_sidebar_headers(
        &mut self,
        state: &HostState,
        time: HostTime,
        notes: Vec<HeaderNote>,
        note_count: usize,
    ) {
        let Some(place) = self.info_sidebar_place_shown() else {
            return;
        };
        let look = self.info_sidebar_look_at(place, state, time, note_count);
        self.sidebars.info = Some(InfoSidebar::new(&notes, &look));
        self.sidebars.info_sidebar_notes = notes;
        let own = super::sidebars::place_in_own_coordinates(place);
        self.sidebars.info_sidebar_look = InfoSidebarLook {
            content: own.content,
            shown: own.shown,
            ..look
        };
        self.wakes.relative_dates = (self.model.dates_read() == DatesRead::Relative).then(|| {
            self.wakes
                .relative_dates
                .filter(|due| *due > time)
                .unwrap_or(HostTime(time.0 + RELATIVE_DATES_AGAIN_AFTER))
        });
    }

    fn info_sidebar_place_shown(&self) -> Option<interface_kit::SidebarPlace> {
        self.info_sidebar_place()
            .filter(|place| place.shown.size.width > 0.0)
    }

    fn info_sidebar_look_at(
        &self,
        place: interface_kit::SidebarPlace,
        state: &HostState,
        time: HostTime,
        note_count: usize,
    ) -> InfoSidebarLook {
        let on_strip = self.sidebars.laid_out_strip().is_some();
        let theme = theme_for(state).for_pointer(state.abilities.primary_pointer);
        let pin_top = if on_strip {
            state.area.covered.top + PIN_TOP_BELOW_COVERED_TOP
        } else {
            f32::from(theme.sizes.header_band_height) + PIN_TOP_BELOW_HEADER_BAND
        };
        let paper = paper(state);
        InfoSidebarLook {
            content: place.content,
            shown: place.shown,
            pin_top,
            now: self.wall_time(time),
            time_zone: self.sidebars.time_zone.clone(),
            dates_read: self.model.dates_read(),
            theme,
            opacity: self.sidebar_opacity(notebook_editor::Sidebar::Info),
            header_band: self.sidebars.started_side_panels().map(|panels| {
                HeaderBand::new(
                    &theme.sizes,
                    paper,
                    panels.paper_behind_button(SidebarSide::Right),
                    None,
                )
            }),
            strip_paper: on_strip.then_some(paper),
            note_actions: None,
            note_count,
            controls: Some(self.info_sidebar_controls_in(state)),
        }
    }

    /// How the info sidebar shows, as its views draw it, as last placed for a frame.
    #[must_use]
    pub fn info_sidebar_look(&self) -> InfoSidebarLook {
        InfoSidebarLook {
            note_actions: self.sidebars.note_actions.clone(),
            ..self.sidebars.info_sidebar_look.clone()
        }
    }

    /// Whether `look` is how the info sidebar shows, as [`NotebookShell::info_sidebar_look`] gives it, compared field
    /// by field with the look last placed for a frame and what is open over a note's Note Actions button, cloning
    /// neither.
    #[must_use]
    pub fn info_sidebar_look_is(&self, look: &InfoSidebarLook) -> bool {
        let InfoSidebarLook {
            content,
            shown,
            pin_top,
            now,
            time_zone,
            dates_read,
            theme,
            opacity,
            header_band,
            strip_paper,
            note_actions,
            note_count,
            controls,
        } = look;
        let placed = &self.sidebars.info_sidebar_look;
        *note_actions == self.sidebars.note_actions
            && *content == placed.content
            && *shown == placed.shown
            && pin_top.total_cmp(&placed.pin_top).is_eq()
            && *now == placed.now
            && *time_zone == placed.time_zone
            && *dates_read == placed.dates_read
            && *theme == placed.theme
            && *opacity == placed.opacity
            && *header_band == placed.header_band
            && *strip_paper == placed.strip_paper
            && *note_count == placed.note_count
            && *controls == placed.controls
    }

    pub(super) fn info_sidebar_shows(&self) -> bool {
        self.info_sidebar_place().is_some_and(|place| place.shows())
    }

    /// The notes whose headers the info sidebar may show, where their content lies on screen, as last placed for a
    /// frame.
    #[must_use]
    pub fn info_sidebar_notes(&self) -> &[HeaderNote] {
        &self.sidebars.info_sidebar_notes
    }

    /// Takes a press on a header's date line, which switches how every date reads.
    pub fn press_dates(&mut self) {
        let time = self.last_event_time;
        self.apply_action(Action::Named(NamedAction::ToggleRelativeDates), time);
    }

    /// Takes a press on the Note Actions button of `note`'s header, which opens the note's actions menu.
    pub fn press_note_actions(&mut self, note: NoteId) {
        self.open_note_actions_menu(note, false);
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
}
