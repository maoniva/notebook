use drawing::{DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};

use crate::{DrawContext, Picture, Theme};

/// How a header button is filled, for a press on it and for whether what it stands for is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeaderButtonLook {
    /// Unfilled.
    Plain,
    /// Filled while what it stands for is on.
    On,
    /// Filled while it is held.
    Held,
}

impl HeaderButtonLook {
    /// The look of a header button drawn by its own view: held while a press on it has not let go, and plain
    /// otherwise.
    #[must_use]
    pub fn of(context: &DrawContext) -> Self {
        if context.held() {
            Self::Held
        } else {
            Self::Plain
        }
    }

    /// The look of a header button that is on while `on`: held while a press on it has not let go, and
    /// otherwise on or plain.
    #[must_use]
    pub fn of_switched(context: &DrawContext, on: bool) -> Self {
        match Self::of(context) {
            Self::Plain if on => Self::On,
            look => look,
        }
    }
}

/// A header button, a picture with no bar under it as a sidebar's header holds, as a view draws it: where it lies, the part of the app area that clips it, its picture and
/// its theme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShownHeaderButton {
    /// Where it lies.
    pub place: Rect,
    /// The part of the app area it shows in.
    pub shown: Rect,
    /// Its picture.
    pub picture: Picture,
    /// Its theme, which sizes it.
    pub theme: Theme,
}

/// A header button as it is drawn: where, with what picture, and how it looks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeaderButtonDrawing {
    /// Where it lies.
    pub place: Rect,
    /// Its picture, drawn in its middle.
    pub picture: Picture,
    /// How it is filled.
    pub look: HeaderButtonLook,
}

impl HeaderButtonDrawing {
    /// Adds it to a display list: its fill for its look, then its picture in its middle, in the theme's ink.
    pub fn draw(&self, theme: &Theme, display_list: &mut DisplayList) {
        let place = self.place;
        let fill = match self.look {
            HeaderButtonLook::Plain => None,
            HeaderButtonLook::On => Some(theme.on_fill),
            HeaderButtonLook::Held => Some(theme.held_fill),
        };
        if let Some(colour) = fill {
            display_list.push(DisplayItem::FillRoundedRect {
                rect: place,
                corner_radius: f32::from(theme.sizes.sidebar_button_corner_radius),
                colour,
            });
        }
        let picture_size = f32::from(theme.sizes.sidebar_button_picture_size);
        let picture_place = Rect::new(
            Point::new(
                place.origin.x + (place.size.width - picture_size) / 2.0,
                place.origin.y + (place.size.height - picture_size) / 2.0,
            ),
            Size::new(picture_size, picture_size),
        );
        self.picture.draw(picture_place, theme.ink, display_list);
    }
}
