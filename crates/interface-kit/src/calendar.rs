use std::collections::HashMap;

use geometry::{Point, Rect, Size};
use host_contract::{
    Key, KeyEvent, KeyState, Modifiers, NamedKey, PointerButton, PointerEvent, PointerId,
    PointerPhase,
};
use text_layout::{Fonts, Paragraph, ParagraphLayout, ParagraphStyle};

use crate::{ControlId, Theme};

mod days;
mod describing;
mod drawing;

pub use describing::CalendarPlace;

/// A day on the calendar, with no time and no time zone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CalendarDay {
    /// The year, as 2026.
    pub year: i32,
    /// The month, from 1 for January.
    pub month: u8,
    /// The day of the month, from 1.
    pub day: u8,
}

/// A day of the week.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Weekday {
    /// Sunday.
    Sunday,
    /// Monday.
    Monday,
    /// Tuesday.
    Tuesday,
    /// Wednesday.
    Wednesday,
    /// Thursday.
    Thursday,
    /// Friday.
    Friday,
    /// Saturday.
    Saturday,
}

impl Weekday {
    /// Every day of the week, from Sunday.
    pub const ALL: [Self; 7] = [
        Self::Sunday,
        Self::Monday,
        Self::Tuesday,
        Self::Wednesday,
        Self::Thursday,
        Self::Friday,
        Self::Saturday,
    ];

    const fn days_after_sunday(self) -> u8 {
        self as u8
    }
}

/// The words a calendar shows, which its user gives: the months' names from January, the weekdays' short names from
/// the first day of the week, and which weekday that is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CalendarWords {
    /// The months' names, from January.
    pub months: [&'static str; 12],
    /// The weekdays' short names, from `week_starts_on`.
    pub weekdays: [&'static str; 7],
    /// The first day of each week.
    pub week_starts_on: Weekday,
}

/// What a calendar is made with: its id, what the day is for, which day is chosen first and which is today, and its
/// words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CalendarContent {
    /// The id it is described with; its days and buttons are its parts.
    pub id: ControlId,
    /// What the day is for, which is its label.
    pub label: String,
    /// The day chosen when it opens, whose month it shows.
    pub chosen: CalendarDay,
    /// Today, which its user says, since the calendar holds no clock.
    pub today: CalendarDay,
    /// Its words.
    pub words: CalendarWords,
}

