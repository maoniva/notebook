use drawing::{DisplayItem, DisplayList, Group};
use geometry::{Point, Rect, Size, Turn};

use crate::bar_drawing::{draw_floating_glass, draw_floating_glass_with_edge};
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

/// A control that floats over what is under it, as its view draws it from its top left corner.
///
/// It is round where it is as wide as it is tall, and otherwise a capsule with its picture in the round part at its
/// leading end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FloatingControlDrawing {
    /// How wide and tall it is.
    pub size: Size,
    /// Its picture, drawn in the middle of its leading end.
    pub picture: Picture,
    /// How far its picture is turned about its middle, in degrees clockwise.
    pub picture_turned: f32,
    /// Whether it is filled, as a switch is while it is on.
    pub on: bool,
    /// Whether a press holds it.
    pub held: bool,
}

impl FloatingControlDrawing {
    /// Adds it to a display list as a control over a sidebar: its shadow and fill, its hairline where the theme gives
    /// such a control one, the fill of its state, and its picture in the theme's ink.
    pub fn draw(&self, theme: &Theme, display_list: &mut DisplayList) {
        draw_floating_glass(theme, self.place(), display_list);
        self.draw_state_and_picture(theme, display_list);
    }

    /// Adds it to a display list as [`Self::draw`] does, with a hairline whatever the theme gives the controls over a
    /// sidebar.
    pub fn draw_with_hairline(&self, theme: &Theme, display_list: &mut DisplayList) {
        draw_floating_glass_with_edge(theme, self.place(), theme.row_edge, display_list);
        self.draw_state_and_picture(theme, display_list);
    }

    const fn place(&self) -> Rect {
        Rect::new(Point::new(0.0, 0.0), self.size)
    }

    fn draw_state_and_picture(&self, theme: &Theme, display_list: &mut DisplayList) {
        let height = self.size.height;
        let state_fill = if self.held {
            Some(theme.held_fill)
        } else if self.on {
            Some(theme.on_fill)
        } else {
            None
        };
        if let Some(colour) = state_fill {
            display_list.push(DisplayItem::FillRoundedRect {
                rect: self.place(),
                corner_radius: height / 2.0,
                colour,
            });
        }
        let picture_size = f32::from(theme.sizes.floating_control.picture_size);
        let inset = (height - picture_size) / 2.0;
        let picture_place = Rect::new(
            Point::new(inset, inset),
            Size::new(picture_size, picture_size),
        );
        let turn = Turn::new(Point::new(height / 2.0, height / 2.0), self.picture_turned);
        if turn.is_none() {
            self.picture.draw(picture_place, theme.ink, display_list);
        } else {
            let mut picture = DisplayList::new();
            self.picture.draw(picture_place, theme.ink, &mut picture);
            display_list.push(DisplayItem::Group(Group::new(picture).turned(turn)));
        }
    }
}
