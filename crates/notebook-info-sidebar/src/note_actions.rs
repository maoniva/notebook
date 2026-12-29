use geometry::Rect;
use interface_kit::{
    CalendarContent, CalendarDay, CalendarShown, CalendarWords, ControlId, DayPickerShown,
    DialogBody, DialogButton, DialogButtonKind, DialogContent, MenuContent, MenuFrom, MenuItem,
    MenuOpenedBy, MenuShown, Weekday,
};
use notebook_model::{NoteId, Time, TimeZone, date_with_year_words, written_day_with_year_words};

const NOTE_ACTIONS_MENU: ControlId = ControlId::new("note actions menu", 0);
const WRITTEN_DATE_CALENDAR: ControlId = ControlId::new("written date calendar", 0);
const WRITTEN_DATE_DIALOG: ControlId = ControlId::new("written date dialog", 0);
const NOTE_ACTIONS_LABEL: &str = "Note Actions";
const WRITTEN_DATE_LABEL: &str = "Written Date";
const CALENDAR_WORDS: CalendarWords = CalendarWords {
    months: [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ],
    weekdays: ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"],
    week_starts_on: Weekday::Sunday,
};

/// A note's dates, which its actions menu lists and its calendar opens at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoteDates {
    /// When a person began it.
    pub created: Time,
    /// When a person last changed it.
    pub modified: Time,
    /// The day a person says it was written, as days since the Unix epoch, when one is set.
    pub written: Option<i32>,
}

/// Where a note's actions menu or calendar opens from, and when and where it opens.
///
/// It says which note's, below which control, by a key or the pointer, and the wall clock's time when it opened and
/// the time zone, which its dates are read against.
#[derive(Clone, Debug, PartialEq)]
pub struct NoteActionsOpening {
    /// The note.
    pub note: NoteId,
    /// The control it opens from, in the app area: the header's Note Actions button.
    pub from: Rect,
    /// Whether a key opened it.
    pub by_key: bool,
    /// The wall clock's time when it opened.
    pub now: Time,
    /// The time zone its dates are written and its days counted in.
    pub time_zone: TimeZone,
}

/// An item of a note's actions menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteActionsItem {
    /// Set Written Date, which opens the calendar.
    SetWrittenDate,
    /// Clear Written Date.
    ClearWrittenDate,
    /// Delete Note, which moves the note to Recently Deleted, asking first when it holds text.
    DeleteNote,
    /// One of the note's dates, which cannot be chosen.
    Date,
}

/// What shows over a note header's Note Actions button: its menu, the calendar or the platform's day picker of its
/// written day, or a dialog.
///
/// The dialog is the one that sets the written day with a finger where the kit draws it, or the one that asks before the note is
/// deleted.
#[derive(Clone, Debug, PartialEq)]
pub enum NoteActionsShows {
    /// The menu.
    Menu(MenuShown<NoteActionsItem>),
    /// The calendar beside the button.
    Calendar(Box<CalendarShown>),
    /// The platform's day picker over everything.
    DayPicker(DayPickerShown),
    /// A dialog over everything.
    Dialog(DialogContent),
}

impl NoteActionsShows {
    /// Whether a dialog or the platform's day picker shows, which lie over everything, not the menu or the calendar.
    #[must_use]
    pub const fn is_over_everything(&self) -> bool {
        matches!(self, Self::Dialog(_) | Self::DayPicker(_))
    }
}

/// What is open over the Note Actions button of one note's header.
///
/// The menu holds Set Written Date, Clear Written Date while a written day is set, Delete Note, and then, disabled,
/// the note's Created, Written ("None" when unset) and Edited dates in full. The calendar is titled "Written Date",
/// opens at the written day or else the day the note was created, and sets the day chosen when Set is pressed.
#[derive(Clone, Debug, PartialEq)]
pub struct NoteActionsOverlay {
    /// The note whose header's button it opened from.
    pub note: NoteId,
    /// What shows.
    pub shows: NoteActionsShows,
}

