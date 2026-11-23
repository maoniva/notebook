use drawing::{Colour, DisplayItem, DisplayList, Path, PathStep};
use geometry::{Point, Rect, Size};
use text_layout::TextColours;

use super::{BuiltRow, List};

const QUARTER_CIRCLE_CONTROL: f32 = 0.552_284_8;

impl List {
    /// Adds what shows of it to a display list, clipped to where it shows: each row on screen that its user gave,
    /// filled while the pointer is over it or holds it, with a ring for the row the keys are on, and the marked row
    /// with a border open on its trailing side that flares into the list's trailing edge, over the hairline its user
    /// draws there, which it covers with `paper` beside the row. A row asked for and not given is left as paper.
    pub fn draw(&self, paper: Colour, display_list: &mut DisplayList) {
        let Some(visible) = self.visible() else {
            return;
        };
        let mut items = DisplayList::new();
        for row in self.rows_wanted() {
            let mut row_items = DisplayList::new();
            self.draw_row(row, paper, &mut row_items);
            self.push_glided(row, row_items, &mut items);
        }
        display_list.push(DisplayItem::Clip {
            rect: visible,
            corner_radius: 0.0,
            items,
        });
    }

    fn draw_row(&self, row: usize, paper: Colour, items: &mut DisplayList) {
        let Some(rect) = self.row_rect(row) else {
            return;
        };
        let marked = self.marked == Some(row);
        if marked {
            self.draw_marked_border(rect, paper, items);
        }
        self.draw_swipe_picture(row, rect, items);
        let rect = self.moved_by_swipe(row, rect);
        if !marked {
            self.draw_row_fill(row, rect, items);
        }
        if self.focused && self.keys_on == Some(row) {
            let ring = f32::from(self.theme.sizes.focus_ring_width);
            items.push(DisplayItem::StrokePath {
                path: rounded_path(inset(rect, ring / 2.0), self.corner_radius()),
                width: ring,
                colour: self.theme.focus_ring,
            });
        }
        if let Some(built) = self.built.get(&row) {
            self.draw_lines(built, (rect, marked), items);
        }
        self.draw_actions(row, items);
    }

    fn push_glided(&self, row: usize, row_items: DisplayList, items: &mut DisplayList) {
        let below = self.glide_below(row);
        if below <= 0.0 {
            for item in row_items.items() {
                items.push(item.clone());
            }
            return;
        }
        let shown = (1.0 - below).clamp(0.0, 1.0) * f64::from(u8::MAX);
        items.push(DisplayItem::Faded {
            opacity: whole_255ths(shown),
            items: row_items,
        });
    }

    fn corner_radius(&self) -> f32 {
        f32::from(self.theme.sizes.list_marked_corner_radius)
    }

    fn draw_row_fill(&self, row: usize, rect: Rect, items: &mut DisplayList) {
        let held = self
            .held
            .filter(|held| held.row == row && held.pointer_over && held.action.is_none());
        let colour = if held.is_some() {
            self.theme.held_fill
        } else if self.hovered == Some(row) {
            self.theme.hovered_fill
        } else {
            return;
        };
        items.push(DisplayItem::FillRoundedRect {
            rect,
            corner_radius: self.corner_radius(),
            colour,
        });
    }

    fn draw_lines(&self, built: &BuiltRow, (rect, marked): (Rect, bool), items: &mut DisplayList) {
        let sizes = self.theme.sizes;
        let left = rect.origin.x + f32::from(sizes.list_line_inset);
        let first_top = rect.origin.y + f32::from(sizes.list_line_top);
        let first = if marked {
            &built.first_line_marked
        } else {
            &built.first_line
        };
        let colours = |ink| TextColours {
            ink,
            highlight: self.theme.label_highlight,
        };
        first.draw(Point::new(left, first_top), colours(self.theme.ink), items);
        if let Some(second) = built.second_line.as_ref() {
            let second_top = first_top
                + f32::from(sizes.list_first_line.line_height)
                + f32::from(sizes.list_line_gap);
            second.draw(
                Point::new(left, second_top),
                colours(self.theme.secondary_ink),
                items,
            );
        }
    }

