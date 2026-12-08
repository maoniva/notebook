use drawing::DisplayList;
use geometry::{Point, Rect, Vector};
use host_contract::{
    HostAbilities, HostEvent, HostEventKind, HostState, HostTime, Modifiers, PointerKind,
    ScrollDelta, ScrollEvent, ScrollPhase, Scrolling,
};
use notebook_info_sidebar::{NoteActionsOpening, NoteActionsOverlay, NoteDates};
use notebook_toolbar::Toolbar;

use super::PART_OF_A_LINE;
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

    pub(super) fn open_written_day_calendar_for_warm_up(&mut self) {
        let Some(state) = self.host_state else {
            return;
        };
        let Some(info) = self.sidebars.info.as_ref() else {
            return;
        };
        let Some((header, from)) = (self.sidebars.info_sidebar_notes.iter()).find_map(|header| {
            info.note_actions_button(header.text.note)
                .map(|from| (header, from))
        }) else {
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
        self.sidebars.note_actions =
            Some(if state.abilities.primary_pointer == PointerKind::Finger {
                NoteActionsOverlay::written_date_dialog(opening, dates)
            } else {
                NoteActionsOverlay::calendar(opening, dates)
            });
    }
}
