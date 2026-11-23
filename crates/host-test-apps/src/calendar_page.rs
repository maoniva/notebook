use drawing::{DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use host_contract::{
    HostEvent, HostEventKind, HostRequest, HostTime, Key, KeyEvent, KeyState, NamedKey,
    PointerPhase,
};
use interface_kit::{
    CalendarContent, CalendarDay, CalendarPanel, CalendarPanelOpening, CalendarWords,
    ControlDescription, ControlDescriptions, ControlId, ControlState, ControlStates, Role, Theme,
    Weekday,
};
use text_layout::{Fonts, Paragraph, TextColours};

/// Where the calendar page's button lies.
pub const CALENDAR_BUTTON: Rect = Rect::new(Point::new(20.0, 20.0), Size::new(120.0, 28.0));

const DAY_LINE: Point = Point::new(160.0, 25.0);
const BUTTON_ID: ControlId = ControlId::new("choose day button", 0);
const DAY_LINE_ID: ControlId = ControlId::new("day line", 0);
const BUTTON_LABEL: &str = "Choose Day";
const FIRST_CHOSEN: CalendarDay = CalendarDay {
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

/// The calendar page: a button labelled "Choose Day" that opens a calendar's panel labelled "Day", and a line that
/// says which day was set last.
#[derive(Debug)]
pub struct CalendarPage {
    panel: Option<CalendarPanel>,
    day: CalendarDay,
    theme: Theme,
    within: Rect,
    time: HostTime,
}

impl CalendarPage {
    pub const fn new() -> Self {
        Self {
            panel: None,
            day: FIRST_CHOSEN,
            theme: Theme::LIGHT,
            within: Rect::new(Point::new(0.0, 0.0), Size::new(0.0, 0.0)),
            time: HostTime(std::time::Duration::ZERO),
        }
    }

    pub const fn place(&mut self, within: Rect, theme: &Theme) {
        self.within = within;
        self.theme = *theme;
    }

    /// Takes an event, and says whether it was its own and whether it looks different.
    pub fn handle_event(&mut self, event: &HostEvent, fonts: &mut Fonts) -> (bool, bool) {
        self.time = event.time;
        if let Some(panel) = self.panel.as_mut().filter(|panel| panel.is_open()) {
            let response = panel.handle_event(event, fonts);
            if let Some(day) = response.set {
                self.day = day;
            }
            return (response.taken, response.redraw);
        }
        let opens = match &event.kind {
            HostEventKind::Key(key) => opens_panel(key).then_some(true),
            HostEventKind::Pointer(pointer)
                if pointer.phase == PointerPhase::Down
                    && CALENDAR_BUTTON.contains(pointer.position) =>
            {
                Some(false)
            }
            _ => None,
        };
        let Some(by_key) = opens else {
            return (false, false);
        };
        self.panel = Some(CalendarPanel::open(
            CalendarContent {
                id: ControlId::new("day calendar", 0),
                label: "Day".to_owned(),
                chosen: self.day,
                today: TODAY,
                words: WORDS,
            },
            CalendarPanelOpening {
                from: CALENDAR_BUTTON,
                within: self.within,
                by_key,
                time: self.time,
            },
            self.theme,
            fonts,
        ));
        (true, true)
    }

    pub fn advance(&mut self, time: HostTime) {
        self.time = time;
        if self.panel.as_ref().is_some_and(|panel| panel.is_gone(time)) {
            self.panel = None;
        }
    }

    pub fn contains(&self, point: Point) -> bool {
        CALENDAR_BUTTON.contains(point)
            || self
                .panel
                .as_ref()
                .is_some_and(|panel| panel.contains(point))
    }

    pub fn drain_requests(&self, requests: &mut Vec<HostRequest>) {
        if let Some(panel) = self.panel.as_ref() {
            panel.drain_requests(self.time, requests);
        }
    }

    fn day_words(&self) -> String {
        let month = WORDS.months[usize::from(self.day.month - 1)];
        format!("Day {} {month} {}", self.day.day, self.day.year)
    }

    pub fn draw(&self, fonts: &mut Fonts, display_list: &mut DisplayList) {
        let theme = &self.theme;
        display_list.push(DisplayItem::FillRoundedRect {
            rect: CALENDAR_BUTTON,
            corner_radius: f32::from(theme.sizes.menu_highlight_corner_radius),
            colour: theme.on_fill,
        });
        let colours = TextColours {
            ink: theme.ink,
            highlight: theme.label_highlight,
        };
        let style = theme.sizes.menu_item;
        let label = fonts.lay_out_paragraph(Paragraph::plain(BUTTON_LABEL, style), u16::MAX);
        label.draw(
            Point::new(
                CALENDAR_BUTTON.origin.x + 10.0,
                CALENDAR_BUTTON.origin.y + 5.0,
            ),
            colours,
            display_list,
        );
        let day = fonts.lay_out_paragraph(Paragraph::plain(&self.day_words(), style), u16::MAX);
        day.draw(DAY_LINE, colours, display_list);
        if let Some(panel) = self.panel.as_ref() {
            panel.draw(self.time, display_list);
        }
    }

    pub fn describe(&self, descriptions: &mut ControlDescriptions) {
        let expanded = self.panel.as_ref().is_some_and(CalendarPanel::is_open);
        descriptions.push(ControlDescription {
            id: BUTTON_ID,
            parent: None,
            role: Role::Button,
            label: BUTTON_LABEL.to_owned(),
            value: None,
            rect: CALENDAR_BUTTON,
            states: ControlStates::NONE.with_if(ControlState::Expanded, expanded),
            place_in_set: None,
            problem: None,
        });
        descriptions.push(ControlDescription {
            id: DAY_LINE_ID,
            parent: None,
            role: Role::Text,
            label: self.day_words(),
            value: None,
            rect: Rect::new(DAY_LINE, Size::new(220.0, 18.0)),
            states: ControlStates::NONE,
            place_in_set: None,
            problem: None,
        });
        if let Some(panel) = self.panel.as_ref() {
            panel.describe(Some(BUTTON_ID), descriptions);
        }
    }
}

fn opens_panel(key: &KeyEvent) -> bool {
    key.state == KeyState::Pressed
        && match &key.key {
            Key::Named(NamedKey::Enter) => true,
            Key::Character(text) => text == " ",
            Key::Named(_) => false,
        }
}
