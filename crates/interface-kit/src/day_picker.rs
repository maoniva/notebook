use std::cell::Cell;

use drawing::DisplayList;
use geometry::{Point, Size};
use host_contract::{
    DaysSinceEpoch, EventOutcome, HitKind, HostRequest, HostTime, KeyEvent, PlatformDayPicker,
    PointerEvent, RequestId, ServiceRequest, ServiceResult, TextCommand,
};
use reactive_values::{Derived, Readable, derived_for_kit};

use crate::calendar::CalendarDay;
use crate::view_tree::{DrawContext, Leaf, LeafContext, Property, View, leaf};

/// What a day picker opens with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DayPickerShown {
    /// What the day is for.
    pub label: String,
    /// The day it opens on.
    pub day: CalendarDay,
}

/// The plain functions that make a day picker view's actions.
#[derive(Debug)]
pub struct DayPickerEvents<A> {
    /// The action for the day set, after which the picker is closed.
    pub set: fn(CalendarDay) -> A,
    /// The action for the picker given up, after which it is closed.
    pub cancelled: fn() -> A,
}

impl<A> Clone for DayPickerEvents<A> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<A> Copy for DayPickerEvents<A> {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PickerProgress {
    ToAsk,
    Asked(RequestId),
    Closed,
}

struct DayPickerLeaf<A> {
    shown: Derived<DayPickerShown>,
    progress: Cell<PickerProgress>,
    events: DayPickerEvents<A>,
}

/// A day picker of the platform's, for an overlay on a host whose day pickers are the platform's
/// ([`host_contract::DayPickers::Platform`]).
///
/// It draws and describes nothing: it hands the host what it shows as it is mounted, and sends one of `events` when the
/// host says how the picker closed. While the picker is open nothing under it sees an event. Once its opener's value
/// turns false it has the host close a picker that is still open.
#[must_use]
pub fn day_picker<A: 'static>(
    shown: impl Property<DayPickerShown>,
    events: DayPickerEvents<A>,
) -> View<A> {
    let mut view = leaf(
        "day picker",
        DayPickerLeaf {
            shown: derived_for_kit("day picker shown", move || shown.read_with(Clone::clone)),
            progress: Cell::new(PickerProgress::ToAsk),
            events,
        },
    );
    view.named_by_builder = true;
    view
}

impl<A> DayPickerLeaf<A> {
    fn is_open(&self) -> bool {
        self.progress.get() != PickerProgress::Closed
    }

    fn taken_while_open(&self) -> EventOutcome {
        if self.is_open() {
            EventOutcome::Handled
        } else {
            EventOutcome::Ignored
        }
    }
}

impl<A: 'static> Leaf<A> for DayPickerLeaf<A> {
    fn measure(&self) -> Size {
        Size::new(0.0, 0.0)
    }

    fn draw(&self, _: &DrawContext, _: &mut DisplayList) {}

    fn key(&self, _: &KeyEvent, _: &mut LeafContext<'_, A>) -> EventOutcome {
        self.taken_while_open()
    }

    fn pointer(&self, _: &PointerEvent, _: HostTime, _: &mut LeafContext<'_, A>) -> EventOutcome {
        self.taken_while_open()
    }

    fn text_command(&self, _: TextCommand, _: &mut LeafContext<'_, A>) -> EventOutcome {
        self.taken_while_open()
    }

    fn is_modal(&self) -> bool {
        true
    }

    fn hit_kind(&self, _: Point) -> Option<HitKind> {
        self.is_open().then_some(HitKind::Control)
    }

    fn stops_text_input_under_it(&self) -> bool {
        self.is_open()
    }

    fn ask_unprompted(&self, ask: &mut dyn FnMut(ServiceRequest) -> RequestId) {
        if self.progress.get() == PickerProgress::ToAsk {
            let DayPickerShown { label, day } = self.shown.get();
            let picker = PlatformDayPicker {
                label,
                day: DaysSinceEpoch(day.days_since_epoch()),
            };
            let id = ask(ServiceRequest::ShowDayPicker(picker));
            self.progress.set(PickerProgress::Asked(id));
        }
    }

    fn unmount(&self, requests: &mut Vec<HostRequest>) {
        if let PickerProgress::Asked(id) = self.progress.replace(PickerProgress::Closed) {
            requests.push(HostRequest::CloseDayPicker(id));
        }
    }

    fn reply(&self, id: RequestId, result: &ServiceResult, context: &mut LeafContext<'_, A>) {
        if self.progress.get() != PickerProgress::Asked(id) {
            return;
        }
        self.progress.set(PickerProgress::Closed);
        context.send(match result {
            ServiceResult::DayPicked(Some(DaysSinceEpoch(days))) => {
                (self.events.set)(CalendarDay::from_days_since_epoch(*days))
            }
            _ => (self.events.cancelled)(),
        });
    }
}
