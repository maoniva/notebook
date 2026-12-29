use host_contract::{DaysSinceEpoch, PlatformDayPicker};
use notebook_model::Time;

use crate::script::launch_time::{days_since_epoch, utc_words};
use crate::script::steps::{ReadStep, Step};
use crate::script::words::Values;

/// A step about a day picker of the platform's: what the person does in it, or an expectation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DayPickerStep {
    /// The person picks a day, by a tap, a swipe to its month or the month and year wheels.
    Picks(DaysSinceEpoch),
    /// The person presses Done.
    PressesDone,
    /// The person presses Cancel, or drags the picker's sheet down until it is gone.
    GivesUp,
    /// The picker with this label is open with this day picked.
    ExpectOpen(PlatformDayPicker),
    /// No picker is open.
    ExpectNone,
}

/// The steps about a day picker of the platform's.
pub const DAY_PICKER_STEPS: &[(&str, ReadStep)] = &[
    ("person picks day", |values| {
        Ok(Step::DayPicker(DayPickerStep::Picks(day(values)?)))
    }),
    ("person presses done in day picker", |_| {
        Ok(Step::DayPicker(DayPickerStep::PressesDone))
    }),
    ("person cancels day picker", |_| {
        Ok(Step::DayPicker(DayPickerStep::GivesUp))
    }),
    ("person drags day picker away", |_| {
        Ok(Step::DayPicker(DayPickerStep::GivesUp))
    }),
    ("expect day picker", |values| {
        let label = values.word("the picker's label in quotes")?.text.clone();
        values.exactly("on")?;
        let day = day(values)?;
        Ok(Step::DayPicker(DayPickerStep::ExpectOpen(
            PlatformDayPicker { label, day },
        )))
    }),
    ("expect no day picker", |_| {
        Ok(Step::DayPicker(DayPickerStep::ExpectNone))
    }),
];

impl DayPickerStep {
    /// Whether the step only checks the picker, so that it changes nothing.
    pub const fn is_expectation(&self) -> bool {
        matches!(self, Self::ExpectOpen(_) | Self::ExpectNone)
    }
}

fn day(values: &mut Values<'_>) -> Result<DaysSinceEpoch, String> {
    let date = values.word("a day as yyyy-mm-dd")?;
    days_since_epoch(&date.text).map(DaysSinceEpoch)
}

/// Checks the open day picker of the platform's against the one a script expects.
///
/// # Errors
///
/// Returns how they differ.
pub fn check_day_picker(
    expected: Option<&PlatformDayPicker>,
    open: Option<&PlatformDayPicker>,
) -> Result<(), String> {
    if expected == open {
        return Ok(());
    }
    Err(format!(
        "expected {}, but the host shows {}",
        said(expected),
        said(open)
    ))
}

fn said(picker: Option<&PlatformDayPicker>) -> String {
    picker.map_or_else(
        || "no day picker".to_owned(),
        |PlatformDayPicker { label, day }| {
            let midnight = Time::from_unix_millis(i64::from(day.0) * 86_400_000);
            let words = utc_words(midnight);
            let date = words.split(' ').next().unwrap_or_default();
            format!("the day picker \"{label}\" on {date}")
        },
    )
}
