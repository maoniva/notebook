use std::time::Duration;

use drawing::DisplayList;
use geometry::Point;
use host_contract::HostTime;

use super::Row;
use crate::view_tree::{DrawContext, Length, Placing, Property, Style, View, column};

/// A row of controls as a view shows it: the row drawn in its own coordinates, and where its top left corner goes.
///
/// Two compare equal when they are placed alike and draw alike: the press and the hovered control are compared by
/// how each control looks, so a press let go away from its control, which draws nothing new, changes nothing.
#[derive(Clone, Debug)]
pub struct PlacedRow {
    /// Where the row's top left corner goes in the view that holds it.
    pub top_left: Point,
    /// The row, placed at its own origin.
    pub row: Row,
}

impl Row {
    /// The row as a view shows it: placed at its own origin, with where it was placed beside it. A still row forgets
    /// the time it was last advanced to, which only a sliding raised fill reads, so that a row that looks the same
    /// compares equal and is not drawn again.
    #[must_use]
    pub fn placed_for_view(&self) -> PlacedRow {
        let mut row = self.clone();
        row.top_left = Point::new(0.0, 0.0);
        if row.is_still() {
            row.now = HostTime(Duration::ZERO);
        }
        PlacedRow {
            top_left: self.top_left,
            row,
        }
    }
}

impl PartialEq for PlacedRow {
    fn eq(&self, other: &Self) -> bool {
        let (one, two) = (&self.row, &other.row);
        self.top_left == other.top_left
            && one.items == two.items
            && one.theme == two.theme
            && one.top_left == two.top_left
            && one.width == two.width
            && one.scroll_offset == two.scroll_offset
            && one.now == two.now
            && one.segment_choices == two.segment_choices
            && one.device_scale == two.device_scale
            && (0..one.control_count()).all(|index| one.control_look(index) == two.control_look(index))
    }
}

/// A view of a row of controls on its bar, named `name`, laid at the place a property gives, as large as the row, or
/// drawing nothing at no size for `None`. Its drawing reads only the row, so a row that only moves is laid out again
/// and not drawn again.
#[must_use]
pub fn bar_row<A>(name: &'static str, placed: impl Property<Option<PlacedRow>> + Copy) -> View<A> {
    column(())
        .named(name)
        .style_from(placed, row_style)
        .draw_from(placed, draw_row)
}

fn row_style(placed: &Option<PlacedRow>) -> Style {
    let Some(placed) = placed else {
        return Style {
            width: Length::Fixed(0.0),
            height: Length::Fixed(0.0),
            placing: Placing::At(Point::new(0.0, 0.0)),
            ..Style::COLUMN
        };
    };
    let size = placed.row.size();
    Style {
        width: Length::Fixed(size.width),
        height: Length::Fixed(size.height),
        placing: Placing::At(placed.top_left),
        ..Style::COLUMN
    }
}

fn draw_row(placed: &Option<PlacedRow>, _: &DrawContext, display_list: &mut DisplayList) {
    if let Some(placed) = placed {
        placed.row.draw(display_list);
    }
}
