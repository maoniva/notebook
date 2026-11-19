use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Size, whole_pixels_at_most};
use host_contract::{PointerButton, PointerEvent, PointerKind, PointerPhase};

use crate::{Button, Theme};

/// Buttons laid out side by side on a rounded backing, which follows the pointer over them.
///
/// The row is placed by its top left corner, and its size follows from its theme and how many buttons it holds.
/// A control is found by its index, counted from the left from 0.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    buttons: Vec<Button>,
    theme: Theme,
    top_left: Point,
    hovered: Option<usize>,
    held: Option<Held>,
    focused: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Held {
    control: usize,
    pointer_over: bool,
}

/// How one control of a row looks now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ControlLook {
    /// It can be pressed.
    pub enabled: bool,
    /// It is shown on, such as a format that the selection has.
    pub on: bool,
    /// What the pointer is doing to it.
    pub pointer: PointerLook,
    /// It has the keyboard's focus.
    pub focused: bool,
}

/// What the pointer is doing to a control, as the control shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerLook {
    /// Nothing: the pointer is elsewhere, or is a finger that only touches.
    Away,
    /// The mouse is over it, and holds no control down.
    Hovered,
    /// The pointer holds it down and is over it.
    Held,
}

/// What a row did with a pointer event.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RowResponse {
    /// The event was the row's, so nothing under the row takes it.
    pub taken: bool,
    /// The control the event activated: a release over the control the press held.
    pub activated: Option<usize>,
    /// The row looks different, so it needs drawing again.
    pub redraw: bool,
}

impl Row {
    /// A row of `buttons`, from left to right, with its top left corner at the origin until it is placed.
    #[must_use]
    pub const fn new(buttons: Vec<Button>, theme: Theme) -> Self {
        Self {
            buttons,
            theme,
            top_left: Point::new(0.0, 0.0),
            hovered: None,
            held: None,
            focused: None,
        }
    }

    /// The row's width and height.
    #[must_use]
    pub fn size(&self) -> Size {
        let theme = &self.theme;
        let count = u16::try_from(self.buttons.len()).unwrap_or(u16::MAX);
        let controls = count * theme.control_size + count.saturating_sub(1) * theme.control_gap;
        Size::new(
            f32::from(controls + theme.row_side_padding * 2),
            f32::from(theme.control_size + theme.row_end_padding * 2),
        )
    }

    /// Puts the row's top left corner at `top_left`.
    pub const fn place_at(&mut self, top_left: Point) {
        self.top_left = top_left;
    }

    /// Gives the row another theme, such as on a change of appearance. The sizes it lays out with change too.
    pub const fn set_theme(&mut self, theme: Theme) {
        self.theme = theme;
    }

    /// Where the row is.
    #[must_use]
    pub fn rect(&self) -> Rect {
        Rect::new(self.top_left, self.size())
    }

    /// Where the control at `index` is, or `None` when the row has no such control.
    #[must_use]
    pub fn control_rect(&self, index: usize) -> Option<Rect> {
        if index >= self.buttons.len() {
            return None;
        }
        let theme = &self.theme;
        let step = f32::from(theme.control_size + theme.control_gap);
        let index = u16::try_from(index).ok()?;
        let size = f32::from(theme.control_size);
        Some(Rect::new(
            Point::new(
                f32::from(index).mul_add(step, self.top_left.x + f32::from(theme.row_side_padding)),
                self.top_left.y + f32::from(theme.row_end_padding),
            ),
            Size::new(size, size),
        ))
    }

    /// Whether `point` is over the row, on a control or between them.
    #[must_use]
    pub fn contains(&self, point: Point) -> bool {
        holds(self.rect(), point)
    }

    /// The control `point` is over, or `None` when it is over none.
    #[must_use]
    pub fn control_at(&self, point: Point) -> Option<usize> {
        (0..self.buttons.len()).find(|&index| {
            self.control_rect(index)
                .is_some_and(|rect| holds(rect, point))
        })
    }

