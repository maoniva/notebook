use std::cell::{Cell, RefCell, RefMut};

use drawing::DisplayList;
use geometry::{Point, Rect, Size};
use host_contract::{
    EventOutcome, HitKind, HostEvent, HostEventKind, HostState, HostTime, KeyEvent, PointerEvent,
};
use reactive_values::{Derived, Reactive, Readable};

use super::{CalendarPanel, CalendarPanelOpening};
use crate::animation::current_event_time;
use crate::day_picker::{DayPickerEvents, DayPickerShown};
use crate::describing::ControlDescriptions;
use crate::theme::Theme;
use crate::view_tree::{DrawContext, Leaf, LeafContext, View, leaf, with_kit_fonts};

struct CalendarLeaf<A> {
    shown: Derived<DayPickerShown>,
    opened: RefCell<Option<(DayPickerShown, CalendarPanel)>>,
    host: Cell<Option<(Theme, Rect)>>,
    drawn_changes: Reactive<u64>,
    events: DayPickerEvents<A>,
}

/// The drawn version of a [`day_picker`](crate::day_picker()): a month to choose a day from, in a panel beside the
/// control it opened from.
pub fn calendar<A: 'static>(shown: Derived<DayPickerShown>, events: DayPickerEvents<A>) -> View<A> {
    let mut view = leaf(
        "calendar",
        CalendarLeaf {
            shown,
            opened: RefCell::new(None),
            host: Cell::new(None),
            drawn_changes: Reactive::new_for_kit("calendar drawn changes", 0),
            events,
        },
    );
    view.named_by_builder = true;
    view
}

impl<A> CalendarLeaf<A> {
    fn opened_panel(&self) -> Option<RefMut<'_, CalendarPanel>> {
        let (theme, within) = self.host.get()?;
        let mut opened = self.opened.borrow_mut();
        if opened.is_none() {
            let shown = self.shown.get();
            let panel = with_kit_fonts(|fonts| {
                CalendarPanel::open(
                    shown.content.clone(),
                    CalendarPanelOpening {
                        from: shown.from,
                        within,
                        by_key: shown.by_key,
                        time: current_event_time(),
                    },
                    &theme,
                    fonts,
                )
            });
            *opened = Some((shown, panel));
        }
        Some(RefMut::map(opened, |opened| {
            &mut opened.as_mut().expect("the calendar was just opened").1
        }))
    }

    fn take(&self, event: &HostEvent, context: &mut LeafContext<'_, A>) -> EventOutcome {
        let Some(mut panel) = self.opened_panel() else {
            return EventOutcome::Ignored;
        };
        if !panel.is_open() {
            return EventOutcome::Ignored;
        }
        let response = with_kit_fonts(|fonts| panel.handle_event(event, fonts));
        drop(panel);
        if response.redraw {
            self.drawn_changes
                .set(self.drawn_changes.get_untracked_for_kit() + 1);
        }
        if let Some(day) = response.set {
            context.send((self.events.set)(day));
        }
        if response.cancelled {
            context.send((self.events.cancelled)());
        }
        if response.taken {
            EventOutcome::Handled
        } else {
            EventOutcome::Ignored
        }
    }
}

impl<A: 'static> Leaf<A> for CalendarLeaf<A> {
    fn measure(&self) -> Size {
        Size::new(0.0, 0.0)
    }

    fn draw(&self, context: &DrawContext, display_list: &mut DisplayList) {
        self.drawn_changes.get();
        if let Some(panel) = self.opened_panel() {
            panel.draw(context.frame_time(), display_list);
        }
    }

    fn is_still(&self) -> bool {
        self.opened
            .borrow()
            .as_ref()
            .is_none_or(|(_, panel)| panel.is_still(current_event_time()))
    }

    fn key(&self, key: &KeyEvent, context: &mut LeafContext<'_, A>) -> EventOutcome {
        let event = HostEvent {
            time: current_event_time(),
            kind: HostEventKind::Key(key.clone()),
        };
        self.take(&event, context)
    }

    fn takes_keys_before_text_input(&self) -> bool {
        self.opened
            .borrow()
            .as_ref()
            .is_some_and(|(_, panel)| panel.is_open())
    }

    fn pointer(
        &self,
        pointer: &PointerEvent,
        time: HostTime,
        context: &mut LeafContext<'_, A>,
    ) -> EventOutcome {
        let event = HostEvent {
            time,
            kind: HostEventKind::Pointer(*pointer),
        };
        self.take(&event, context)
    }

    fn close(&self, time: HostTime) {
        if let Some((_, panel)) = self.opened.borrow_mut().as_mut()
            && panel.is_open()
        {
            panel.close(time);
            self.drawn_changes
                .set(self.drawn_changes.get_untracked_for_kit() + 1);
        }
    }

    fn follow_host(&self, state: &HostState) {
        let theme = Theme::for_host(state);
        let within = Rect::new(Point::new(0.0, 0.0), state.area.size);
        self.host.set(Some((theme, within)));
        drop(self.opened_panel());
    }

    fn hit_kind(&self, point: Point) -> Option<HitKind> {
        self.opened
            .borrow()
            .as_ref()
            .is_some_and(|(_, panel)| panel.contains(point))
            .then_some(HitKind::Control)
    }

    fn describe(&self, descriptions: &mut ControlDescriptions) {
        if let Some((_, panel)) = self.opened.borrow().as_ref() {
            panel.describe(descriptions);
        }
    }
}
