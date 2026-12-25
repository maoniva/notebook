use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size, Vector};
use interface_kit::{
    DrawContext, DrawnContent, GroupNumbers, LayerKind, Leaf, Length, Style, Theme, View, button,
    column, leaf,
};
use reactive_values::{Reactive, Readable};

use crate::controls_app::ControlsAction;
use crate::list_page::PAPER;
use crate::page_parts::{PAGE_BUTTON_STYLE, placed_at};

const ROW_HEIGHT: f32 = 100.0;
const ROWS: u16 = 20;
const MOST_ROWS_SCROLLED: u16 = 2;
const ROWS_DRAWN_PAST_THE_VIEW: u16 = 3;

const FILLS_THE_PAGE: Style = Style {
    width: Length::Fill,
    height: Length::Fill,
    ..Style::COLUMN
};

/// A button of the leaf page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeafPageButton {
    /// Scrolls the leaf down by one of its rows, up to two from its top.
    Down,
    /// Scrolls the leaf back up by one of its rows.
    Up,
    /// Fills the leaf's second row with the ink, or with its own colour again.
    Shade,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LeafPageModel {
    rows_scrolled: u16,
    second_row_shaded: bool,
}

impl LeafPageModel {
    pub fn apply(mut self, pressed: LeafPageButton) -> Self {
        match pressed {
            LeafPageButton::Down => {
                self.rows_scrolled = (self.rows_scrolled + 1).min(MOST_ROWS_SCROLLED);
            }
            LeafPageButton::Up => {
                self.rows_scrolled = self.rows_scrolled.saturating_sub(1);
            }
            LeafPageButton::Shade => self.second_row_shaded = !self.second_row_shaded,
        }
        self
    }
}

#[derive(Clone, Copy, Debug)]
pub struct LeafPageValues {
    rows_scrolled: Reactive<u16>,
    second_row_shaded: Reactive<bool>,
}

impl LeafPageValues {
    pub fn new(model: LeafPageModel) -> Self {
        Self {
            rows_scrolled: Reactive::new("leaf rows scrolled", model.rows_scrolled),
            second_row_shaded: Reactive::new("leaf second row shaded", model.second_row_shaded),
        }
    }

    pub fn stamp(self, model: LeafPageModel) {
        self.rows_scrolled.set(model.rows_scrolled);
        self.second_row_shaded.set(model.second_row_shaded);
    }
}

struct LongLeaf {
    values: LeafPageValues,
}

impl LongLeaf {
    fn rows_drawn(&self, context: &DrawContext) -> std::ops::Range<u16> {
        let scrolled = self.values.rows_scrolled.get();
        let first = scrolled.saturating_sub(ROWS_DRAWN_PAST_THE_VIEW);
        let rows_showing = (0..ROWS)
            .take_while(|row| f32::from(*row) * ROW_HEIGHT < context.size().height)
            .fold(0, |count, _| count + 1);
        first..(scrolled + rows_showing + ROWS_DRAWN_PAST_THE_VIEW).min(ROWS)
    }

    fn row_colour(&self, row: u16) -> Colour {
        if row == 1 && self.values.second_row_shaded.get() {
            Theme::LIGHT.ink
        } else if row.is_multiple_of(2) {
            Theme::LIGHT.row_fill
        } else {
            PAPER
        }
    }
}

fn rect_of_rows(rows: &std::ops::Range<u16>, width: f32) -> Rect {
    Rect::new(
        Point::new(0.0, f32::from(rows.start) * ROW_HEIGHT),
        Size::new(width, f32::from(rows.end - rows.start) * ROW_HEIGHT),
    )
}

impl Leaf<ControlsAction> for LongLeaf {
    fn measure(&self) -> Size {
        Size::new(0.0, 0.0)
    }

    fn draw(&self, context: &DrawContext, display_list: &mut DisplayList) {
        for row in self.rows_drawn(context) {
            display_list.push(DisplayItem::FillRect {
                rect: rect_of_rows(&(row..row + 1), context.size().width),
                colour: self.row_colour(row),
            });
        }
    }

    fn drawn_content(&self, context: &DrawContext) -> Option<DrawnContent> {
        Some(DrawnContent {
            covered: rect_of_rows(&self.rows_drawn(context), context.size().width),
            content_identity: u64::from(self.values.second_row_shaded.get()),
        })
    }
}

fn page_button(label: &'static str, pressed: LeafPageButton) -> View<ControlsAction> {
    button(label).on_press(ControlsAction::LeafPagePressed(pressed))
}

/// The leaf page: a leaf that draws part of a content longer than the page, in a layer that scrolls by its group's
/// offset, and buttons over it that scroll it and change its content.
pub fn leaf_page(values: LeafPageValues) -> View<ControlsAction> {
    column((
        leaf("long leaf", LongLeaf { values })
            .layer(LayerKind::LeafContent)
            .group_numbers_from(values.rows_scrolled, |rows| GroupNumbers {
                offset: Vector::new(0.0, -f32::from(*rows) * ROW_HEIGHT),
                ..GroupNumbers::NONE
            })
            .style(placed_at(0.0, 0.0, FILLS_THE_PAGE)),
        page_button("Down", LeafPageButton::Down)
            .named("down button")
            .style(placed_at(20.0, 20.0, PAGE_BUTTON_STYLE)),
        page_button("Up", LeafPageButton::Up)
            .named("up button")
            .style(placed_at(128.0, 20.0, PAGE_BUTTON_STYLE)),
        page_button("Shade", LeafPageButton::Shade)
            .named("shade button")
            .style(placed_at(236.0, 20.0, PAGE_BUTTON_STYLE)),
    ))
    .named("leaf page")
    .style(FILLS_THE_PAGE)
}
