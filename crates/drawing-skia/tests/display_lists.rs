use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};

pub const PAPER: Colour = Colour::opaque(255, 254, 252);

pub const fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(width, height))
}

pub fn list(items: impl IntoIterator<Item = DisplayItem>) -> DisplayList {
    let mut display_list = DisplayList::new();
    for item in items {
        display_list.push(item);
    }
    display_list
}

pub const fn fill(rect: Rect, colour: Colour) -> DisplayItem {
    DisplayItem::FillRect { rect, colour }
}