impl NoteActionsOverlay {
    /// The actions menu of the note `opening` names, listing `dates`, in words worked out at its now.
    #[must_use]
    pub fn menu(opening: &NoteActionsOpening, dates: NoteDates) -> Self {
        let zone = &opening.time_zone;
        let written_words = dates
            .written
            .map_or_else(|| "None".to_owned(), written_day_with_year_words);
        let mut items = vec![MenuItem::item(
            NoteActionsItem::SetWrittenDate,
            "Set Written Date",
        )];
        if dates.written.is_some() {
            items.push(MenuItem::item(
                NoteActionsItem::ClearWrittenDate,
                "Clear Written Date",
            ));
        }
        items.push(MenuItem::item(NoteActionsItem::DeleteNote, "Delete Note").destructive());
        items.push(MenuItem::Section);
        for (label, words) in [
            ("Created", date_with_year_words(dates.created, zone)),
            ("Written", written_words),
            ("Edited", date_with_year_words(dates.modified, zone)),
        ] {
            items.push(
                MenuItem::item(NoteActionsItem::Date, label)
                    .with_second_line(&words)
                    .enabled(false),
            );
        }
        let content = MenuContent {
            id: NOTE_ACTIONS_MENU,
            label: NOTE_ACTIONS_LABEL.to_owned(),
            items,
        };
        Self {
            note: opening.note,
            shows: NoteActionsShows::Menu(MenuShown {
                content,
                from: MenuFrom::Control(opening.from),
                opened_by: MenuOpenedBy::key_or_press(opening.by_key),
            }),
        }
    }

    /// The calendar of the note `opening` names, beside its button, at its written day or the day it was created,
    /// with today the day of its now, counted in its time zone.
    #[must_use]
    pub fn calendar(opening: &NoteActionsOpening, dates: NoteDates) -> Self {
        Self {
            note: opening.note,
            shows: NoteActionsShows::Calendar(Box::new(CalendarShown {
                content: written_date_calendar(dates, opening.now, &opening.time_zone),
                from: opening.from,
                by_key: opening.by_key,
            })),
        }
    }

    /// The platform's day picker of the note `opening` names, labelled "Written Date", on the day its calendar opens at.
    #[must_use]
    pub fn day_picker(opening: &NoteActionsOpening, dates: NoteDates) -> Self {
        Self {
            note: opening.note,
            shows: NoteActionsShows::DayPicker(DayPickerShown {
                label: WRITTEN_DATE_LABEL.to_owned(),
                day: day_opened_at(dates, &opening.time_zone),
            }),
        }
    }

    /// The calendar of the note `opening` names in a dialog titled "Written Date", with Cancel and Set, as a finger
    /// shows it.
    #[must_use]
    pub fn written_date_dialog(opening: &NoteActionsOpening, dates: NoteDates) -> Self {
        let content = DialogContent {
            id: WRITTEN_DATE_DIALOG,
            title: WRITTEN_DATE_LABEL.to_owned(),
            message: None,
            body: DialogBody::Calendar(Box::new(written_date_calendar(
                dates,
                opening.now,
                &opening.time_zone,
            ))),
            buttons: vec![
                DialogButton {
                    key: WRITTEN_DATE_CANCEL,
                    label: "Cancel".to_owned(),
                    kind: DialogButtonKind::Cancel,
                },
                DialogButton {
                    key: WRITTEN_DATE_SET,
                    label: "Set".to_owned(),
                    kind: DialogButtonKind::Default,
                },
            ],
        };
        Self {
            note: opening.note,
            shows: NoteActionsShows::Dialog(content),
        }
    }
}

/// The key of the written date dialog's Cancel button.
pub const WRITTEN_DATE_CANCEL: u32 = 0;
/// The key of the written date dialog's Set button.
pub const WRITTEN_DATE_SET: u32 = 1;

/// The calendar of a note's written day, titled "Written Date".
///
/// It opens at the written day or the day the note was created, with today the day of `now`, both counted in `zone`,
/// in English with weeks from Sunday (`docs/not-yet.md`).
#[must_use]
pub fn written_date_calendar(dates: NoteDates, now: Time, zone: &TimeZone) -> CalendarContent {
    CalendarContent {
        id: WRITTEN_DATE_CALENDAR,
        label: WRITTEN_DATE_LABEL.to_owned(),
        chosen: day_opened_at(dates, zone),
        today: CalendarDay::from_days_since_epoch(zone.day_of(now)),
        words: CALENDAR_WORDS,
    }
}

fn day_opened_at(dates: NoteDates, zone: &TimeZone) -> CalendarDay {
    let days = dates.written.unwrap_or_else(|| zone.day_of(dates.created));
    CalendarDay::from_days_since_epoch(days)
}