    /// How the control at `index` looks now, or `None` when the row has no such control.
    #[must_use]
    pub fn control_look(&self, index: usize) -> Option<ControlLook> {
        let button = self.buttons.get(index)?;
        let held = self.held
            == Some(Held {
                control: index,
                pointer_over: true,
            });
        let hovered = button.enabled && self.held.is_none() && self.hovered == Some(index);
        Some(ControlLook {
            enabled: button.enabled,
            on: button.on,
            pointer: if held {
                PointerLook::Held
            } else if hovered {
                PointerLook::Hovered
            } else {
                PointerLook::Away
            },
            focused: self.focused == Some(index),
        })
    }

    /// Shows the control at `index` on or off, and says whether that changed how it looks.
    pub fn set_on(&mut self, index: usize, on: bool) -> bool {
        self.buttons
            .get_mut(index)
            .is_some_and(|button| std::mem::replace(&mut button.on, on) != on)
    }

    /// Enables or disables the control at `index`, and says whether that changed how it looks. Disabling the
    /// control the pointer holds lets go of it.
    pub fn set_enabled(&mut self, index: usize, enabled: bool) -> bool {
        if !enabled && self.held.is_some_and(|held| held.control == index) {
            self.held = None;
        }
        self.buttons
            .get_mut(index)
            .is_some_and(|button| std::mem::replace(&mut button.enabled, enabled) != enabled)
    }

    /// Gives the keyboard's focus to the control at `index`, or takes it from the row with `None`.
    pub const fn set_focused(&mut self, index: Option<usize>) {
        self.focused = index;
    }

    /// Follows a pointer event: the mouse hovers the control it is over, a primary press over a control holds it,
    /// and a release over the control held activates it. A press over the row is the row's even between controls,
    /// and so is everything the pointer does until its release while it holds a control.
    pub fn handle_pointer(&mut self, event: &PointerEvent) -> RowResponse {
        let before = self.looks();
        let primary = event.button == Some(PointerButton::Primary);
        let mut response = RowResponse::default();
        match event.phase {
            PointerPhase::Enter | PointerPhase::Move => {
                response.taken = self.follow_held(event.position, event.kind);
                self.hovered = (event.kind == PointerKind::Mouse)
                    .then(|| self.control_at(event.position))
                    .flatten();
            }
            PointerPhase::Down if primary => response.taken = self.hold(event.position, event.kind),
            PointerPhase::Up if primary => {
                if let Some(held) = self.held.take() {
                    response.taken = true;
                    response.activated = held.pointer_over.then_some(held.control);
                }
            }
            PointerPhase::Cancel => response.taken = self.held.take().is_some(),
            PointerPhase::Leave => self.hovered = None,
            _ => {}
        }
        response.redraw = self.looks() != before;
        response
    }

    /// Adds the row to a display list: its edge and backing, then each control's fill for how it looks, a ring if
    /// it is focused, and its label in the middle.
    pub fn draw(&self, display_list: &mut DisplayList) {
        self.draw_in(&self.theme, display_list);
    }

    /// Adds the row to a display list as [`Self::draw`] does, part way through a fade over `backdrop`: every
    /// colour keeps `opacity` 255ths of its own and takes the rest from the backdrop.
    pub fn draw_faded(&self, backdrop: Colour, opacity: u8, display_list: &mut DisplayList) {
        self.draw_in(&self.theme.faded_toward(backdrop, opacity), display_list);
    }

