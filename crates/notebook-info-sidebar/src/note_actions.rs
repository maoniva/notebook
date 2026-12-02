use drawing::DisplayList;
use geometry::{Point, Rect};
use host_contract::{HostEvent, HostRequest, HostTime};
use interface_kit::{
    CalendarContent, CalendarDay, CalendarPanel, CalendarPanelOpening, CalendarWords,
    ControlDescriptions, ControlId, Menu, MenuContent, MenuFrom, MenuItem, MenuOpening, Theme,
    Weekday,
};
use notebook_model::{NoteId, Time};
use text_layout::Fonts;

use crate::dates::{date_with_year_words, written_day_words};

const MILLIS_IN_A_DAY: i64 = 86_400_000;
const NOTE_ACTIONS_MENU: ControlId = ControlId::new("note actions menu", 0);
const WRITTEN_DATE_CALENDAR: ControlId = ControlId::new("written date calendar", 0);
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

/// Where a note's actions menu or calendar opens from: which note's, below which control, inside which room, by a
/// key or the pointer, and when.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoteActionsOpening {
    /// The note.
    pub note: NoteId,
    /// The control it opens from: the header's Note Actions button.
    pub from: Rect,
    /// The room it stays inside.
    pub within: Rect,
    /// Whether a key opened it.
    pub by_key: bool,
    /// When it opened.
    pub time: HostTime,
    /// The wall clock's time when it opened, which its dates are read against.
    pub now: Time,
    /// The theme it is drawn in.
    pub theme: Theme,
}

/// What a person chose of a note's actions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteActionsChoice {
    /// Set Written Date, which opens the calendar.
    SetWrittenDate,
    /// Clear Written Date.
    ClearWrittenDate,
    /// The calendar's Set, with the day chosen, as days since the Unix epoch.
    WrittenDaySet(i32),
    /// Delete Note, which moves the note to Recently Deleted, asking first when it holds text.
    DeleteNote,
}

/// What a note's open actions menu or calendar did with an event.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NoteActionsResponse {
    /// The event was theirs, so nothing under them takes it.
    pub taken: bool,
    /// They look different, so that a frame is wanted.
    pub redraw: bool,
    /// What the person chose, and for which note.
    pub choice: Option<(NoteId, NoteActionsChoice)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NoteActionsItem {
    SetWrittenDate,
    ClearWrittenDate,
    DeleteNote,
    Date,
}

/// The menu that a note header's Note Actions button opens, and the calendar its Set Written Date opens, one at a
/// time.
///
/// The menu holds Set Written Date, Clear Written Date while a written day is set, Delete Note, and then, disabled, the note's
/// Created, Written ("None" when unset) and Edited dates in full. The calendar is titled "Written Date", opens at
/// the written day or else the day the note was created, and gives the day chosen when Set is pressed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NoteActions {
    menu: Option<(NoteId, Menu<NoteActionsItem>)>,
    calendar: Option<(NoteId, CalendarPanel)>,
}

