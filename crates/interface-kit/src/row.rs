use drawing::{DisplayItem, DisplayList, Group};
use geometry::{Point, Rect, Scale, Size};
use host_contract::{HostTime, PointerButton, PointerEvent, PointerKind, PointerPhase};

use crate::{
    Button, ButtonShape, ControlDescription, ControlId, ControlState, ControlStates, Theme,
};
use segment_choice::SegmentChoice;

mod bar_drawing;
mod row_view;
mod segment_choice;

pub use bar_drawing::{
    ShownControl, control_fill_rect, draw_control, draw_divider_line, draw_glass, draw_raised_fill,
    draw_segment_track, raised_fill_rect, segment_track_rect,
};
pub use row_view::{PlacedRow, bar_row};

/// Controls and dividers laid out side by side in one row on a rounded bar of glass, which follows the pointer over
/// them, scrolled sideways inside the bar.
///
/// How far it is scrolled is its user's to give, as a [`crate::ScrollView`] holds it.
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
    scroll_offset: f32,
    hovered: Option<usize>,
    press: Option<Press>,
    focused: Option<usize>,
    now: HostTime,
    segment_choices: Vec<SegmentChoice>,
    device_scale: Scale,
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
            scroll_offset: 0.0,
            hovered: None,
            press: None,
            focused: None,
            now: HostTime(std::time::Duration::ZERO),
            segment_choices: Vec::new(),
            device_scale: Scale(1.0),
        }
    }

    /// Puts `items` in place of the row's, letting go of what the pointer held.
    pub fn set_items(&mut self, items: Vec<RowItem>) {
        self.items = items;
        self.hovered = None;
        self.press = None;
    }

    /// The width of the row's items and its padding: how wide it is unless it is given a width.
    #[must_use]
    pub fn content_width(&self) -> f32 {
        let sizes = &self.theme.sizes;
        let (_, end) = self.item_spans().last().copied().unwrap_or((0.0, 0.0));
        end + f32::from(sizes.row_side_padding * 2)
    }

    /// Gives the row a width of its own, or with `None` makes it as wide as its items. A row narrower than its items
    /// shows them scrolled sideways.
    pub const fn set_width(&mut self, width: Option<f32>) {
        self.width = width;
    }

    /// Draws and hits its items `offset` pixels along from its leading end, past either end while a scroller
    /// bounces.
    pub const fn set_scroll_offset(&mut self, offset: f32) {
        self.scroll_offset = offset;
    }

    /// How far along from its leading end its items are drawn.
    #[must_use]
    pub const fn scroll_offset(&self) -> f32 {
        self.scroll_offset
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
    pub const fn set_theme(&mut self, theme: Theme) {
        self.theme = theme;
    }

    /// Tells the row how many device pixels make one of its pixels on the screen it is drawn for, so that what it
    /// draws on the device pixels, such as a plus, lands on them. Until it is told, it draws for a scale of 1.
    pub const fn set_device_scale(&mut self, scale: Scale) {
        self.device_scale = scale;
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
        self.rect().contains(point)
    }

    /// The control `point` is over, inside the row, or `None` when it is over none.
    #[must_use]
    pub fn control_at(&self, point: Point) -> Option<usize> {
        if !self.contains(point) {
            return None;
        }
        (0..self.control_count()).find(|&index| {
            self.control_rect(index)
                .is_some_and(|rect| rect.contains(point))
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

    /// The control at `index` described as `id`, a part of `parent`: its button's role and label, where it is
    /// clipped to the row, and whether it is disabled, on or focused; `None` when the row has no such
    /// control. One scrolled wholly out of the row is described at the row's nearer end, with no width.
    #[must_use]
    pub fn control_description(
        &self,
        index: usize,
        id: ControlId,
        parent: Option<ControlId>,
    ) -> Option<ControlDescription> {
        let button = self.button(index)?;
        let look = self.control_look(index)?;
        let rect = self.control_rect(index)?;
        let row = self.rect();
        let shown = row.overlap(rect).unwrap_or_else(|| {
            let nearer_end = if rect.origin.x < row.origin.x {
                row.origin.x
            } else {
                row.origin.x + row.size.width
            };
            Rect::new(
                Point::new(nearer_end, rect.origin.y),
                Size::new(0.0, rect.size.height),
            )
        });
        Some(ControlDescription {
            id,
            parent,
            role: button.role,
            label: button.label.clone(),
            value: None,
            rect: shown,
            states: ControlStates::NONE
                .with_if(ControlState::Disabled, !look.enabled)
                .with_if(ControlState::On, look.on)
                .with_if(ControlState::Focused, look.focused),
            place_in_set: None,
            problem: None,
        })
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
    /// and so is everything the pointer does until its release, or until the press is cancelled, as when a scroller
    /// takes the touch for a scroll, which activates nothing.
    pub fn handle_pointer(&mut self, event: &PointerEvent) -> RowResponse {
        let before = self.looks();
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
                        .filter(|held| held.pointer_over)
                        .map(|held| held.control);
                }
            }
            PointerPhase::Cancel => response.taken = self.press.take().is_some(),
            PointerPhase::Leave => self.hovered = None,
            _ => {}
        }
        response.redraw = self.looks() != before;
        response
    }

    /// Adds the row to a display list: its shadow, see-through fill and hairline edge, then, clipped to the bar, its
    /// items from the leading end: a divider's line, the track and raised fill of a segmented control before its
    /// segments, and each control's fill for how it looks, a ring if it is focused, and its label or picture in the
    /// middle.
    pub fn draw(&self, display_list: &mut DisplayList) {
        self.draw_in(&self.theme, display_list);
    }

    /// Adds the row to a display list as [`Self::draw`] does, part way through a fade: the row drawn whole is laid
    /// over what is behind it at `opacity` 255ths, from 0 for not drawn to 255 for drawn whole.
    pub fn draw_faded(&self, opacity: u8, display_list: &mut DisplayList) {
        if opacity == u8::MAX {
            self.draw(display_list);
            return;
        }
        let mut items = DisplayList::new();
        self.draw_in(&self.theme, &mut items);
        display_list.push(DisplayItem::Group(Group::new(items).faded(opacity)));
    }

    fn follow_press(&mut self, position: Point, kind: PointerKind) -> bool {
        let Some(mut press) = self.press else {
            return false;
        };
        if let Some(held) = press.held.as_mut() {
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
        self.press = Some(Press { held });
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
        self.top_left.x + f32::from(self.theme.sizes.row_side_padding) - self.scroll_offset
    }

    fn item_spans(&self) -> Vec<(f32, f32)> {
        let sizes = &self.theme.sizes;
        let gap = f32::from(sizes.control_gap);
        let mut spans = Vec::with_capacity(self.items.len());
        let mut next = 0.0;
        let mut after_segment = false;
        for item in &self.items {
            let (width, segment) = match item {
                RowItem::Divider => (
                    f32::from(sizes.divider_width + sizes.divider_side_room * 2),
                    false,
                ),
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
