use drawing::DisplayList;
use geometry::{Point, Rect, Size};

use super::{SidebarSide, Sidebars};
use crate::header_button::{DrawnHeaderButton, HeaderButtonLook};
use crate::{ControlDescription, ControlId, ControlStates, Picture, PictureStep, Role, Theme};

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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct SidebarButtons {
    pub(super) left: bool,
    pub(super) right: bool,
}

impl Sidebars {
    /// Where the button of `side` lies, if it is shown: at the top of the area, inset from its edge, and, where the
    /// platform draws the window's own buttons over the area, level with them, the left one beside them. It does not
    /// move with the sidebar.
    #[must_use]
    pub fn button_place(&self, side: SidebarSide) -> Option<Rect> {
        let shown = match side {
            SidebarSide::Left => self.buttons.left,
            SidebarSide::Right => self.buttons.right,
        };
        if !shown {
            return None;
        }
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
                self.area().width - inset - button_size.width,
                window_buttons.origin.y + (window_buttons.size.height - button_size.height) / 2.0,
            ),
            (SidebarSide::Right, None) => {
                Point::new(self.area().width - inset - button_size.width, inset)
            }
        };
        Some(Rect::new(origin, button_size))
    }

    /// Describes the sidebar of `side` as a group, with the id and the label its user names, while any of it shows.
    #[must_use]
    pub fn describe_side(
        &self,
        side: SidebarSide,
        sidebar: (ControlId, &str),
    ) -> Vec<ControlDescription> {
        let place = self.place_of(side);
        if place.shown.size.width > 0.0 {
            vec![described(
                sidebar,
                Role::Group,
                place.shown,
                ControlStates::NONE,
            )]
        } else {
            Vec::new()
        }
    }

    /// Whether the sidebar of `side` is open, as its button shows it.
    #[must_use]
    pub const fn is_open(&self, side: SidebarSide) -> bool {
        match side {
            SidebarSide::Left => self.open.left,
            SidebarSide::Right => self.open.right,
        }
    }

    /// The button of `side` as its view draws it, if it is shown: where it lies, its picture and the theme.
    #[must_use]
    pub fn drawn_button(&self, side: SidebarSide) -> Option<DrawnSidebarButton> {
        let place = self.button_place(side)?;
        let picture = match side {
            SidebarSide::Left => LEFT_SIDEBAR,
            SidebarSide::Right => RIGHT_SIDEBAR,
        };
        Some(DrawnSidebarButton {
            place,
            picture,
            theme: self.theme,
        })
    }
}

/// A sidebar's button as its view draws it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawnSidebarButton {
    /// Where it lies in the area, which its view is placed at.
    pub place: Rect,
    /// Its picture, drawn in its middle.
    pub picture: Picture,
    /// The theme that draws it.
    pub theme: Theme,
}

impl DrawnSidebarButton {
    /// Draws it in its view's own coordinates, filled for `look`.
    pub fn draw(&self, look: HeaderButtonLook, display_list: &mut DisplayList) {
        DrawnHeaderButton {
            place: Rect::new(Point::new(0.0, 0.0), self.place.size),
            picture: self.picture,
            look,
        }
        .draw(&self.theme, display_list);
    }
}

fn described(
    (id, label): (ControlId, &str),
    role: Role,
    rect: Rect,
    states: ControlStates,
) -> ControlDescription {
    ControlDescription {
        id,
        parent: None,
        role,
        label: label.to_owned(),
        value: None,
        rect,
        states,
        place_in_set: None,
        problem: None,
    }
}
