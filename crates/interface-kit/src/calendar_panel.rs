use geometry::{Point, Rect, Size};
use host_contract::{
    HostEvent, HostEventKind, HostRequest, HostTime, Key, KeyEvent, KeyState, ModifierKey,
    NamedKey, PointerEvent, PointerPhase,
};
use text_layout::{Fonts, Paragraph, ParagraphLayout};

use crate::calendar::{Calendar, CalendarContent, CalendarDay};
use crate::one_line::width_of;
use crate::{BarAppearance, ControlId, Theme};

mod calendar_view;
mod drawing;

pub use calendar_view::{CalendarEvents, CalendarShown, calendar};

const CANCEL: usize = 0;
const SET: usize = 1;
const CANCEL_PART: u64 = 3;
const SET_PART: u64 = 4;

/// How a calendar's panel opens: from a control, inside a room, by a key or the pointer, at a time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CalendarPanelOpening {
    /// The control it opens from, which it is placed below as a menu is.
    pub from: Rect,
    /// The room it stays inside: the app area less what covers it.
    pub within: Rect,
    /// Whether a key opened it, so that the focus shows from the start.
    pub by_key: bool,
    /// When it opened.
    pub time: HostTime,
}

/// What a calendar's panel did with an event.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CalendarPanelResponse {
    /// The event was the panel's, so nothing under it takes it.
    pub taken: bool,
    /// It looks different, so that a frame is wanted.
    pub redraw: bool,
    /// Set was pressed with this day chosen, after which the panel closed.
    pub set: Option<CalendarDay>,
    /// It was cancelled, by Cancel, Escape or a press outside it, after which it closed.
    pub cancelled: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PanelStop {
    Calendar,
    Button(usize),
}

#[derive(Clone, Debug, PartialEq)]
struct PanelButton {
    label: &'static str,
    rect: Rect,
    words: ParagraphLayout,
}

/// A [`Calendar`] with Cancel and Set below it, in a panel that floats beside the control it opened from, as a
/// mouse shows it.
///
/// It is placed as a menu is and comes and goes as one does, dims nothing, and takes no keyboard's focus: its user
/// offers it every event first while it is open. Inside it the keys move between the calendar and its buttons with
/// Tab, Escape cancels, Return sets the chosen day unless Cancel has the focus, and Space presses the focused
/// button. A press outside it is taken and cancels it.
#[derive(Clone, Debug, PartialEq)]
pub struct CalendarPanel {
    calendar: Calendar,
    theme: Theme,
    rect: Rect,
    buttons: [PanelButton; 2],
    stop: PanelStop,
    focus_shows: bool,
    hovered: Option<usize>,
    held: Option<usize>,
    appearance: BarAppearance,
    grows_from: Point,
}

impl CalendarPanel {
    /// Opens a panel of a calendar of `content` as `opening` says, laying out its words with `fonts`.
    #[must_use]
    pub fn open(
        content: CalendarContent,
        opening: CalendarPanelOpening,
        theme: Theme,
        fonts: &mut Fonts,
    ) -> Self {
        let sizes = theme.sizes;
        let padding = f32::from(sizes.calendar_panel_padding);
        let calendar_size = Calendar::size(&theme);
        let size = Size::new(
            padding.mul_add(2.0, calendar_size.width),
            padding.mul_add(
                3.0,
                calendar_size.height + f32::from(sizes.dialog_button_height),
            ),
        );
        let rect = placed(size, opening, &theme);
        let mut calendar = Calendar::new(content, theme);
        calendar.lay_out_words(fonts);
        calendar.place(Point::new(rect.origin.x + padding, rect.origin.y + padding));
        let buttons = lay_out_buttons(rect, &theme, fonts);
        let mut appearance = BarAppearance::default();
        appearance.show(true, opening.time, theme.bar_motion);
        Self {
            calendar,
            theme,
            rect,
            buttons,
            stop: PanelStop::Calendar,
            focus_shows: opening.by_key,
            hovered: None,
            held: None,
            appearance,
            grows_from: Point::new(
                opening.from.origin.x + opening.from.size.width / 2.0,
                rect.origin.y,
            ),
        }
    }

    /// The day chosen now.
    #[must_use]
    pub const fn chosen(&self) -> CalendarDay {
        self.calendar.chosen()
    }

