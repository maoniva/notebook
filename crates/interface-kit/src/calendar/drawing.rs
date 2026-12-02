use drawing::{DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use text_layout::TextColours;

use super::{Calendar, CalendarDay, CalendarPart, WordsKind};
use crate::outline::rounded_path;
use crate::{Picture, PictureStep};

const CHEVRON_LEFT: Picture = Picture {
    steps: &[
        PictureStep::MoveTo(15.0, 6.0),
        PictureStep::LineTo(9.0, 12.0),
        PictureStep::LineTo(15.0, 18.0),
    ],
};

const CHEVRON_RIGHT: Picture = Picture {
    steps: &[
        PictureStep::MoveTo(9.0, 6.0),
        PictureStep::LineTo(15.0, 12.0),
        PictureStep::LineTo(9.0, 18.0),
    ],
};

impl Calendar {
    /// Adds it to a display list: its month and year, the buttons that show the month before and after, the
    /// weekdays, and its days, the chosen one in a filled circle, today's ringed, and the one under the mouse on a
    /// lighter circle.
    pub fn draw(&self, display_list: &mut DisplayList) {
        self.draw_header(display_list);
        self.draw_weekdays(display_list);
        for day in 1..=self.shown_month.days_in_its_month() {
            self.draw_day(day, display_list);
        }
    }

    const fn colours(&self, ink: drawing::Colour) -> TextColours {
        TextColours {
            ink,
            highlight: self.theme.label_highlight,
        }
    }

    fn draw_header(&self, display_list: &mut DisplayList) {
        let sizes = self.theme.sizes;
        let header = f32::from(sizes.calendar_header_height);
        if let Some(month) = self.laid_out.get(&(self.month_words(), WordsKind::Header)) {
            let line = f32::from(sizes.calendar_header.line_height);
            month.draw(
                Point::new(
                    self.origin.x,
                    crate::centring::centred_start(self.origin.y, header, line),
                ),
                self.colours(self.theme.ink),
                display_list,
            );
        }
        for (part, picture) in [
            (CalendarPart::PreviousMonth, CHEVRON_LEFT),
            (CalendarPart::NextMonth, CHEVRON_RIGHT),
        ] {
            let rect = self.button_rect(part);
            if self.hovered == Some(part) || self.held == Some(part) {
                let fill = if self.held == Some(part) {
                    self.theme.held_fill
                } else {
                    self.theme.hovered_fill
                };
                display_list.push(DisplayItem::FillRoundedRect {
                    rect,
                    corner_radius: f32::from(sizes.menu_highlight_corner_radius),
                    colour: fill,
                });
            }
            let picture_size = f32::from(sizes.picture_size);
            let inset = (header - picture_size) / 2.0;
            picture.draw(
                Rect::new(
                    Point::new(rect.origin.x + inset, rect.origin.y + inset),
                    Size::new(picture_size, picture_size),
                ),
                self.theme.ink,
                display_list,
            );
        }
    }

    fn draw_weekdays(&self, display_list: &mut DisplayList) {
        let sizes = self.theme.sizes;
        let day = f32::from(sizes.calendar_day_size);
        let top = self.origin.y + f32::from(sizes.calendar_header_height);
        let room = f32::from(sizes.calendar_weekday_height);
        let line = f32::from(sizes.calendar_weekday.line_height);
        for (column, weekday) in self.content.words.weekdays.iter().enumerate() {
            let Some(words) = self
                .laid_out
                .get(&((*weekday).to_owned(), WordsKind::Weekday))
            else {
                continue;
            };
            let left = f32::from(u8::try_from(column).unwrap_or(0)).mul_add(day, self.origin.x)
                + (day - words.width()) / 2.0;
            words.draw(
                Point::new(
                    left.round(),
                    crate::centring::centred_start(top, room, line),
                ),
                self.colours(self.theme.secondary_ink),
                display_list,
            );
        }
    }

    fn draw_day(&self, day: u8, display_list: &mut DisplayList) {
        let theme = &self.theme;
        let rect = self.day_rect(day);
        let this_day = CalendarDay {
            day,
            ..self.shown_month
        };
        let chosen = this_day == self.content.chosen;
        let today = this_day == self.content.today;
        let circle_size = f32::from(theme.sizes.calendar_circle_size);
        let circle = Rect::new(
            Point::new(
                rect.origin.x + (rect.size.width - circle_size) / 2.0,
                rect.origin.y + (rect.size.height - circle_size) / 2.0,
            ),
            Size::new(circle_size, circle_size),
        );
        let hovered = self.hovered == Some(CalendarPart::Day(day));
        if chosen || hovered {
            display_list.push(DisplayItem::FillRoundedRect {
                rect: circle,
                corner_radius: circle_size / 2.0,
                colour: if chosen {
                    theme.ink
                } else {
                    theme.hovered_fill
                },
            });
        }
        if today && !chosen {
            let inset = Rect::new(
                Point::new(circle.origin.x + 0.5, circle.origin.y + 0.5),
                Size::new(circle_size - 1.0, circle_size - 1.0),
            );
            display_list.push(DisplayItem::StrokePath {
                path: rounded_path(inset, (circle_size - 1.0) / 2.0),
                width: 1.0,
                colour: theme.ink,
            });
        }
        let kind = match (chosen, today) {
            (true, _) => WordsKind::Chosen,
            (false, true) => WordsKind::Today,
            (false, false) => WordsKind::Day,
        };
        let Some(words) = self.laid_out.get(&(day.to_string(), kind)) else {
            return;
        };
        let line = f32::from(theme.sizes.calendar_day.line_height);
        let ink = if chosen { theme.panel_fill } else { theme.ink };
        words.draw(
            Point::new(
                crate::centring::centred_start(rect.origin.x, rect.size.width, words.width()),
                crate::centring::centred_start(rect.origin.y, rect.size.height, line),
            ),
            self.colours(ink),
            display_list,
        );
    }
}
