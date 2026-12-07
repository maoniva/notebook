use std::cell::{Cell, RefCell, RefMut};

use drawing::DisplayList;
use geometry::{Point, Rect, Size};
use host_contract::{
    EventOutcome, HitKind, HostEvent, HostEventKind, HostState, HostTime, KeyEvent, PointerEvent,
};
use reactive_values::{Derived, Reactive, Readable, derived_for_kit};

use super::{CalendarPanel, CalendarPanelOpening};
use crate::animation::current_event_time;
use crate::calendar::{CalendarContent, CalendarDay};
use crate::describing::ControlDescriptions;
use crate::theme::Theme;
use crate::view_tree::{DrawContext, Leaf, LeafContext, Property, View, leaf, with_kit_fonts};

/// What a calendar view shows and where it opens from: the month and days of its calendar, the control it opens
/// beside, whether a key opened it, and when.
#[derive(Clone, Debug, PartialEq)]
pub struct CalendarShown {
    /// Its calendar's month, chosen day, today and words.
    pub content: CalendarContent,
    /// The control it opens beside, in the app area.
    pub from: Rect,
    /// Whether a key opened it, so that its focus shows.
    pub by_key: bool,
    /// When it opened, which its coming starts from.
    pub time: HostTime,
}

/// The plain functions that make a calendar view's actions: one of the day Set sets, and one of its cancelling.
#[derive(Debug)]
pub struct CalendarEvents<A> {
    /// The action for the day set by Set or Return.
    pub set: fn(CalendarDay) -> A,
    /// The action for Cancel, Escape or a press outside it.
    pub cancelled: fn() -> A,
}

impl<A> Clone for CalendarEvents<A> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<A> Copy for CalendarEvents<A> {}

struct CalendarLeaf<A> {
    shown: Derived<CalendarShown>,
    opened: RefCell<Option<(CalendarShown, CalendarPanel)>>,
    host: Cell<Option<(Theme, Rect)>>,
    drawn_changes: Reactive<u64>,
    events: CalendarEvents<A>,
}

/// A calendar: a kit view over the whole app area that shows a month to choose a day from in a panel beside the
/// control it opened from, with Cancel and Set, as a mouse shows it (`docs/design/components.md`, "The calendar").
///
/// It is meant as an overlay, which [`View::overlay`] opens in its opener's scope on top of everything: it takes every
/// pointer while it is open, since a press outside it cancels it, and its keys, and dims nothing. It sends
/// `events.set` or `events.cancelled`, and goes once its opener's value turns false.
#[must_use]
pub fn calendar<A: 'static>(
    shown: impl Property<CalendarShown>,
    events: CalendarEvents<A>,
) -> View<A> {
    let mut view = leaf(
        "calendar",
        CalendarLeaf {
            shown: derived_for_kit("calendar shown", move || shown.read_with(Clone::clone)),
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
        let shown = self.shown.get();
        let mut opened = self.opened.borrow_mut();
        if opened.as_ref().is_none_or(|(was, _)| *was != shown) {
            let panel = with_kit_fonts(|fonts| {
                CalendarPanel::open(
                    shown.content.clone(),
                    CalendarPanelOpening {
                        from: shown.from,
                        within,
                        by_key: shown.by_key,
                        time: shown.time,
                    },
                    theme,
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
        let theme = Theme::for_appearance(state.preferences.appearance)
            .for_pointer(state.abilities.primary_pointer);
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
            panel.describe(None, descriptions);
        }
    }
}