    /// Whether it is open, rather than closing or closed.
    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.appearance.is_shown()
    }

    /// Closes it at `time`. It goes as a menu does, and takes nothing while it goes.
    pub fn close(&mut self, time: HostTime) {
        self.appearance.show(false, time, self.theme.bar_motion);
        self.held = None;
        self.hovered = None;
    }

    /// Whether it has gone wholly after closing, so that its user can let go of it.
    #[must_use]
    pub fn is_gone(&self, time: HostTime) -> bool {
        !self.is_open() && self.appearance.is_still(time, self.theme.bar_motion)
    }

    /// Whether nothing of its own moves at `time`.
    #[must_use]
    pub fn is_still(&self, time: HostTime) -> bool {
        self.appearance.is_still(time, self.theme.bar_motion)
    }

    /// What it asks of the host: a frame while it comes or goes.
    pub fn drain_requests(&self, time: HostTime, requests: &mut Vec<HostRequest>) {
        if !self.is_still(time) {
            requests.push(HostRequest::Frame);
        }
    }

    /// Whether `point` lies on it while it is open.
    #[must_use]
    pub fn contains(&self, point: Point) -> bool {
        self.is_open() && self.rect.contains(point)
    }

    /// Takes the events that are its own while it is open: the pointer anywhere, since a press outside it cancels
    /// it and is taken, and its keys. It closes itself when set or cancelled.
    pub fn handle_event(&mut self, event: &HostEvent, fonts: &mut Fonts) -> CalendarPanelResponse {
        if !self.is_open() {
            return CalendarPanelResponse::default();
        }
        let looks = (self.stop, self.focus_shows, self.hovered, self.held);
        let mut response = match &event.kind {
            HostEventKind::Pointer(pointer) => self.take_pointer(pointer, fonts),
            HostEventKind::Key(key) => self.take_key(key, fonts),
            _ => CalendarPanelResponse::default(),
        };
        if response.set.is_some() || response.cancelled {
            self.close(event.time);
            response.redraw = true;
        }
        response.redraw |= looks != (self.stop, self.focus_shows, self.hovered, self.held);
        response
    }

    fn take_pointer(&mut self, pointer: &PointerEvent, fonts: &mut Fonts) -> CalendarPanelResponse {
        let inside = self.rect.contains(pointer.position);
        let over = self
            .buttons
            .iter()
            .position(|button| button.rect.contains(pointer.position));
        let mut response = CalendarPanelResponse {
            taken: inside || self.held.is_some(),
            ..CalendarPanelResponse::default()
        };
        match pointer.phase {
            PointerPhase::Down if !inside => {
                return CalendarPanelResponse {
                    taken: true,
                    cancelled: true,
                    ..response
                };
            }
            PointerPhase::Down if over.is_some() => {
                self.focus_shows = false;
                self.held = over;
                return response;
            }
            PointerPhase::Up if self.held.is_some() => {
                let held = self.held.take();
                if held.is_some() && held == over {
                    return self.press(held.unwrap_or(CANCEL), response);
                }
                return response;
            }
            PointerPhase::Enter | PointerPhase::Move | PointerPhase::Leave => {
                self.hovered = over.filter(|_| pointer.phase != PointerPhase::Leave);
            }
            PointerPhase::Down => self.focus_shows = false,
            PointerPhase::Up | PointerPhase::Cancel => self.held = None,
        }
        let calendar = self.calendar.handle_pointer(pointer);
        self.calendar.lay_out_words(fonts);
        response.taken |= calendar.taken;
        response.redraw |= calendar.redraw;
        response
    }

    fn take_key(&mut self, key: &KeyEvent, fonts: &mut Fonts) -> CalendarPanelResponse {
        let taken = CalendarPanelResponse {
            taken: true,
            ..CalendarPanelResponse::default()
        };
        if key.state != KeyState::Pressed {
            return CalendarPanelResponse::default();
        }
        match &key.key {
            Key::Named(NamedKey::Escape) => self.press(CANCEL, taken),
            Key::Named(NamedKey::Enter) => match self.stop {
                PanelStop::Button(CANCEL) => self.press(CANCEL, taken),
                _ => self.press(SET, taken),
            },
            Key::Character(text) if text == " " => match self.stop {
                PanelStop::Button(button) => self.press(button, taken),
                PanelStop::Calendar => taken,
            },
            Key::Named(NamedKey::Tab) => {
                self.move_focus(key.modifiers.contains(ModifierKey::Shift));
                taken
            }
            _ if self.stop == PanelStop::Calendar => {
                let calendar = self.calendar.handle_key(key);
                self.calendar.lay_out_words(fonts);
                if calendar.taken {
                    self.focus_shows = true;
                }
                CalendarPanelResponse {
                    taken: calendar.taken,
                    redraw: calendar.redraw,
                    ..CalendarPanelResponse::default()
                }
            }
            _ => CalendarPanelResponse::default(),
        }
    }

    fn move_focus(&mut self, backward: bool) {
        let stops = [
            PanelStop::Calendar,
            PanelStop::Button(CANCEL),
            PanelStop::Button(SET),
        ];
        let place = stops
            .iter()
            .position(|stop| *stop == self.stop)
            .unwrap_or(0);
        let next = (place + if backward { 2 } else { 1 }) % stops.len();
        self.stop = stops[next];
        self.focus_shows = true;
    }

    const fn press(&self, button: usize, response: CalendarPanelResponse) -> CalendarPanelResponse {
        if button == SET {
            CalendarPanelResponse {
                set: Some(self.calendar.chosen()),
                ..response
            }
        } else {
            CalendarPanelResponse {
                cancelled: true,
                ..response
            }
        }
    }

    /// Adds itself while it is open, inside `parent`, the control it opened from: the calendar, its days and buttons,
    /// and Cancel and Set inside it.
    pub fn describe(
        &self,
        parent: Option<ControlId>,
        descriptions: &mut crate::ControlDescriptions,
    ) {
        if !self.is_open() {
            return;
        }
        let id = self.calendar.id();
        self.calendar.describe(
            (parent, self.rect),
            self.stop == PanelStop::Calendar,
            descriptions,
        );
        for (index, (button, part)) in self.buttons.iter().zip([CANCEL_PART, SET_PART]).enumerate()
        {
            descriptions.push(crate::ControlDescription {
                id: ControlId::new(id.control, part),
                parent: Some(id),
                role: crate::Role::Button,
                label: button.label.to_owned(),
                value: None,
                rect: button.rect,
                states: crate::ControlStates::NONE.with_if(
                    crate::ControlState::Focused,
                    self.stop == PanelStop::Button(index),
                ),
                place_in_set: None,
                problem: None,
            });
        }
    }
}

