/// A day as how many days after 1 January 1970 it is by the Gregorian calendar, below 0 for one before it, with no time
/// and no time zone.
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
