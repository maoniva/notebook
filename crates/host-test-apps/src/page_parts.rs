use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect};
use interface_kit::{Alignment, DrawContext, Length, Placing, Style, Theme};

/// A page's button, 100 by 28 around its label.
pub const PAGE_BUTTON_STYLE: Style = Style {
    width: Length::Fixed(100.0),
    height: Length::Fixed(28.0),
    align_children: Alignment::Centre,
    justify_children: Alignment::Centre,
    ..Style::ROW
};

/// `style`, with the view placed at `x` and `y` in its parent.
pub const fn placed_at(x: f32, y: f32, style: Style) -> Style {
    Style {
        placing: Placing::At(Point::new(x, y)),
        ..style
    }
}

/// Fills the whole of a view with `colour`.
pub fn fill_view(colour: Colour, context: &DrawContext, display_list: &mut DisplayList) {
    display_list.push(DisplayItem::FillRect {
        rect: Rect::new(Point::new(0.0, 0.0), context.size()),
        colour,
    });
}

/// Fills the whole of a view with the theme's row fill.
pub fn fill_view_with_row_fill(context: &DrawContext, display_list: &mut DisplayList) {
    fill_view(Theme::LIGHT.row_fill, context, display_list);
}