fn placed(size: Size, opening: CalendarPanelOpening, theme: &Theme) -> Rect {
    let room = crate::menu::room_inside(opening.within, theme);
    let gap = f32::from(theme.sizes.menu_gap);
    let from = opening.from;
    let below = from.origin.y + from.size.height + gap;
    let above = from.origin.y - gap - size.height;
    let room_bottom = room.origin.y + room.size.height;
    let y = if below + size.height <= room_bottom || above < room.origin.y {
        below
    } else {
        above
    };
    let x = from
        .origin
        .x
        .min(room.origin.x + room.size.width - size.width)
        .max(room.origin.x);
    let y = y.min(room_bottom - size.height).max(room.origin.y);
    Rect::new(Point::new(x, y), size)
}

fn lay_out_buttons(rect: Rect, theme: &Theme, fonts: &mut Fonts) -> [PanelButton; 2] {
    let sizes = theme.sizes;
    let padding = f32::from(sizes.calendar_panel_padding);
    let height = f32::from(sizes.dialog_button_height);
    let side = f32::from(sizes.dialog_button_side_padding);
    let top = rect.origin.y + rect.size.height - padding - height;
    let mut right = rect.origin.x + rect.size.width - padding;
    let mut lay_out = |label: &'static str| {
        let width = side.mul_add(2.0, width_of(fonts, label, sizes.dialog_button).ceil());
        right -= width;
        let button = PanelButton {
            label,
            rect: Rect::new(Point::new(right, top), Size::new(width, height)),
            words: fonts.lay_out_paragraph(Paragraph::plain(label, sizes.dialog_button), u16::MAX),
        };
        right -= f32::from(sizes.dialog_button_gap);
        button
    };
    let set = lay_out("Set");
    let cancel = lay_out("Cancel");
    [cancel, set]
}
