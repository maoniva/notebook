use drawing::DisplayList;
use geometry::{Point, Rect, Size, Vector};
use host_contract::{
    HostAbilities, HostEvent, HostEventKind, HostState, HostTime, Modifiers, ScrollDelta,
    ScrollEvent, ScrollPhase, Scrolling,
};
use notebook_info_sidebar::{NoteActionsOpening, NoteDates};
use notebook_toolbar::Toolbar;

use super::{PART_OF_A_LINE, WHOLE_TOOLBAR, sample_notes};
use crate::notebook_app::NotebookApp;
use crate::notebook_app::toolbar::{theme_for, toolbar_width};

impl NotebookApp {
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
            toolbar.draw(WHOLE_TOOLBAR, Point::new(0.0, 0.0), display_list);
        }
    }

    pub(super) fn open_written_day_calendar_for_warm_up(&mut self, time: HostTime) {
        let Some(state) = self.host_state else {
            return;
        };
        let now = self.wall_time(time);
        let theme = theme_for(state).for_pointer(state.abilities.primary_pointer);
        let control_size = f32::from(theme.sizes.control_size);
        let area = Rect::new(Point::new(0.0, 0.0), state.area.size);
        let control = Rect::new(
            Point::new(state.area.size.width / 2.0, 0.0),
            Size::new(control_size, control_size),
        );
        self.sidebars.note_actions.open_calendar(
            NoteActionsOpening {
                note: sample_notes(now)[0].id,
                from: control,
                within: area,
                by_key: true,
                time,
                now,
                theme,
            },
            NoteDates {
                created: now,
                modified: now,
                written: None,
            },
            &mut self.fonts,
        );
    }
}
