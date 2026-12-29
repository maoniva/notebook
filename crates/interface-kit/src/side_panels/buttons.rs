use drawing::DisplayList;
use geometry::{Point, Rect, Size};

use super::places::SidebarSide;
use super::state::PanelsState;
use crate::header_button::{HeaderButtonDrawing, HeaderButtonLook};
use crate::{ControlSizes, Picture, PictureStep, Theme};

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

/// Where the button that opens the sidebar at `side` lies in an app area of the size `area`: the left one beside the
/// window's own buttons, and the right one as far from the right edge as they are from the left, or each its inset from
/// its top corner where there are none.
pub fn sidebar_button_place(
    side: SidebarSide,
    area: Size,
    window_buttons: Option<Rect>,
    sizes: &ControlSizes,
) -> Rect {
    let button_size = Size::new(
        f32::from(sizes.sidebar_button_width),
        f32::from(sizes.sidebar_button_height),
    );
    let inset = f32::from(sizes.sidebar_button_inset);
    let top = window_buttons.map_or(inset, |buttons| {
        buttons.origin.y + (buttons.size.height - button_size.height) / 2.0
    });
    let left = match side {
        SidebarSide::Left => window_buttons.map_or(inset, |buttons| {
            buttons.origin.x + buttons.size.width + f32::from(sizes.sidebar_button_gap)
        }),
        SidebarSide::Right => {
            let from_right = window_buttons.map_or(inset, |buttons| buttons.origin.x);
            area.width - from_right - button_size.width
        }
    };
    Rect::new(Point::new(left, top), button_size)
}

impl PanelsState {
    pub(super) fn button_place(&self, side: SidebarSide) -> Rect {
        sidebar_button_place(side, self.area(), self.window_buttons, &self.theme.sizes)
    }

    pub(super) fn paper_behind_button(&self, side: SidebarSide) -> Rect {
        let button = self.button_place(side);
        match side {
            SidebarSide::Left => self.window_buttons.map_or(button, |window_buttons| {
                let left = window_buttons.origin.x
                    - f32::from(self.theme.sizes.paper_before_window_buttons);
                Rect::new(
                    Point::new(left, button.origin.y),
                    Size::new(
                        button.origin.x + button.size.width - left,
                        button.size.height,
                    ),
                )
            }),
            SidebarSide::Right => {
                let sidebar_left = self.area().width - self.widths.right;
                Rect::new(
                    Point::new(button.origin.x - sidebar_left, button.origin.y),
                    button.size,
                )
            }
        }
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
