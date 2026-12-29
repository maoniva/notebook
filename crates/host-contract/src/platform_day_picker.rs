/// A day of the Gregorian calendar, with no time and no time zone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DaysSinceEpoch(pub i32);

/// A picker of one day the app hands the host for the platform to show
/// ([`ServiceRequest::ShowDayPicker`](crate::ServiceRequest::ShowDayPicker)). Any day can be picked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlatformDayPicker {
    /// What the day is for.
    pub label: String,
    /// The day it opens on, picked already, whose month it shows.
    pub day: DaysSinceEpoch,
}
