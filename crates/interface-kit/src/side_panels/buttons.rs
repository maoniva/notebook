use drawing::DisplayList;
use geometry::{Point, Rect, Size};

use super::places::SidebarSide;
use super::state::PanelsState;
use crate::header_button::{HeaderButtonDrawing, HeaderButtonLook};
use crate::{Picture, PictureStep, Theme};

const LEFT_SIDEBAR: Picture = Picture {
    steps: &[
        PictureStep::MoveTo(3.0, 5.0),
        PictureStep::LineTo(21.0, 5.0),
        PictureStep::LineTo(21.0, 19.0),
        PictureStep::LineTo(3.0, 19.0),
        PictureStep::LineTo(3.0, 5.0),
        PictureStep::MoveTo(9.0, 5.0),
        PictureStep::LineTo(9.0, 19.0),
    ],
};

const RIGHT_SIDEBAR: Picture = Picture {
    steps: &[
        PictureStep::MoveTo(3.0, 5.0),
        PictureStep::LineTo(21.0, 5.0),
        PictureStep::LineTo(21.0, 19.0),
        PictureStep::LineTo(3.0, 19.0),
        PictureStep::LineTo(3.0, 5.0),
        PictureStep::MoveTo(15.0, 5.0),
        PictureStep::LineTo(15.0, 19.0),
    ],
};

impl PanelsState {
    pub(super) fn button_place(&self, side: SidebarSide) -> Rect {
        let sizes = self.theme.sizes;
        let button_size = Size::new(
            f32::from(sizes.sidebar_button_width),
            f32::from(sizes.sidebar_button_height),
        );
        let inset = f32::from(sizes.sidebar_button_inset);
        let origin = match (side, self.window_buttons) {
            (SidebarSide::Left, Some(window_buttons)) => Point::new(
                window_buttons.origin.x
                    + window_buttons.size.width
                    + f32::from(sizes.sidebar_button_gap),
                window_buttons.origin.y + (window_buttons.size.height - button_size.height) / 2.0,
            ),
            (SidebarSide::Left, None) => Point::new(inset, inset),
            (SidebarSide::Right, Some(window_buttons)) => Point::new(
                self.area().width - window_buttons.origin.x - button_size.width,
                window_buttons.origin.y + (window_buttons.size.height - button_size.height) / 2.0,
            ),
            (SidebarSide::Right, None) => {
                Point::new(self.area().width - inset - button_size.width, inset)
            }
        };
        Rect::new(origin, button_size)
    }

    pub(super) fn button_drawing(&self, side: SidebarSide) -> SidebarButtonDrawing {
        let place = self.button_place(side);
        let picture = match side {
            SidebarSide::Left => LEFT_SIDEBAR,
            SidebarSide::Right => RIGHT_SIDEBAR,
        };
        SidebarButtonDrawing {
            place,
            picture,
            theme: self.theme,
        }
    }
}

/// A sidebar's button as its view draws it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SidebarButtonDrawing {
    /// Where it lies in the area, which its view is placed at.
    pub place: Rect,
    /// Its picture, drawn in its middle.
    pub picture: Picture,
    /// The theme that draws it.
    pub theme: Theme,
}

impl SidebarButtonDrawing {
    /// Draws it in its view's own coordinates, filled for `look`.
    pub fn draw(&self, look: HeaderButtonLook, display_list: &mut DisplayList) {
        HeaderButtonDrawing {
            place: Rect::new(Point::new(0.0, 0.0), self.place.size),
            picture: self.picture,
            look,
        }
        .draw(&self.theme, display_list);
    }
}
