use geometry::Rect;
use host_contract::{
    DayPickers, DaysSinceEpoch, HostRequest, PlatformDayPicker, ServiceRequest, ServiceResult,
};
use reactive_values::{Readable, derived_for_kit};

use crate::adaptive::adaptive_overlay;
use crate::calendar::{CalendarContent, CalendarDay};
use crate::calendar_panel::calendar;
use crate::over_everything::{
    KeptFromUnderIt, OnceClosed, ShownByPlatform, UntilClosed, over_everything,
};
use crate::picked_version::{Version, VersionChoice, VersionOnEachPlatform};
use crate::view_tree::{PlatformLeaf, Property, View};

/// What a day picker shows and where it opens from: the month and days of its calendar, the control it opens beside,
/// and whether a key opened it.
///
/// The platform's shows the label and the chosen day of the content, and finds the rest itself.
#[derive(Clone, Debug, PartialEq)]
pub struct DayPickerShown {
    /// What the day is for, the day it opens on, today and the calendar's words.
    pub content: CalendarContent,
    /// The control it opens beside, in the app area.
    pub from: Rect,
    /// Whether a key opened it, so that its focus shows.
    pub by_key: bool,
}

/// The plain functions that make a day picker view's actions: one of the day set, and one of its cancelling.
#[derive(Debug)]
pub struct DayPickerEvents<A> {
    /// The action for the day set, by Set or Return, or by the platform's Done.
    pub set: fn(CalendarDay) -> A,
    /// The action for the picker given up, by Cancel, Escape or a press outside it.
    pub cancelled: fn() -> A,
}

impl<A> Clone for DayPickerEvents<A> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<A> Copy for DayPickerEvents<A> {}

/// The version of a [`day_picker`] wanted on each platform, where its use does not say otherwise: the platform's on an
/// iPhone or an iPad, and the calendar beside its opener elsewhere (ADR 0024).
pub const DAY_PICKER_VERSIONS: VersionOnEachPlatform = VersionOnEachPlatform {
    ios: Version::Platform,
    macos: Version::Drawn,
    linux: Version::Drawn,
};

/// A day picker, which lets a person choose one day.
///
/// It is an adaptive component, which opens the version of [`DAY_PICKER_VERSIONS`] where the host can show it
/// ([`DayPickers::Platform`]). It is the one view of an overlay, which [`View::overlay`] opens in its opener's scope on
/// top of everything. It sends `events.set` or `events.cancelled`, and goes once its opener's value turns false.
///
/// The drawn one is a calendar in a panel beside the control it opened from, over the whole app area, with Cancel and
/// Set (`docs/design/components.md`, "The calendar"). It takes every pointer while it is open, since a press outside it
/// cancels it, and its keys, dims nothing, and leaves the host's text input as it is.
///
/// The platform's lies over everything and draws nothing: the host is handed what it shows, and says how it closed. It
/// keeps all input from what lies under it, and the host's text input stops there.
#[must_use]
pub fn day_picker<A: 'static>(
    shown: impl Property<DayPickerShown>,
    events: DayPickerEvents<A>,
) -> View<A> {
    day_picker_wanting(DAY_PICKER_VERSIONS, shown, events)
}

/// The [`day_picker`] whose use wants the versions `wanted`, such as [`DAY_PICKER_VERSIONS`] with another on one
/// platform.
#[must_use]
pub fn day_picker_wanting<A: 'static>(
    wanted: VersionOnEachPlatform,
    shown: impl Property<DayPickerShown>,
    events: DayPickerEvents<A>,
) -> View<A> {
    let shown = derived_for_kit("day picker shown", move || shown.read_with(Clone::clone));
    adaptive_overlay(
        calendar(shown, events),
        PlatformLeaf {
            choice: VersionChoice {
                wanted,
                host_can_show: |abilities| abilities.day_pickers == DayPickers::Platform,
            },
            leaf: Box::new(move || {
                Some(over_everything(KeptFromUnderIt::AllInput, move |_| {
                    shown.with(|shown| platform_day_picker(&shown.content, events))
                }))
            }),
        },
    )
}

fn platform_day_picker<A: 'static>(
    content: &CalendarContent,
    events: DayPickerEvents<A>,
) -> ShownByPlatform<A> {
    ShownByPlatform {
        service: ServiceRequest::ShowDayPicker(PlatformDayPicker {
            label: content.label.clone(),
            day: DaysSinceEpoch(content.chosen.days_since_epoch()),
        }),
        until_closed: UntilClosed {
            close: HostRequest::CloseDayPicker,
            check_field: None,
            once_closed: Box::new(move |result| OnceClosed {
                actions: vec![match result {
                    ServiceResult::DayPicked(Some(DaysSinceEpoch(days))) => {
                        (events.set)(CalendarDay::from_days_since_epoch(*days))
                    }
                    _ => (events.cancelled)(),
                }],
                shown_again_by: None,
            }),
        },
    }
}
