use geometry::{Point, Rect, Size};
use host_contract::{Key, KeyEvent, KeyState, NamedKey};
use interface_kit::{
    CalendarContent, CalendarDay, CalendarEvents, CalendarShown, CalendarWords, ControlId,
    ControlState, ControlStates, Role, View, Weekday, calendar, column,
};
use reactive_values::{Reactive, Readable, derived};

use crate::controls_app::ControlsAction;
use crate::menu_page::{FILLS_ITS_PARENT, fill_paper, page_button, page_line};

/// Where the calendar page's button lies.
pub const CALENDAR_BUTTON: Rect = Rect::new(Point::new(20.0, 20.0), Size::new(120.0, 28.0));

const DAY_LINE: Point = Point::new(160.0, 25.0);
const BUTTON_LABEL: &str = "Choose Day";
/// The day the calendar page sets at the start.
pub const FIRST_CHOSEN: CalendarDay = CalendarDay {
    year: 2026,
    month: 11,
    day: 10,
};
const TODAY: CalendarDay = CalendarDay {
    year: 2026,
    month: 11,
    day: 22,
};
const WORDS: CalendarWords = CalendarWords {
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

/// The calendar page's values: the day set last, and whether its calendar is open, with whether a key opened it.
#[derive(Clone, Copy, Debug)]
pub struct CalendarPageValues {
    pub day: Reactive<CalendarDay>,
    pub open: Reactive<Option<bool>>,
}

fn day_words(day: CalendarDay) -> String {
    let month = WORDS.months[usize::from(day.month - 1)];
    format!("Day {} {month} {}", day.day, day.year)
}

fn day_calendar(values: CalendarPageValues) -> View<ControlsAction> {
    let CalendarPageValues { day, open } = values;
    let shown = derived("day calendar shown", move || CalendarShown {
        content: CalendarContent {
            id: ControlId::new("day calendar", 0),
            label: "Day".to_owned(),
            chosen: day.get(),
            today: TODAY,
            words: WORDS,
        },
        from: CALENDAR_BUTTON,
        by_key: open.get().unwrap_or(false),
    });
    calendar(
        shown,
        CalendarEvents {
            set: ControlsAction::DaySet,
            cancelled: || ControlsAction::CalendarClosed,
        },
    )
}

fn opens_panel(key: &KeyEvent) -> Option<ControlsAction> {
    let opens = key.state == KeyState::Pressed
        && match &key.key {
            Key::Named(NamedKey::Enter) => true,
            Key::Character(text) => text == " ",
            Key::Named(_) => false,
        };
    opens.then_some(ControlsAction::CalendarOpened { by_key: true })
}

/// The calendar page: a button labelled "Choose Day" whose press, Return or Space opens a calendar labelled "Day"
/// beside it, an overlay of the button, and a line that says which day was set last.
pub fn calendar_page(values: CalendarPageValues) -> View<ControlsAction> {
    let line = derived("day words", move || values.day.with(|day| day_words(*day)));
    column((
        page_button("choose day button", BUTTON_LABEL, CALENDAR_BUTTON)
            .describe(Role::Button, BUTTON_LABEL)
            .describe_states_from(values.open, |open| {
                ControlStates::NONE.with_if(ControlState::Expanded, open.is_some())
            })
            .on_press(ControlsAction::CalendarOpened { by_key: false })
            .overlay(
                values.open.map(Option::is_some),
                "day calendar",
                values,
                day_calendar,
            ),
        page_line("day line", line, DAY_LINE, 220.0),
    ))
    .named("calendar page")
    .style(FILLS_ITS_PARENT)
    .draw(fill_paper)
    .on_key(opens_panel)
}
