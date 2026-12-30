use host_contract::{DaysSinceEpoch, EventOutcome, PlatformDayPicker};

use crate::script::launch_time::{date_words, days_since_epoch};
use crate::script::script_host::platform_menus_and_sheets::PlatformMenusAndSheetsHost;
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

/// Takes a step about a day picker of the platform's on `host`, and keeps in `last_outcome` what the app made of a
/// step that closes the picker.
///
/// # Errors
///
/// Returns that no day picker is open for the person to use, or how the open one differs from the one expected.
pub fn take_day_picker_step<H: PlatformMenusAndSheetsHost + ?Sized>(
    host: &mut H,
    step: &DayPickerStep,
    last_outcome: &mut Option<EventOutcome>,
) -> Result<(), String> {
    let open = host.platform_day_picker();
    match step {
        DayPickerStep::ExpectOpen(expected) => check_day_picker(Some(expected), open)?,
        DayPickerStep::ExpectNone => check_day_picker(None, open)?,
        _ if open.is_none() => {
            return Err(
                "expected a day picker for the person to use, but the host shows none".to_owned(),
            );
        }
        DayPickerStep::Picks(day) => host.pick_platform_day(*day)?,
        DayPickerStep::PressesDone => {
            *last_outcome = Some(host.press_done_in_platform_day_picker()?);
        }
        DayPickerStep::GivesUp => *last_outcome = Some(host.give_up_platform_day_picker()?),
    }
    Ok(())
}

fn check_day_picker(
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
            format!(
                "the day picker \"{label}\" on {}",
                date_words(i64::from(day.0))
            )
        },
    )
}
