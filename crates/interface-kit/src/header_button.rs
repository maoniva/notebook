use drawing::{DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use host_contract::{PointerButton, PointerEvent, PointerKind, PointerPhase};

use crate::{ControlDescription, ControlId, ControlStates, Picture, Role, Theme};

/// A button showing a picture, with no bar under it, as a sidebar's header holds: filled while the mouse is over it
/// and darker while it is held, pressed by a release over it.
///
/// It is [`crate::ControlSizes::sidebar_button_width`] by `sidebar_button_height`, with its picture
/// `sidebar_button_picture_size` across in its middle, and takes presses only where it shows, which its user gives
/// as it places it, such as the part of a sliding sidebar that is on screen.
#[derive(Clone, Debug, PartialEq)]
pub struct HeaderButton {
    id: ControlId,
    label: String,
    picture: Picture,
    theme: Theme,
    place: Option<HeaderButtonPlace>,
    hovered: bool,
    held: bool,
}

/// Where a [`HeaderButton`] lies: its top left corner, and the part of the app area it shows in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeaderButtonPlace {
    /// Its top left corner.
    pub top_left: Point,
    /// What shows of the area it lies in, which clips it.
    pub shown: Rect,
}

/// What a [`HeaderButton`] did with a pointer event.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HeaderButtonResponse {
    /// The event was the button's, so nothing under it takes it.
    pub taken: bool,
    /// It looks different, so it needs drawing again.
    pub redraw: bool,
    /// The event pressed it: a release over it of the press that held it.
    pub pressed: bool,
}

/// How a header button is filled for what the pointer does to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeaderButtonLook {
    /// Unfilled.
    Plain,
    /// Filled while the mouse is over it.
    Hovered,
    /// Filled more darkly while it is held.
    Held,
}

impl HeaderButton {
    /// A button described as `id` and labelled `label`, showing `picture`, not placed.
    #[must_use]
    pub fn new(id: ControlId, label: &str, picture: Picture, theme: Theme) -> Self {
        Self {
            id,
            label: label.to_owned(),
            picture,
            theme,
            place: None,
            hovered: false,
            held: false,
        }
    }

    /// Puts it where `place` says.
    pub const fn place(&mut self, place: HeaderButtonPlace) {
        self.place = Some(place);
    }

    /// It stops showing and taking presses, and lets go of what the pointer did to it.
    pub const fn hide(&mut self) {
        self.place = None;
        self.hovered = false;
        self.held = false;
    }

    /// Gives it another theme, such as on a change of appearance.
    pub const fn set_theme(&mut self, theme: Theme) {
        self.theme = theme;
    }

    /// How it shows, for a view that draws it, or `None` while it is not placed.
    #[must_use]
    pub fn shown(&self) -> Option<ShownHeaderButton> {
        let place = self.place?;
        Some(ShownHeaderButton {
            place: self.rect()?,
            shown: place.shown,
            picture: self.picture,
            theme: self.theme,
        })
    }

    /// Where the part of it that shows lies, or `None` while none does.
    #[must_use]
    pub fn shown_rect(&self) -> Option<Rect> {
        let place = self.place?;
        self.rect()?.overlap(place.shown)
    }

    /// Follows a pointer event: the mouse over it hovers it, a primary press on it holds it, and the release of that
    /// press over it presses it. Everything the pointer does from a press on it to the release is the button's.
    pub fn handle_pointer(&mut self, event: &PointerEvent) -> HeaderButtonResponse {
        let before = (self.hovered, self.held);
        let over = self
            .shown_rect()
            .is_some_and(|rect| rect.contains(event.position));
        let primary = event.button == Some(PointerButton::Primary);
        let mut response = HeaderButtonResponse::default();
        match event.phase {
            PointerPhase::Enter | PointerPhase::Move => {
                self.hovered = over && event.kind != PointerKind::Finger;
                response.taken = self.held;
            }
            PointerPhase::Leave => self.hovered = false,
            PointerPhase::Down if primary && over => {
                self.held = true;
                response.taken = true;
            }
            PointerPhase::Up | PointerPhase::Cancel if self.held => {
                self.held = false;
                response.taken = true;
                response.pressed = event.phase == PointerPhase::Up && over;
            }
            _ => {}
        }
        response.redraw = (self.hovered, self.held) != before;
        response
    }

    /// Adds it to a display list, clipped to what shows: its fill for what the pointer does to it, and its picture.
    pub fn draw(&self, display_list: &mut DisplayList) {
        let (Some(place), Some(rect)) = (self.place, self.rect()) else {
            return;
        };
        let look = if self.held {
            HeaderButtonLook::Held
        } else if self.hovered {
            HeaderButtonLook::Hovered
        } else {
            HeaderButtonLook::Plain
        };
        let mut items = DisplayList::new();
        DrawnHeaderButton {
            place: rect,
            picture: self.picture,
            look,
        }
        .draw(&self.theme, &mut items);
        display_list.push(DisplayItem::Clip {
            rect: place.shown,
            corner_radius: 0.0,
            items,
        });
    }

    /// Adds it inside `parent` while any of it shows, as a button with its label, at the part of it that shows.
    #[must_use]
    pub fn describe(&self, parent: Option<ControlId>) -> Option<ControlDescription> {
        let rect = self.shown_rect()?;
        Some(ControlDescription {
            id: self.id,
            parent,
            role: Role::Button,
            label: self.label.clone(),
            value: None,
            rect,
            states: ControlStates::NONE,
            place_in_set: None,
            problem: None,
        })
    }

    fn rect(&self) -> Option<Rect> {
        let sizes = self.theme.sizes;
        Some(Rect::new(
            self.place?.top_left,
            Size::new(
                f32::from(sizes.sidebar_button_width),
                f32::from(sizes.sidebar_button_height),
            ),
        ))
    }
}

/// A placed [`HeaderButton`] as a view draws it: where it lies, the part of the app area that clips it, its picture and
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
pub struct DrawnHeaderButton {
    /// Where it lies.
    pub place: Rect,
    /// Its picture, drawn in its middle.
    pub picture: Picture,
    /// How it is filled.
    pub look: HeaderButtonLook,
}

impl DrawnHeaderButton {
    /// Adds it to a display list: its fill for its look, then its picture in its middle, in the theme's ink.
    pub fn draw(&self, theme: &Theme, display_list: &mut DisplayList) {
        let place = self.place;
        let fill = match self.look {
            HeaderButtonLook::Plain => None,
            HeaderButtonLook::Hovered => Some(theme.hovered_fill),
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
