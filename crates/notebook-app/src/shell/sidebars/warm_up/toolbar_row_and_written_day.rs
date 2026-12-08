use drawing::DisplayList;
use geometry::{Point, Rect, Vector};
use host_contract::{
    HostAbilities, HostEvent, HostEventKind, HostState, HostTime, Modifiers, PointerKind,
    ScrollDelta, ScrollEvent, ScrollPhase, Scrolling,
};
use notebook_info_sidebar::{
    HEADER_HEIGHT, HeaderNote, NoteActionsOpening, NoteActionsOverlay, NoteDates, NoteTextOnScreen,
};
use notebook_model::Formats;
use notebook_toolbar::{SelectionHolds, Toolbar, ToolbarState};

use super::{PART_OF_A_LINE, ToolbarControl, sample_notes};
use crate::shell::NotebookShell;
use crate::shell::toolbar::{theme_for, toolbar_width};

impl NotebookShell {
    pub(super) fn draw_toolbar_row_scrolled(
        &mut self,
        state: HostState,
        time: HostTime,
        display_list: &mut DisplayList,
    ) {
        let theme = theme_for(state);
        let line = f32::from(theme.sizes.control_size);
        let row_scrolled_by_scroll_events = HostAbilities {
            scrolling: Scrolling::AppMomentum,
            ..state.abilities
        };
        let mut toolbar = Toolbar::new(&mut self.fonts, theme, row_scrolled_by_scroll_events);
        let area = Rect::new(Point::new(0.0, 0.0), state.area.size);
        toolbar.arrange_within(toolbar_width(state) / 2.0);
        toolbar.place_at(Point::new(0.0, 0.0), area);
        let bar = toolbar.rect();
        let over_the_bar = Point::new(
            bar.origin.x + bar.size.width / 2.0,
            bar.origin.y + bar.size.height / 2.0,
        );
        for delta in [
            ScrollDelta::Lines(Vector::new(1.0, 0.0)),
            ScrollDelta::Pixels(Vector::new(PART_OF_A_LINE - line, 0.0)),
        ] {
            let scroll = HostEventKind::Scroll(ScrollEvent {
                delta,
                phase: ScrollPhase::Wheel,
                position: over_the_bar,
                modifiers: Modifiers::default(),
            });
            let _ = toolbar.handle_scroll_event(&HostEvent { time, kind: scroll });
            toolbar.draw_bar(display_list);
        }
    }

    pub(super) fn open_written_day_calendar_for_warm_up(&mut self, time: HostTime) {
        let Some(state) = self.host_state else {
            return;
        };
        if state.abilities.primary_pointer == PointerKind::Finger {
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
            now: self.wall_time(self.last_event_time),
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
        let Some(sample) = sample_notes(self.wall_time(self.last_event_time))
            .into_iter()
            .next()
        else {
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

    pub(super) fn toolbar_on_for_warm_up(&mut self, state: HostState) -> Toolbar {
        let mut toolbar = Toolbar::new(&mut self.fonts, theme_for(state), state.abilities);
        toolbar.show_state(
            &mut self.fonts,
            ToolbarState {
                formats: Formats::BOLD,
                can_undo: true,
                selection: SelectionHolds::Characters,
                ..ToolbarState::default()
            },
        );
        toolbar
    }
}

pub(super) fn toolbar_control_rect(toolbar: &Toolbar, control: ToolbarControl) -> Option<Rect> {
    let in_the_bar = toolbar.control_rects();
    let first = in_the_bar.first().map(|&(_, rect)| rect);
    match control {
        ToolbarControl::FirstShownOn => first,
        ToolbarControl::SecondShownOffOrTheFirstWhenTheBarShowsOne => {
            in_the_bar.get(1).map(|&(_, rect)| rect).or(first)
        }
    }
}