    fn draw_marked_border(&self, rect: Rect, paper: Colour, items: &mut DisplayList) {
        let Some(place) = self.place else {
            return;
        };
        let radius = self.corner_radius();
        let edge = f32::from(self.theme.sizes.row_edge_width);
        let trailing = place.region.origin.x + place.region.size.width;
        items.push(DisplayItem::FillRect {
            rect: Rect::new(
                Point::new(trailing - edge, rect.origin.y - radius),
                Size::new(edge, radius.mul_add(2.0, rect.size.height)),
            ),
            colour: paper,
        });
        let tab = Rect::new(
            Point::new(rect.origin.x + edge / 2.0, rect.origin.y + edge / 2.0),
            Size::new(
                trailing - edge / 2.0 - (rect.origin.x + edge / 2.0),
                rect.size.height - edge,
            ),
        );
        items.push(DisplayItem::StrokePath {
            path: tab_path(tab, radius),
            width: edge,
            colour: self.theme.row_edge,
        });
    }
}

pub fn inset(rect: Rect, by: f32) -> Rect {
    Rect::new(
        Point::new(rect.origin.x + by, rect.origin.y + by),
        Size::new(
            by.mul_add(-2.0, rect.size.width),
            by.mul_add(-2.0, rect.size.height),
        ),
    )
}

/// The outline of `rect` with its corners rounded to quarter circles of `radius`, for a pen to follow.
#[must_use]
pub fn rounded_path(rect: Rect, radius: f32) -> Path {
    let (left, top) = (rect.origin.x, rect.origin.y);
    let (right, bottom) = (left + rect.size.width, top + rect.size.height);
    let pull = radius * (1.0 - QUARTER_CIRCLE_CONTROL);
    Path::new(vec![
        PathStep::MoveTo(Point::new(left + radius, top)),
        PathStep::LineTo(Point::new(right - radius, top)),
        PathStep::CubicTo(
            Point::new(right - pull, top),
            Point::new(right, top + pull),
            Point::new(right, top + radius),
        ),
        PathStep::LineTo(Point::new(right, bottom - radius)),
        PathStep::CubicTo(
            Point::new(right, bottom - pull),
            Point::new(right - pull, bottom),
            Point::new(right - radius, bottom),
        ),
        PathStep::LineTo(Point::new(left + radius, bottom)),
        PathStep::CubicTo(
            Point::new(left + pull, bottom),
            Point::new(left, bottom - pull),
            Point::new(left, bottom - radius),
        ),
        PathStep::LineTo(Point::new(left, top + radius)),
        PathStep::CubicTo(
            Point::new(left, top + pull),
            Point::new(left + pull, top),
            Point::new(left + radius, top),
        ),
    ])
}

fn tab_path(tab: Rect, radius: f32) -> Path {
    let (left, top) = (tab.origin.x, tab.origin.y);
    let (trailing, bottom) = (left + tab.size.width, top + tab.size.height);
    let pull = radius * (1.0 - QUARTER_CIRCLE_CONTROL);
    let reach = radius * QUARTER_CIRCLE_CONTROL;
    Path::new(vec![
        PathStep::MoveTo(Point::new(trailing, top - radius)),
        PathStep::CubicTo(
            Point::new(trailing, top - radius + reach),
            Point::new(trailing - radius + reach, top),
            Point::new(trailing - radius, top),
        ),
        PathStep::LineTo(Point::new(left + radius, top)),
        PathStep::CubicTo(
            Point::new(left + pull, top),
            Point::new(left, top + pull),
            Point::new(left, top + radius),
        ),
        PathStep::LineTo(Point::new(left, bottom - radius)),
        PathStep::CubicTo(
            Point::new(left, bottom - pull),
            Point::new(left + pull, bottom),
            Point::new(left + radius, bottom),
        ),
        PathStep::LineTo(Point::new(trailing - radius, bottom)),
        PathStep::CubicTo(
            Point::new(trailing - radius + reach, bottom),
            Point::new(trailing, bottom + radius - reach),
            Point::new(trailing, bottom + radius),
        ),
    ])
}

fn whole_255ths(value: f64) -> u8 {
    let mut whole = 0_u8;
    while whole < u8::MAX && f64::from(whole) + 0.5 <= value {
        whole += 1;
    }
    whole
}