    fn draw_in(&self, theme: &Theme, display_list: &mut DisplayList) {
        let rect = self.rect();
        rounded(display_list, rect, theme.row_corner_radius, theme.row_edge);
        rounded(
            display_list,
            inset(rect, theme.row_edge_width),
            theme.row_corner_radius - theme.row_edge_width,
            theme.row_fill,
        );
        for (index, button) in self.buttons.iter().enumerate() {
            let (Some(rect), Some(look)) = (self.control_rect(index), self.control_look(index))
            else {
                continue;
            };
            draw_control_fill(theme, rect, look, display_list);
            let label = &button.label;
            let left = ((rect.size.width - label.width()) / 2.0).round();
            let top =
                (rect.size.height - f32::from(u16::try_from(label.height()).unwrap_or(0))) / 2.0;
            label.draw(
                Point::new(rect.origin.x + left, rect.origin.y + top.round()),
                theme.label_colours(button.enabled),
                display_list,
            );
        }
    }

    fn follow_held(&mut self, position: Point, kind: PointerKind) -> bool {
        let over = self
            .held
            .map(|held| self.control_under(position, kind) == Some(held.control));
        match (self.held.as_mut(), over) {
            (Some(held), Some(over)) => {
                held.pointer_over = over;
                true
            }
            _ => false,
        }
    }

    fn hold(&mut self, position: Point, kind: PointerKind) -> bool {
        if !self.contains(position) {
            return false;
        }
        self.held = self
            .control_under(position, kind)
            .filter(|&index| self.buttons[index].enabled)
            .map(|control| Held {
                control,
                pointer_over: true,
            });
        true
    }

    /// The control a pointer of `kind` at `point` takes: the one under a mouse or a pen, and for a finger the one
    /// whose column of the row it is in, from the middle of the gap on one side to the middle of the gap on the other
    /// and the row's edge at either end, the row's whole height.
    fn control_under(&self, point: Point, kind: PointerKind) -> Option<usize> {
        if kind != PointerKind::Finger {
            return self.control_at(point);
        }
        if !self.contains(point) || self.buttons.is_empty() {
            return None;
        }
        let theme = &self.theme;
        let step = f32::from(theme.control_size + theme.control_gap);
        let first_column_start = self.top_left.x + f32::from(theme.row_side_padding)
            - f32::from(theme.control_gap) / 2.0;
        let column = whole_pixels_at_most((point.x - first_column_start) / step);
        let last = self.buttons.len() - 1;
        Some(usize::try_from(column).unwrap_or(0).min(last))
    }

    fn looks(&self) -> Vec<Option<ControlLook>> {
        (0..self.buttons.len())
            .map(|index| self.control_look(index))
            .collect()
    }
}

fn draw_control_fill(theme: &Theme, rect: Rect, look: ControlLook, display_list: &mut DisplayList) {
    let fill = match (look.pointer, look.on) {
        (PointerLook::Held, _) => Some(theme.held_fill),
        (_, true) => Some(theme.on_fill),
        (PointerLook::Hovered, false) => Some(theme.hovered_fill),
        (PointerLook::Away, false) => None,
    };
    let radius = theme.control_corner_radius;
    if look.focused {
        rounded(display_list, rect, radius, theme.focus_ring);
        let ring = theme.focus_ring_width;
        rounded(
            display_list,
            inset(rect, ring),
            radius - ring,
            fill.unwrap_or(theme.row_fill),
        );
    } else if let Some(fill) = fill {
        rounded(display_list, rect, radius, fill);
    }
}

fn holds(rect: Rect, point: Point) -> bool {
    (rect.origin.x..rect.origin.x + rect.size.width).contains(&point.x)
        && (rect.origin.y..rect.origin.y + rect.size.height).contains(&point.y)
}

fn inset(rect: Rect, by: u16) -> Rect {
    let by = f32::from(by);
    Rect::new(
        Point::new(rect.origin.x + by, rect.origin.y + by),
        Size::new(
            by.mul_add(-2.0, rect.size.width),
            by.mul_add(-2.0, rect.size.height),
        ),
    )
}

fn rounded(display_list: &mut DisplayList, rect: Rect, corner_radius: u16, colour: Colour) {
    display_list.push(DisplayItem::FillRoundedRect {
        rect,
        corner_radius: f32::from(corner_radius),
        colour,
    });
}
