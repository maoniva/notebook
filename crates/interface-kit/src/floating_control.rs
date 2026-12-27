use drawing::{DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};

use crate::bar_drawing::draw_glass;
use crate::{Picture, Theme};

/// The sizes of the round controls that float over a sidebar's foot, in pixels, for one kind of pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FloatingControlSizes {
    /// How wide and tall a control is.
    pub control_size: u16,
    /// How wide and tall the picture in its middle is.
    pub picture_size: u16,
    /// The room between two controls side by side, and between them and what shows above them.
    pub gap: u16,
    /// The room between the sidebar's side and the first control.
    pub side_room: u16,
    /// The room between the controls and the sidebar's foot, or what the platform covers of it.
    pub foot_room: u16,
}

/// A round control that floats over what is under it, as its view draws it from its top left corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FloatingControlDrawing {
    /// Its picture, drawn in its middle.
    pub picture: Picture,
    /// Whether it is filled, as a switch is while it is on.
    pub on: bool,
    /// Whether a press holds it.
    pub held: bool,
}

impl FloatingControlDrawing {
    /// Adds it to a display list: its shadow, fill and hairline, the fill of its state, and its picture in the theme's
    /// ink.
    pub fn draw(&self, theme: &Theme, display_list: &mut DisplayList) {
        let sizes = theme.sizes.floating_control;
        let size = f32::from(sizes.control_size);
        let place = Rect::new(Point::new(0.0, 0.0), Size::new(size, size));
        draw_glass(theme, place, display_list);
        let state_fill = if self.held {
            Some(theme.held_fill)
        } else if self.on {
            Some(theme.on_fill)
        } else {
            None
        };
        if let Some(colour) = state_fill {
            display_list.push(DisplayItem::FillRoundedRect {
                rect: place,
                corner_radius: size / 2.0,
                colour,
            });
        }
        let picture_size = f32::from(sizes.picture_size);
        let inset = (size - picture_size) / 2.0;
        self.picture.draw(
            Rect::new(
                Point::new(inset, inset),
                Size::new(picture_size, picture_size),
            ),
            theme.ink,
            display_list,
        );
    }
}
