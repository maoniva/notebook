use drawing::DisplayList;
use geometry::Rect;
use host_contract::{HostState, HostTime, PointerKind};
use interface_kit::StillViews;
use notebook_info_sidebar::{
    HEADER_HEIGHT, HeaderNote, NoteActionsOpening, NoteActionsOverlay, NoteDates, NoteTextOnScreen,
};
use notebook_model::Formats;
use notebook_toolbar::{
    SelectionHolds, TOOLBAR_ROW_SCROLLER, Toolbar, ToolbarState, still_toolbar_bar,
};

use super::{Pointed, PointedToolbarControl, ToolbarControl, ToolbarWidth, sample_notes};
use crate::shell::NotebookShell;
use crate::shell::toolbar::{theme_for, toolbar_width};

const PART_OF_A_CONTROL: f64 = 4.0;

impl NotebookShell {
    pub(super) fn draw_toolbar_with_a_control_on(
        &mut self,
        state: HostState,
        width: ToolbarWidth,
        pointed: Option<PointedToolbarControl>,
        display_list: &mut DisplayList,
    ) {
        let whole_width = toolbar_width(state);
        let toolbar_state = ToolbarState {
            formats: Formats::BOLD,
            can_undo: true,
            selection: SelectionHolds::Characters,
            ..ToolbarState::default()
        };
        let room_width = match width {
            ToolbarWidth::Whole => whole_width,
            ToolbarWidth::Half => whole_width / 2.0,
        };
        let toolbar = self.toolbar_for_warm_up(state, toolbar_state, room_width);
        let mut still_bar = self.still_bar(&toolbar, state);
        if let Some(PointedToolbarControl { how, control }) = pointed {
            let place = match control {
                ToolbarControl::First => 0,
                ToolbarControl::Second => 1,
            };
            let names = toolbar.control_names();
            if let Some(name) = names.get(place).or_else(|| names.first()) {
                let found = match how {
                    Pointed::Hovered => still_bar.show_hovered(name),
                    Pointed::Held => still_bar.show_held(name),
                };
                debug_assert!(found, "the toolbar's bar shows the control `{name}`");
            }
        }
        still_bar.draw(display_list);
    }

    pub(super) fn draw_toolbar_row_scrolled(
        &mut self,
        state: HostState,
        display_list: &mut DisplayList,
    ) {
        let theme = theme_for(state);
        let toolbar =
            self.toolbar_for_warm_up(state, ToolbarState::default(), toolbar_width(state) / 2.0);
        let a_control = theme
            .for_pointer(state.abilities.primary_pointer)
            .sizes
            .control_size;
        let scrolled_back = f64::from(theme.sizes.control_size) - PART_OF_A_CONTROL;
        let mut still_bar = self.still_bar(&toolbar, state);
        for scrolled_by in [f64::from(a_control), f64::from(a_control) - scrolled_back] {
            let scrolled = still_bar.scroll_to(TOOLBAR_ROW_SCROLLER, scrolled_by);
            debug_assert!(scrolled, "the toolbar's bar keeps its row's scroller");
            still_bar.draw(display_list);
        }
    }

    fn toolbar_for_warm_up(
        &mut self,
        state: HostState,
        toolbar_state: ToolbarState,
        room_width: f32,
    ) -> Toolbar {
        let mut toolbar = Toolbar::new(&mut self.fonts, theme_for(state), state.abilities);
        toolbar.show_state(&mut self.fonts, toolbar_state);
        toolbar.arrange_within(room_width);
        toolbar
    }

    fn still_bar(&self, toolbar: &Toolbar, state: HostState) -> StillViews<()> {
        StillViews::new(state.area, self.frame_time, || still_toolbar_bar(toolbar))
    }

    pub(super) fn open_written_day_calendar_for_warm_up(&mut self, time: HostTime) {
        let Some(state) = self.host_state else {
            return;
        };
        if state.abilities.primary_pointer == PointerKind::Finger {
            self.open_written_date_dialog_for_warm_up(time);
            return;
        }
        if self.header_with_note_actions().is_none() {
            self.place_a_sample_notes_header(state, time);
        }
        let Some((header, from)) = self.header_with_note_actions() else {
            return;
        };
        let opening = NoteActionsOpening {
            note: header.text.note,
            from,
            by_key: true,
            now: self.wall_time(time),
        };
        let dates = NoteDates {
            created: header.created,
            modified: header.modified,
            written: header.written,
        };
        self.sidebars.note_actions = Some(NoteActionsOverlay::calendar(opening, dates));
    }

    fn header_with_note_actions(&self) -> Option<(HeaderNote, Rect)> {
        let info = self.sidebars.info.as_ref()?;
        (self.sidebars.info_sidebar_notes.iter()).find_map(|header| {
            info.note_actions_button(header.text.note)
                .map(|from| (*header, from))
        })
    }

    fn place_a_sample_notes_header(&mut self, state: HostState, time: HostTime) {
        let Some(sample) = sample_notes(self.wall_time(time)).into_iter().next() else {
            return;
        };
        let top = state.area.size.height / 2.0;
        let header = HeaderNote {
            text: NoteTextOnScreen {
                note: sample.id,
                top,
                bottom: top + HEADER_HEIGHT,
            },
            number: 1,
            created: sample.created,
            modified: sample.modified,
            written: sample.written,
        };
        self.place_info_sidebar_headers(state, time, vec![header], 1);
    }
}
