use geometry::{Point, Rect, Size};
use host_contract::{Key, KeyEvent, KeyState, NamedKey};
use interface_kit::{
    CalendarContent, CalendarDay, CalendarWords, ControlId, ControlState, ControlStates,
    DAY_PICKER_VERSIONS, DayPickerEvents, DayPickerShown, Role, VersionOnEachPlatform, View,
    Weekday, column, day_picker_wanting,
};
use reactive_values::{Reactive, Readable, derived};

use crate::controls_app::ControlsAction;
use crate::menu_page::{FILLS_ITS_PARENT, fill_paper, page_button, page_line};

/// Where the calendar page's button lies.
pub const CALENDAR_BUTTON: Rect = Rect::new(Point::new(20.0, 20.0), Size::new(120.0, 28.0));

/// Where the calendar page's button lies whose day picker is the kit's calendar on an iPhone too.
pub const OUR_CALENDAR_BUTTON: Rect = Rect::new(Point::new(20.0, 60.0), Size::new(120.0, 28.0));

const OURS_ON_IOS: VersionOnEachPlatform = DAY_PICKER_VERSIONS.with_ours_on_ios();
const DAY_LINE: Point = Point::new(160.0, 25.0);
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

/// A button of the calendar page, which opens a day picker beside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DayButton {
    /// The one labelled "Choose Day".
    ChooseDay,
    /// The one labelled "Our Choose Day", whose day picker is the kit's calendar on an iPhone too.
    OurChooseDay,
}

/// The calendar page's open day picker, and whether a key opened it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpenDayPicker {
    /// The button it opened from.
    pub button: DayButton,
    /// Whether a key opened it.
    pub by_key: bool,
}

/// The calendar page's values: the day set last, and its open day picker.
#[derive(Clone, Copy, Debug)]
pub struct CalendarPageValues {
    pub day: Reactive<CalendarDay>,
    pub open: Reactive<Option<OpenDayPicker>>,
}

#[derive(Clone, Copy)]
struct DayPickerProps {
    wanted: VersionOnEachPlatform,
    from: Rect,
    values: CalendarPageValues,
}

fn day_words(day: CalendarDay) -> String {
    let month = WORDS.months[usize::from(day.month - 1)];
    format!("Day {} {month} {}", day.day, day.year)
}

fn chosen_day_picker(props: DayPickerProps) -> View<ControlsAction> {
    let DayPickerProps {
        wanted,
        from,
        values: CalendarPageValues { day, open },
    } = props;
    let shown = derived("day picker shown", move || DayPickerShown {
        content: CalendarContent {
            id: ControlId::new("day calendar", 0),
            label: "Day".to_owned(),
            chosen: day.get(),
            today: TODAY,
            words: WORDS,
        },
        from,
        by_key: open.get().is_some_and(|open| open.by_key),
    });
    day_picker_wanting(
        wanted,
        shown,
        DayPickerEvents {
            set: ControlsAction::DaySet,
            cancelled: || ControlsAction::DayPickerClosed,
        },
    )
}

fn opens_day_picker(key: &KeyEvent) -> Option<ControlsAction> {
    let opens = key.state == KeyState::Pressed
        && match &key.key {
            Key::Named(NamedKey::Enter) => true,
            Key::Character(text) => text == " ",
            Key::Named(_) => false,
        };
    opens.then_some(ControlsAction::DayPickerOpened(OpenDayPicker {
        button: DayButton::ChooseDay,
        by_key: true,
    }))
}

fn day_button(
    button: DayButton,
    name: &'static str,
    label: &'static str,
    props: DayPickerProps,
) -> View<ControlsAction> {
    let open = props.values.open;
    let open_here = derived("day picker open", move || {
        open.get().is_some_and(|open| open.button == button)
    });
    page_button(name, label, props.from)
        .describe(Role::Button, label)
        .describe_states_from(open_here, |open| {
            ControlStates::NONE.with_if(ControlState::Expanded, *open)
        })
        .on_press(ControlsAction::DayPickerOpened(OpenDayPicker {
            button,
            by_key: false,
        }))
        .overlay(open_here, "day picker", props, chosen_day_picker)
}

/// The calendar page: a button labelled "Choose Day" whose press, Return or Space opens a day picker labelled "Day", an
/// overlay of the button, another whose press opens the kit's calendar on an iPhone too, and a line that says which day
/// was set last.
pub fn calendar_page(values: CalendarPageValues) -> View<ControlsAction> {
    let line = derived("day words", move || values.day.with(|day| day_words(*day)));
    column((
        day_button(
            DayButton::ChooseDay,
            "choose day button",
            "Choose Day",
            DayPickerProps {
                wanted: DAY_PICKER_VERSIONS,
                from: CALENDAR_BUTTON,
                values,
            },
        ),
        day_button(
            DayButton::OurChooseDay,
            "our choose day button",
            "Our Choose Day",
            DayPickerProps {
                wanted: OURS_ON_IOS,
                from: OUR_CALENDAR_BUTTON,
                values,
            },
        ),
        page_line("day line", line, DAY_LINE, 220.0),
    ))
    .named("calendar page")
    .style(FILLS_ITS_PARENT)
    .draw(fill_paper)
    .on_key(opens_day_picker)
}
