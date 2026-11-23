use drawing::{DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use host_contract::{PointerButton, PointerEvent, PointerKind, PointerPhase};

use super::{SidebarSide, Sidebars};
use crate::{
    ControlDescription, ControlId, ControlState, ControlStates, Picture, PictureStep, Role,
};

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
    hovered: Option<SidebarSide>,
    held: Option<SidebarSide>,
}

impl Sidebars {
    /// Where the button of `side` lies, if it is shown: at the top of the area, inset from its edge, and on the left
    /// beside the window's own buttons where the platform draws them over the area. It does not move with the
    /// sidebar.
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
            (SidebarSide::Right, _) => {
                Point::new(self.area().width - inset - button_size.width, inset)
            }
        };
        Some(Rect::new(origin, button_size))
    }

    /// Describes the sidebar of `side` while any of it shows, as a group, and its button while it is shown, as a
    /// button shown on while the sidebar is open, each with the id and the label its user names.
    #[must_use]
    pub fn describe_side(
        &self,
        side: SidebarSide,
        sidebar: (ControlId, &str),
        button: (ControlId, &str),
    ) -> Vec<ControlDescription> {
        let mut descriptions = Vec::new();
        let place = self.place_of(side);
        if place.shown.size.width > 0.0 {
            descriptions.push(described(
                sidebar,
                Role::Group,
                place.shown,
                ControlStates::NONE,
            ));
        }
        if let Some(rect) = self.button_place(side) {
            let open = match side {
                SidebarSide::Left => self.open.left,
                SidebarSide::Right => self.open.right,
            };
            let states = ControlStates::NONE.with_if(ControlState::On, open);
            descriptions.push(described(button, Role::Button, rect, states));
        }
        descriptions
    }

    pub(super) fn press_button(&mut self, pointer: &PointerEvent) -> Option<ButtonPress> {
        let under = [SidebarSide::Left, SidebarSide::Right]
            .into_iter()
            .find(|side| {
                self.button_place(*side)
                    .is_some_and(|place| place.contains(pointer.position))
            });
        let primary = pointer.button == Some(PointerButton::Primary);
        match pointer.phase {
            PointerPhase::Enter | PointerPhase::Move if pointer.kind != PointerKind::Finger => {
                let changed = self.buttons.hovered != under;
                self.buttons.hovered = under;
                changed.then_some(ButtonPress::LooksDifferent)
            }
            PointerPhase::Leave => {
                let changed = self.buttons.hovered.is_some();
                self.buttons.hovered = None;
                changed.then_some(ButtonPress::LooksDifferent)
            }
            PointerPhase::Down if primary && under.is_some() => {
                self.buttons.held = under;
                Some(ButtonPress::Held)
            }
            PointerPhase::Up | PointerPhase::Cancel if self.buttons.held.is_some() => {
                let held = self.buttons.held.take();
                let activated = (pointer.phase == PointerPhase::Up && held == under)
                    .then_some(held)
                    .flatten();
                Some(activated.map_or(ButtonPress::Held, ButtonPress::Pressed))
            }
            _ => None,
        }
    }

    pub(super) fn draw_buttons(&self, display_list: &mut DisplayList) {
        for side in [SidebarSide::Left, SidebarSide::Right] {
            self.draw_button(side, display_list);
        }
    }

    /// Draws the button of `side`, if it is shown, so that its user may draw each button apart from the rest.
    pub fn draw_button(&self, side: SidebarSide, display_list: &mut DisplayList) {
        let Some(place) = self.button_place(side) else {
            return;
        };
        let corner_radius = f32::from(self.theme.sizes.sidebar_button_corner_radius);
        let fill = if self.buttons.held == Some(side) {
            Some(self.theme.held_fill)
        } else if self.buttons.hovered == Some(side) {
            Some(self.theme.hovered_fill)
        } else {
            None
        };
        if let Some(colour) = fill {
            display_list.push(DisplayItem::FillRoundedRect {
                rect: place,
                corner_radius,
                colour,
            });
        }
        let picture_size = f32::from(self.theme.sizes.sidebar_button_picture_size);
        let picture_place = Rect::new(
            Point::new(
                place.origin.x + (place.size.width - picture_size) / 2.0,
                place.origin.y + (place.size.height - picture_size) / 2.0,
            ),
            Size::new(picture_size, picture_size),
        );
        let picture = match side {
            SidebarSide::Left => LEFT_SIDEBAR,
            SidebarSide::Right => RIGHT_SIDEBAR,
        };
        picture.draw(picture_place, self.theme.ink, display_list);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ButtonPress {
    LooksDifferent,
    Held,
    Pressed(SidebarSide),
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