impl NoteActions {
    /// Opens the actions menu of the note `opening` names, listing `dates`, in words worked out at its now.
    pub fn open_menu(&mut self, opening: NoteActionsOpening, dates: NoteDates, fonts: &mut Fonts) {
        let NoteActionsOpening { now, theme, .. } = opening;
        let written_words = dates.written.map_or_else(
            || "None".to_owned(),
            |day| written_day_words(day, now, true),
        );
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
            ("Created", date_with_year_words(dates.created)),
            ("Written", written_words),
            ("Edited", date_with_year_words(dates.modified)),
        ] {
            items.push(
                MenuItem::item(NoteActionsItem::Date, label)
                    .with_second_line(&words)
                    .enabled(false),
            );
        }
        let menu = Menu::open(
            MenuContent {
                id: NOTE_ACTIONS_MENU,
                label: NOTE_ACTIONS_LABEL.to_owned(),
                items,
            },
            MenuOpening {
                from: MenuFrom::Control(opening.from),
                within: opening.within,
                by_key: opening.by_key,
                time: opening.time,
            },
            theme,
            fonts,
        );
        self.menu = Some((opening.note, menu));
    }

    /// Opens the calendar of the note `opening` names, at its written day or the day it was created, with today the
    /// day of its now, counted in UTC (`docs/not-yet.md`).
    pub fn open_calendar(
        &mut self,
        opening: NoteActionsOpening,
        dates: NoteDates,
        fonts: &mut Fonts,
    ) {
        let NoteActionsOpening { now, theme, .. } = opening;
        let panel = CalendarPanel::open(
            written_date_calendar(dates, now),
            CalendarPanelOpening {
                from: opening.from,
                within: opening.within,
                by_key: opening.by_key,
                time: opening.time,
            },
            theme,
            fonts,
        );
        self.calendar = Some((opening.note, panel));
    }

    /// The note whose actions menu or calendar is open.
    #[must_use]
    pub fn open_for(&self) -> Option<NoteId> {
        self.menu
            .as_ref()
            .filter(|(_, menu)| menu.is_open())
            .map(|(note, _)| *note)
            .or_else(|| {
                self.calendar
                    .as_ref()
                    .filter(|(_, panel)| panel.is_open())
                    .map(|(note, _)| *note)
            })
    }

    /// Takes an event while the menu or the calendar is open, which is offered every event first.
    pub fn take_event(
        &mut self,
        event: &HostEvent,
        fonts: &mut Fonts,
    ) -> Option<NoteActionsResponse> {
        if let Some((note, menu)) = self.menu.as_mut().filter(|(_, menu)| menu.is_open()) {
            let response = menu.handle_event(event);
            let choice = match response.chosen {
                Some(NoteActionsItem::SetWrittenDate) => Some(NoteActionsChoice::SetWrittenDate),
                Some(NoteActionsItem::ClearWrittenDate) => {
                    Some(NoteActionsChoice::ClearWrittenDate)
                }
                Some(NoteActionsItem::DeleteNote) => Some(NoteActionsChoice::DeleteNote),
                Some(NoteActionsItem::Date) | None => None,
            };
            return Some(NoteActionsResponse {
                taken: response.taken,
                redraw: response.redraw,
                choice: choice.map(|choice| (*note, choice)),
            });
        }
        let (note, panel) = self
            .calendar
            .as_mut()
            .filter(|(_, panel)| panel.is_open())?;
        let response = panel.handle_event(event, fonts);
        Some(NoteActionsResponse {
            taken: response.taken,
            redraw: response.redraw,
            choice: response.set.map(|day| {
                (
                    *note,
                    NoteActionsChoice::WrittenDaySet(day.days_since_epoch()),
                )
            }),
        })
    }

    /// Closes the menu and the calendar at `time`, and says whether one was open.
    pub fn close(&mut self, time: HostTime) -> bool {
        let menu = self.menu.as_mut().filter(|(_, menu)| menu.is_open());
        let menu_closed = menu.map(|(_, menu)| menu.close(time)).is_some();
        let panel = self.calendar.as_mut().filter(|(_, panel)| panel.is_open());
        let panel_closed = panel.map(|(_, panel)| panel.close(time)).is_some();
        menu_closed || panel_closed
    }

    /// Moves them on to `time`, and lets go of one that has gone.
    pub fn advance(&mut self, time: HostTime) {
        if let Some((_, menu)) = self.menu.as_mut() {
            menu.advance(time);
        }
        if self
            .menu
            .as_ref()
            .is_some_and(|(_, menu)| menu.is_gone(time))
        {
            self.menu = None;
        }
        if self
            .calendar
            .as_ref()
            .is_some_and(|(_, panel)| panel.is_gone(time))
        {
            self.calendar = None;
        }
    }

    /// What they ask of the host at `time`.
    pub fn drain_requests(&mut self, time: HostTime, requests: &mut Vec<HostRequest>) {
        if let Some((_, menu)) = self.menu.as_mut() {
            menu.drain_requests(time, requests);
        }
        if let Some((_, panel)) = self.calendar.as_ref() {
            panel.drain_requests(time, requests);
        }
    }

    /// Whether `point` lies on the open menu or calendar.
    #[must_use]
    pub fn contains(&self, point: Point) -> bool {
        self.menu
            .as_ref()
            .is_some_and(|(_, menu)| menu.contains(point))
            || self
                .calendar
                .as_ref()
                .is_some_and(|(_, panel)| panel.contains(point))
    }

    /// Adds them to a display list as they look at `time`, over everything else.
    pub fn draw(&self, time: HostTime, display_list: &mut DisplayList) {
        if let Some((_, menu)) = self.menu.as_ref() {
            menu.draw(time, display_list);
        }
        if let Some((_, panel)) = self.calendar.as_ref() {
            panel.draw(time, display_list);
        }
    }

    /// Adds the open menu or calendar inside the control `button_of` names for its note: its Note Actions button.
    pub fn describe(
        &self,
        button_of: impl Fn(NoteId) -> Option<ControlId>,
        descriptions: &mut ControlDescriptions,
    ) {
        if let Some((note, menu)) = self.menu.as_ref() {
            menu.describe(button_of(*note), descriptions);
        }
        if let Some((note, panel)) = self.calendar.as_ref() {
            panel.describe(button_of(*note), descriptions);
        }
    }
}

/// The calendar of a note's written day, titled "Written Date".
///
/// It opens at the written day or the day the note was created, with today the day of `now`, counted in UTC, in
/// English with weeks from Sunday (`docs/not-yet.md`).
#[must_use]
pub fn written_date_calendar(dates: NoteDates, now: Time) -> CalendarContent {
    let chosen = dates.written.unwrap_or_else(|| day_of(dates.created));
    CalendarContent {
        id: WRITTEN_DATE_CALENDAR,
        label: WRITTEN_DATE_LABEL.to_owned(),
        chosen: CalendarDay::from_days_since_epoch(chosen),
        today: CalendarDay::from_days_since_epoch(day_of(now)),
        words: CALENDAR_WORDS,
    }
}

fn day_of(time: Time) -> i32 {
    i32::try_from(time.unix_millis().div_euclid(MILLIS_IN_A_DAY)).unwrap_or(0)
}
