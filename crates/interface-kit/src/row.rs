use drawing::{Colour, DisplayItem, DisplayList, Path, PathStep};
use geometry::{Point, Rect, Size};
use host_contract::{PointerButton, PointerEvent, PointerKind, PointerPhase};

use crate::button::Face;
use crate::{Button, ButtonShape, Theme};

/// Controls and dividers laid out side by side in one row on a rounded bar of glass, which follows the pointer over
/// them and scrolls sideways inside the bar when the row is wider than the bar.
///
/// The row is placed by its top left corner. Its height follows from its theme, and its width is its controls'
/// width unless it is given a width of its own. A control is found by its index among the row's controls, counted
/// from the leading end from 0; dividers are not counted.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    items: Vec<RowItem>,
    theme: Theme,
    top_left: Point,
    width: Option<f32>,
    scrolled: f32,
    hovered: Option<usize>,
    press: Option<Press>,
    focused: Option<usize>,
}

/// One item of a row.
#[derive(Clone, Debug, PartialEq)]
pub enum RowItem {
    /// A control.
    Control(Button),
    /// A line between two groups of controls.
    Divider,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Press {
    held: Option<Held>,
    pressed_x: f32,
    scrolled_at_press: f32,
    dragging: bool,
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

const SHADOW_LAYERS: u8 = 3;

impl Row {
    /// A row of `buttons`, from the leading end, with its top left corner at the origin until it is placed.
    #[must_use]
    pub fn new(buttons: Vec<Button>, theme: Theme) -> Self {
        Self::of_items(buttons.into_iter().map(RowItem::Control).collect(), theme)
    }

    /// A row of `items`, from the leading end, with its top left corner at the origin until it is placed.
    #[must_use]
    pub const fn of_items(items: Vec<RowItem>, theme: Theme) -> Self {
        Self {
            items,
            theme,
            top_left: Point::new(0.0, 0.0),
            width: None,
            scrolled: 0.0,
            hovered: None,
            press: None,
            focused: None,
        }
    }

    /// Puts `items` in place of the row's, keeping how far it is scrolled as far as the new items allow, and letting
    /// go of what the pointer held.
    pub fn set_items(&mut self, items: Vec<RowItem>) {
        self.items = items;
        self.hovered = None;
        self.press = None;
        self.keep_scroll_within_ends();
    }

    /// The width of the row's items and its padding: how wide it is unless it is given a width.
    #[must_use]
    pub fn content_width(&self) -> f32 {
        let sizes = &self.theme.sizes;
        let (_, end) = self.item_spans().last().copied().unwrap_or((0.0, 0.0));
        end + f32::from(sizes.row_side_padding * 2)
    }

    /// Gives the row a width of its own, or with `None` makes it as wide as its items. A row narrower than its items
    /// scrolls them sideways.
    pub fn set_width(&mut self, width: Option<f32>) {
        self.width = width;
        self.keep_scroll_within_ends();
    }

    /// Scrolls the row back to its leading end.
    pub const fn scroll_to_leading_end(&mut self) {
        self.scrolled = 0.0;
    }

    /// The row's width and height.
    #[must_use]
    pub fn size(&self) -> Size {
        let sizes = &self.theme.sizes;
        Size::new(
            self.width.unwrap_or_else(|| self.content_width()),
            f32::from(sizes.control_size + sizes.row_end_padding * 2),
        )
    }

    /// Puts the row's top left corner at `top_left`.
    pub const fn place_at(&mut self, top_left: Point) {
        self.top_left = top_left;
    }

    /// Gives the row another theme, such as on a change of appearance. The sizes it lays out with change too.
    pub fn set_theme(&mut self, theme: Theme) {
        self.theme = theme;
        self.keep_scroll_within_ends();
    }

    /// Where the row is.
    #[must_use]
    pub fn rect(&self) -> Rect {
        Rect::new(self.top_left, self.size())
    }

    /// Where the control at `index` is, scrolled with the row and perhaps outside it, or `None` when the row has no
    /// such control.
    #[must_use]
    pub fn control_rect(&self, index: usize) -> Option<Rect> {
        let item = self.item_of_control(index)?;
        let (start, end) = self.item_spans()[item];
        let sizes = &self.theme.sizes;
        Some(Rect::new(
            Point::new(
                self.content_left() + start,
                self.top_left.y + f32::from(sizes.row_end_padding),
            ),
            Size::new(end - start, f32::from(sizes.control_size)),
        ))
    }

    /// Whether `point` is over the row, on a control or between them.
    #[must_use]
    pub fn contains(&self, point: Point) -> bool {
        holds(self.rect(), point)
    }

    /// The control `point` is over, inside the row, or `None` when it is over none.
    #[must_use]
    pub fn control_at(&self, point: Point) -> Option<usize> {
        if !self.contains(point) {
            return None;
        }
        (0..self.control_count()).find(|&index| {
            self.control_rect(index)
                .is_some_and(|rect| holds(rect, point))
        })
    }

    /// How the control at `index` looks now, or `None` when the row has no such control.
    #[must_use]
    pub fn control_look(&self, index: usize) -> Option<ControlLook> {
        let button = self.button(index)?;
        let held = self.held()
            == Some(Held {
                control: index,
                pointer_over: true,
            });
        let hovered = button.enabled && self.press.is_none() && self.hovered == Some(index);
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
        self.button_mut(index)
            .is_some_and(|button| std::mem::replace(&mut button.on, on) != on)
    }

    /// Enables or disables the control at `index`, and says whether that changed how it looks. Disabling the
    /// control the pointer holds lets go of it.
    pub fn set_enabled(&mut self, index: usize, enabled: bool) -> bool {
        if !enabled
            && let Some(press) = self.press.as_mut()
            && press.held.is_some_and(|held| held.control == index)
        {
            press.held = None;
        }
        self.button_mut(index)
            .is_some_and(|button| std::mem::replace(&mut button.enabled, enabled) != enabled)
    }

    /// Gives the control at `index` another button, such as one with another picture, keeping whether it is on and
    /// enabled, and says whether that changed how it looks.
    pub fn set_button(&mut self, index: usize, mut button: Button) -> bool {
        self.button_mut(index).is_some_and(|kept| {
            button.on = kept.on;
            button.enabled = kept.enabled;
            std::mem::replace(kept, button.clone()) != button
        })
    }

    /// Gives the keyboard's focus to the control at `index`, or takes it from the row with `None`.
    pub const fn set_focused(&mut self, index: Option<usize>) {
        self.focused = index;
    }

    /// Follows a pointer event: the mouse hovers the control it is over, a primary press over a control holds it,
    /// and a release over the control held activates it. A press over the row is the row's even between controls,
    /// and so is everything the pointer does until its release. Once a press moves along the row by the theme's drag
    /// distance it drags the row instead: the held control lets go, and the row scrolls with the pointer, kept
    /// between its ends.
    pub fn handle_pointer(&mut self, event: &PointerEvent) -> RowResponse {
        let before = (self.looks(), self.scrolled);
        let primary = event.button == Some(PointerButton::Primary);
        let mut response = RowResponse::default();
        match event.phase {
            PointerPhase::Enter | PointerPhase::Move => {
                response.taken = self.follow_press(event.position, event.kind);
                self.hovered = (event.kind == PointerKind::Mouse)
                    .then(|| self.control_at(event.position))
                    .flatten();
            }
            PointerPhase::Down if primary => response.taken = self.hold(event.position, event.kind),
            PointerPhase::Up if primary => {
                if let Some(press) = self.press.take() {
                    response.taken = true;
                    response.activated = press
                        .held
                        .filter(|held| held.pointer_over && !press.dragging)
                        .map(|held| held.control);
                }
            }
            PointerPhase::Cancel => response.taken = self.press.take().is_some(),
            PointerPhase::Leave => self.hovered = None,
            _ => {}
        }
        response.redraw = (self.looks(), self.scrolled) != before;
        response
    }

    /// Adds the row to a display list: its shadow, edge and see-through fill, then, clipped to the bar, its
    /// dividers, the tracks of its segments, and each control's fill for how it looks, a ring if it is focused, and
    /// its label or picture in the middle.
    pub fn draw(&self, display_list: &mut DisplayList) {
        self.draw_in(&self.theme, display_list);
    }

    /// Adds the row to a display list as [`Self::draw`] does, part way through a fade: every colour keeps `opacity`
    /// 255ths of how opaque it is, from 0 for not drawn to 255 for drawn whole.
    pub fn draw_faded(&self, opacity: u8, display_list: &mut DisplayList) {
        self.draw_in(&self.theme.faded(opacity), display_list);
    }

    fn draw_in(&self, theme: &Theme, display_list: &mut DisplayList) {
        let rect = self.rect();
        let radius = rect.size.height / 2.0;
        for layer in (1..=SHADOW_LAYERS).rev() {
            let layer = f32::from(layer);
            let shadow = Rect::new(
                Point::new(rect.origin.x - layer + 1.0, rect.origin.y + layer),
                Size::new(
                    rect.size.width + 2.0 * (layer - 1.0),
                    rect.size.height + 2.0 * (layer - 1.0),
                ),
            );
            rounded(display_list, shadow, radius + layer - 1.0, theme.row_shadow);
        }
        rounded(display_list, rect, radius, theme.row_edge);
        rounded(display_list, inset(rect, 1.0), radius - 1.0, theme.row_fill);
        let mut inside = DisplayList::new();
        self.draw_segment_tracks(theme, &mut inside);
        for (index, item) in self.items.iter().enumerate() {
            if *item == RowItem::Divider {
                self.draw_divider(theme, index, &mut inside);
            }
        }
        for index in 0..self.control_count() {
            self.draw_control(theme, index, &mut inside);
        }
        display_list.push(DisplayItem::Clip {
            rect,
            corner_radius: radius,
            items: inside,
        });
    }

    fn draw_divider(&self, theme: &Theme, item: usize, display_list: &mut DisplayList) {
        let sizes = &theme.sizes;
        let (start, _) = self.item_spans()[item];
        let height = f32::from(sizes.divider_height);
        let middle = self.rect().origin.y + self.rect().size.height / 2.0;
        display_list.push(DisplayItem::FillRect {
            rect: Rect::new(
                Point::new(
                    self.content_left() + start + f32::from(sizes.divider_side_room),
                    middle - height / 2.0,
                ),
                Size::new(1.0, height),
            ),
            colour: theme.divider,
        });
    }

    fn draw_segment_tracks(&self, theme: &Theme, display_list: &mut DisplayList) {
        let mut run: Option<(Rect, Rect)> = None;
        for index in 0..=self.control_count() {
            let segment = self
                .button(index)
                .filter(|button| button.shape == ButtonShape::Segment)
                .and_then(|_| self.segment_rect(theme, index));
            run = match (run, segment) {
                (Some((first, _)), Some(rect)) => Some((first, rect)),
                (None, Some(rect)) => Some((rect, rect)),
                (Some((first, last)), None) => {
                    let track = Rect::new(
                        first.origin,
                        Size::new(
                            last.origin.x + last.size.width - first.origin.x,
                            first.size.height,
                        ),
                    );
                    rounded(display_list, track, track.size.height / 2.0, theme.segment_track);
                    None
                }
                (None, None) => None,
            };
        }
    }

    fn segment_rect(&self, theme: &Theme, index: usize) -> Option<Rect> {
        let rect = self.control_rect(index)?;
        let height = f32::from(theme.sizes.segment_track_height);
        Some(Rect::new(
            Point::new(
                rect.origin.x,
                rect.origin.y + (rect.size.height - height) / 2.0,
            ),
            Size::new(rect.size.width, height),
        ))
    }

    fn draw_control(&self, theme: &Theme, index: usize, display_list: &mut DisplayList) {
        let (Some(button), Some(rect), Some(look)) = (
            self.button(index),
            self.control_rect(index),
            self.control_look(index),
        ) else {
            return;
        };
        let fill_rect = if button.shape == ButtonShape::Segment {
            self.segment_rect(theme, index)
                .map_or(rect, |segment| inset(segment, 2.0))
        } else {
            rect
        };
        let radius = fill_rect.size.width.min(fill_rect.size.height) / 2.0;
        let fill = match (look.pointer, look.on, button.shape) {
            (PointerLook::Held, _, _) => Some(theme.held_fill),
            (_, true, ButtonShape::Segment) => Some(theme.segment_on_fill),
            (_, true, _) => Some(theme.on_fill),
            (PointerLook::Hovered, false, _) => Some(theme.hovered_fill),
            (PointerLook::Away, false, _) => None,
        };
        if look.on && look.pointer == PointerLook::Held && button.shape == ButtonShape::Segment {
            rounded(display_list, fill_rect, radius, theme.segment_on_fill);
        }
        if let Some(fill) = fill {
            rounded(display_list, fill_rect, radius, fill);
        }
        if look.focused {
            let ring = f32::from(theme.sizes.focus_ring_width);
            display_list.push(DisplayItem::StrokePath {
                path: capsule_path(inset(rect, ring / 2.0)),
                width: ring,
                colour: theme.focus_ring,
            });
        }
        draw_face(theme, button, rect, display_list);
    }

    fn follow_press(&mut self, position: Point, kind: PointerKind) -> bool {
        let Some(mut press) = self.press else {
            return false;
        };
        let moved = position.x - press.pressed_x;
        if !press.dragging && moved.abs() >= f32::from(self.theme.sizes.drag_distance) {
            press.dragging = true;
            press.held = None;
        }
        if press.dragging {
            self.scrolled = press.scrolled_at_press - moved;
            self.keep_scroll_within_ends();
        } else if let Some(held) = press.held.as_mut() {
            held.pointer_over = self.control_under(position, kind) == Some(held.control);
        }
        self.press = Some(press);
        true
    }

    fn hold(&mut self, position: Point, kind: PointerKind) -> bool {
        if !self.contains(position) {
            return false;
        }
        let held = self
            .control_under(position, kind)
            .filter(|&index| self.button(index).is_some_and(|button| button.enabled))
            .map(|control| Held {
                control,
                pointer_over: true,
            });
        self.press = Some(Press {
            held,
            pressed_x: position.x,
            scrolled_at_press: self.scrolled,
            dragging: false,
        });
        true
    }

    fn control_under(&self, point: Point, kind: PointerKind) -> Option<usize> {
        if kind != PointerKind::Finger {
            return self.control_at(point);
        }
        if !self.contains(point) {
            return None;
        }
        let rects: Vec<Rect> = (0..self.control_count())
            .filter_map(|index| self.control_rect(index))
            .collect();
        let last = rects.len().checked_sub(1)?;
        Some(
            rects
                .windows(2)
                .position(|pair| {
                    let between =
                        f32::midpoint(pair[0].origin.x + pair[0].size.width, pair[1].origin.x);
                    point.x < between
                })
                .unwrap_or(last),
        )
    }

    fn held(&self) -> Option<Held> {
        self.press.and_then(|press| press.held)
    }

    fn looks(&self) -> Vec<Option<ControlLook>> {
        (0..self.control_count())
            .map(|index| self.control_look(index))
            .collect()
    }

    fn content_left(&self) -> f32 {
        self.top_left.x + f32::from(self.theme.sizes.row_side_padding) - self.scrolled
    }

    fn keep_scroll_within_ends(&mut self) {
        let farthest = (self.content_width() - self.size().width).max(0.0);
        self.scrolled = self.scrolled.clamp(0.0, farthest);
    }

    fn item_spans(&self) -> Vec<(f32, f32)> {
        let sizes = &self.theme.sizes;
        let gap = f32::from(sizes.control_gap);
        let mut spans = Vec::with_capacity(self.items.len());
        let mut next = 0.0;
        let mut after_segment = false;
        for item in &self.items {
            let (width, segment) = match item {
                RowItem::Divider => (f32::from(1 + sizes.divider_side_room * 2), false),
                RowItem::Control(button) => (
                    button.width(&self.theme),
                    button.shape == ButtonShape::Segment,
                ),
            };
            if segment && !after_segment {
                next += f32::from(sizes.segment_lead);
            }
            let start = if segment && after_segment {
                next - gap
            } else {
                next
            };
            spans.push((start, start + width));
            next = start + width + gap;
            after_segment = segment;
        }
        spans
    }

    fn control_count(&self) -> usize {
        self.items
            .iter()
            .filter(|item| matches!(item, RowItem::Control(_)))
            .count()
    }

    fn item_of_control(&self, index: usize) -> Option<usize> {
        self.items
            .iter()
            .enumerate()
            .filter(|(_, item)| matches!(item, RowItem::Control(_)))
            .nth(index)
            .map(|(item, _)| item)
    }

    fn button(&self, index: usize) -> Option<&Button> {
        match self.items.get(self.item_of_control(index)?)? {
            RowItem::Control(button) => Some(button),
            RowItem::Divider => None,
        }
    }

    fn button_mut(&mut self, index: usize) -> Option<&mut Button> {
        let item = self.item_of_control(index)?;
        match self.items.get_mut(item)? {
            RowItem::Control(button) => Some(button),
            RowItem::Divider => None,
        }
    }
}

fn draw_face(theme: &Theme, button: &Button, rect: Rect, display_list: &mut DisplayList) {
    match &button.face {
        Face::Text(label) => {
            let left = ((rect.size.width - label.width()) / 2.0).round();
            let top =
                (rect.size.height - f32::from(u16::try_from(label.height()).unwrap_or(0))) / 2.0;
            label.draw(
                Point::new(rect.origin.x + left, rect.origin.y + top.round()),
                theme.label_colours(button.enabled),
                display_list,
            );
        }
        Face::Picture(picture) => {
            let size = f32::from(theme.sizes.picture_size);
            let picture_rect = Rect::new(
                Point::new(
                    rect.origin.x + (rect.size.width - size) / 2.0,
                    rect.origin.y + (rect.size.height - size) / 2.0,
                ),
                Size::new(size, size),
            );
            picture.draw(picture_rect, theme.ink_for(button.enabled), display_list);
        }
    }
}

fn holds(rect: Rect, point: Point) -> bool {
    (rect.origin.x..rect.origin.x + rect.size.width).contains(&point.x)
        && (rect.origin.y..rect.origin.y + rect.size.height).contains(&point.y)
}

fn inset(rect: Rect, by: f32) -> Rect {
    Rect::new(
        Point::new(rect.origin.x + by, rect.origin.y + by),
        Size::new(
            by.mul_add(-2.0, rect.size.width),
            by.mul_add(-2.0, rect.size.height),
        ),
    )
}

fn rounded(display_list: &mut DisplayList, rect: Rect, corner_radius: f32, colour: Colour) {
    display_list.push(DisplayItem::FillRoundedRect {
        rect,
        corner_radius,
        colour,
    });
}

const QUARTER_CIRCLE_PULL: f32 = 0.552_284_8;

fn capsule_path(rect: Rect) -> Path {
    let radius = rect.size.width.min(rect.size.height) / 2.0;
    let pull = radius * QUARTER_CIRCLE_PULL;
    let (left, top) = (rect.origin.x, rect.origin.y);
    let (right, bottom) = (left + rect.size.width, top + rect.size.height);
    let point = Point::new;
    Path::new(vec![
        PathStep::MoveTo(point(left + radius, top)),
        PathStep::LineTo(point(right - radius, top)),
        PathStep::CubicTo(
            point(right - radius + pull, top),
            point(right, top + radius - pull),
            point(right, top + radius),
        ),
        PathStep::LineTo(point(right, bottom - radius)),
        PathStep::CubicTo(
            point(right, bottom - radius + pull),
            point(right - radius + pull, bottom),
            point(right - radius, bottom),
        ),
        PathStep::LineTo(point(left + radius, bottom)),
        PathStep::CubicTo(
            point(left + radius - pull, bottom),
            point(left, bottom - radius + pull),
            point(left, bottom - radius),
        ),
        PathStep::LineTo(point(left, top + radius)),
        PathStep::CubicTo(
            point(left, top + radius - pull),
            point(left + radius - pull, top),
            point(left + radius, top),
        ),
    ])
}