/// What a calendar did with an event.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CalendarResponse {
    /// The event was the calendar's.
    pub taken: bool,
    /// It looks different, so that a frame is wanted.
    pub redraw: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum CalendarPart {
    PreviousMonth,
    NextMonth,
    Day(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum WordsKind {
    Header,
    Weekday,
    Day,
    Today,
    Chosen,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct PartHold {
    pointer: PointerId,
    part: CalendarPart,
    over: bool,
}

/// One month of days, from which a person chooses one.
///
/// A press and release on a day chooses it, and the arrow keys, Home, End, Page Up and Page Down move the chosen day
/// itself and the month shown with it. Two buttons beside the month show the month before and after.
///
/// It shows six rows of weeks for every month, so that every month is the same height, and leaves out the days of
/// the months before and after. It works out the days by the Gregorian calendar and holds no clock: its user says
/// which day is today.
#[derive(Clone, Debug, PartialEq)]
pub struct Calendar {
    content: CalendarContent,
    shown_month: CalendarDay,
    theme: Theme,
    origin: Point,
    hold: Option<PartHold>,
    laid_out: HashMap<(String, WordsKind), ParagraphLayout>,
}

impl Calendar {
    /// A calendar of `content` in `theme`, showing the chosen day's month, with its corner at the app area's. Its
    /// user lays out its words before it is drawn.
    #[must_use]
    pub fn new(content: CalendarContent, theme: &Theme) -> Self {
        let shown_month = content.chosen.first_of_month_after(0);
        Self {
            content,
            shown_month,
            theme: *theme,
            origin: Point::new(0.0, 0.0),
            hold: None,
            laid_out: HashMap::new(),
        }
    }

    /// The day chosen now.
    #[must_use]
    pub const fn chosen(&self) -> CalendarDay {
        self.content.chosen
    }

    /// How wide and tall it is: seven days across, and its header, its weekdays and six weeks down.
    #[must_use]
    pub fn size(theme: &Theme) -> Size {
        let sizes = theme.sizes;
        let day = f32::from(sizes.calendar_day_size);
        Size::new(
            day * 7.0,
            day.mul_add(
                6.0,
                f32::from(sizes.calendar_header_height + sizes.calendar_weekday_height),
            ),
        )
    }

    /// Puts its top left corner at `origin`.
    pub const fn place(&mut self, origin: Point) {
        self.origin = origin;
    }

    /// Where it lies.
    #[must_use]
    pub fn rect(&self) -> Rect {
        Rect::new(self.origin, Self::size(&self.theme))
    }

    /// Follows the pointer: the part a press holds is filled while the press is over it, and a press and release on
    /// one part chooses its day or shows the month before or after.
    pub fn handle_pointer(&mut self, pointer: &PointerEvent) -> CalendarResponse {
        let looks = (
            self.part_shown_held(),
            self.content.chosen,
            self.shown_month,
        );
        let over = self.part_at(pointer.position);
        let taken = match pointer.phase {
            PointerPhase::Enter | PointerPhase::Move => {
                if let Some(hold) = self.hold_of(pointer.pointer) {
                    hold.over = over == Some(hold.part);
                }
                over.is_some()
            }
            PointerPhase::Down if pointer.button == Some(PointerButton::Primary) => {
                self.hold = over.map(|part| PartHold {
                    pointer: pointer.pointer,
                    part,
                    over: true,
                });
                over.is_some()
            }
            PointerPhase::Up => {
                let held = self.hold_of(pointer.pointer).map(|hold| hold.part);
                if held.is_some() {
                    self.hold = None;
                }
                if let Some(part) = held.filter(|held| Some(*held) == over) {
                    self.press(part);
                }
                held.is_some()
            }
            PointerPhase::Leave => {
                if let Some(hold) = self.hold_of(pointer.pointer) {
                    hold.over = false;
                }
                false
            }
            PointerPhase::Cancel => {
                if self.hold_of(pointer.pointer).is_some() {
                    self.hold = None;
                }
                false
            }
            PointerPhase::Down => {
                self.hold = None;
                false
            }
        };
        CalendarResponse {
            taken,
            redraw: looks
                != (
                    self.part_shown_held(),
                    self.content.chosen,
                    self.shown_month,
                ),
        }
    }

    /// Takes the keys that move the chosen day: Left and Right by a day, Up and Down by a week, Home and End to the
    /// ends of its week, and Page Up and Page Down by a month, kept within the shorter month.
    pub fn handle_key(&mut self, key: &KeyEvent) -> CalendarResponse {
        if key.state != KeyState::Pressed || key.modifiers != Modifiers::NONE {
            return CalendarResponse::default();
        }
        let chosen = self.content.chosen;
        let into_week = i32::from(self.column_of(chosen));
        let moved = match &key.key {
            Key::Named(NamedKey::ArrowLeft) => chosen.after_days(-1),
            Key::Named(NamedKey::ArrowRight) => chosen.after_days(1),
            Key::Named(NamedKey::ArrowUp) => chosen.after_days(-7),
            Key::Named(NamedKey::ArrowDown) => chosen.after_days(7),
            Key::Named(NamedKey::Home) => chosen.after_days(-into_week),
            Key::Named(NamedKey::End) => chosen.after_days(6 - into_week),
            Key::Named(NamedKey::PageUp) => chosen.after_months(-1),
            Key::Named(NamedKey::PageDown) => chosen.after_months(1),
            _ => return CalendarResponse::default(),
        };
        self.content.chosen = moved;
        self.shown_month = moved.first_of_month_after(0);
        CalendarResponse {
            taken: true,
            redraw: moved != chosen,
        }
    }

    fn part_shown_held(&self) -> Option<CalendarPart> {
        self.hold.filter(|hold| hold.over).map(|hold| hold.part)
    }

    fn hold_of(&mut self, pointer: PointerId) -> Option<&mut PartHold> {
        self.hold.as_mut().filter(|hold| hold.pointer == pointer)
    }

    fn press(&mut self, part: CalendarPart) {
        match part {
            CalendarPart::PreviousMonth => {
                self.shown_month = self.shown_month.first_of_month_after(-1);
            }
            CalendarPart::NextMonth => self.shown_month = self.shown_month.first_of_month_after(1),
            CalendarPart::Day(day) => {
                self.content.chosen = CalendarDay {
                    day,
                    ..self.shown_month
                };
            }
        }
    }

    fn column_of(&self, day: CalendarDay) -> u8 {
        (day.weekday().days_after_sunday() + 7
            - self.content.words.week_starts_on.days_after_sunday())
            % 7
    }

    fn month_words(&self) -> String {
        let month = usize::from(self.shown_month.month.saturating_sub(1));
        format!(
            "{} {}",
            self.content.words.months[month], self.shown_month.year
        )
    }

    fn day_words(&self, day: CalendarDay) -> String {
        let month = usize::from(day.month.saturating_sub(1));
        format!(
            "{} {} {}",
            day.day, self.content.words.months[month], day.year
        )
    }

    fn button_rect(&self, part: CalendarPart) -> Rect {
        let header = f32::from(self.theme.sizes.calendar_header_height);
        let right = self.origin.x + Self::size(&self.theme).width;
        let left = match part {
            CalendarPart::PreviousMonth => header.mul_add(-2.0, right),
            _ => right - header,
        };
        Rect::new(Point::new(left, self.origin.y), Size::new(header, header))
    }

    fn day_rect(&self, day: u8) -> Rect {
        let sizes = self.theme.sizes;
        let size = f32::from(sizes.calendar_day_size);
        let place = self.column_of(self.shown_month) + day - 1;
        let (row, column) = (place / 7, place % 7);
        let top = f32::from(sizes.calendar_header_height + sizes.calendar_weekday_height);
        Rect::new(
            Point::new(
                f32::from(column).mul_add(size, self.origin.x),
                f32::from(row).mul_add(size, self.origin.y + top),
            ),
            Size::new(size, size),
        )
    }

    fn part_at(&self, point: Point) -> Option<CalendarPart> {
        [CalendarPart::PreviousMonth, CalendarPart::NextMonth]
            .into_iter()
            .find(|part| self.button_rect(*part).contains(point))
            .or_else(|| {
                (1..=self.shown_month.days_in_its_month())
                    .find(|day| self.day_rect(*day).contains(point))
                    .map(CalendarPart::Day)
            })
    }

    const fn style_of(&self, kind: WordsKind) -> ParagraphStyle {
        let sizes = self.theme.sizes;
        match kind {
            WordsKind::Header => sizes.calendar_header,
            WordsKind::Weekday => sizes.calendar_weekday,
            WordsKind::Day => sizes.calendar_day,
            WordsKind::Chosen => ParagraphStyle {
                weight: 600,
                ..sizes.calendar_day
            },
            WordsKind::Today => ParagraphStyle {
                weight: 700,
                ..sizes.calendar_day
            },
        }
    }

    fn words_wanted(&self) -> Vec<(String, WordsKind)> {
        let mut wanted = vec![(self.month_words(), WordsKind::Header)];
        wanted.extend(
            self.content
                .words
                .weekdays
                .iter()
                .map(|weekday| ((*weekday).to_owned(), WordsKind::Weekday)),
        );
        wanted.extend((1..=31).map(|day: u8| (day.to_string(), WordsKind::Day)));
        for (day, kind) in [
            (self.content.chosen, WordsKind::Chosen),
            (self.content.today, WordsKind::Today),
        ] {
            wanted.push((day.day.to_string(), kind));
        }
        wanted
    }

    /// Lays out the words it shows now that are not laid out yet, which it needs before it is drawn: after it is made
    /// and after an event that changed the month it shows or the day chosen.
    pub fn lay_out_words(&mut self, fonts: &mut Fonts) {
        for key in self.words_wanted() {
            if !self.laid_out.contains_key(&key) {
                let style = self.style_of(key.1);
                let layout = fonts.lay_out_paragraph(Paragraph::plain(&key.0, style), u16::MAX);
                self.laid_out.insert(key, layout);
            }
        }
    }
}
