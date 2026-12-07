use drawing::{Colour, DisplayItem, DisplayList};
use geometry::{Point, Rect, Scale, Size};
use host_contract::{HostRequest, HostTime, PointerEvent, WindowGrowth};

use crate::{SpringValue, Theme};

mod buttons;
mod column;
mod edge_drag;
mod swipe;

use buttons::{ButtonPress, SidebarButtons};
use edge_drag::EdgeDrag;
use swipe::{FingersGesture, WheelBurst};

/// One of the two sidebars beside the middle part.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SidebarSide {
    /// The sidebar at the left edge.
    Left,
    /// The sidebar at the right edge.
    Right,
}

/// Which sidebars are open: where each is going, not how far it has come.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct OpenSidebars {
    /// Whether the left sidebar is open.
    pub left: bool,
    /// Whether the right sidebar is open.
    pub right: bool,
}

/// How wide each sidebar is when open, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SidebarWidths {
    /// The left sidebar's width.
    pub left: f32,
    /// The right sidebar's width.
    pub right: f32,
}

/// The least and the most a sidebar may be dragged to, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SidebarWidthRange {
    /// The least width.
    pub least: f32,
    /// The most width.
    pub most: f32,
}

/// The lengths the division keeps to, in pixels, which its user chooses.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SidebarsSizes {
    /// The widths the left sidebar may be dragged between.
    pub left: SidebarWidthRange,
    /// The widths the right sidebar may be dragged between.
    pub right: SidebarWidthRange,
    /// The widest the middle part is laid out.
    pub middle_widest: f32,
    /// The least width the middle part asks the window to keep for it.
    pub middle_least: f32,
    /// The least height it asks the window to keep.
    pub least_height: f32,
}

/// The room the division has, and what the host can do about it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SidebarsRoom {
    /// The app area's size.
    pub area: Size,
    /// Whether the host can widen its window, and on which side.
    pub window_growth: WindowGrowth,
    /// Whether the person asked for less motion, so that a sidebar opens and closes at once.
    pub reduce_motion: bool,
    /// Where the platform draws the window's own buttons over the area, which the left sidebar's button sits beside.
    pub window_buttons: Option<Rect>,
    /// The screen's density, to whose device pixels a sidebar's shown edge is rounded on each frame.
    pub scale: Scale,
}

/// Where one sidebar lies at a moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SidebarPlace {
    /// The part of the app area it covers now; empty when it is closed.
    pub shown: Rect,
    /// Where its content is laid out, at its whole width, of which `shown` is what shows.
    pub content: Rect,
    /// How far open it is, from 0, closed, to 1, open.
    pub progress: f32,
}

impl SidebarPlace {
    /// Whether any of it shows: it is open, or opening or closing and past the first thousandth of the way.
    #[must_use]
    pub fn shows(&self) -> bool {
        f64::from(self.progress) > SHOWN_PROGRESS
    }
}

/// Where each part lies at a moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SidebarPlaces {
    /// The left sidebar.
    pub left: SidebarPlace,
    /// The middle part: the whole height, at the width it is laid out at.
    pub middle: Rect,
    /// The right sidebar.
    pub right: SidebarPlace,
}

/// What the division did with a pointer event or a scroll.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SidebarsResponse {
    /// The event was the division's own: a press, a move or a release of a drag of an edge or on a button, or a
    /// sideways swipe.
    pub taken: bool,
    /// The pointer is over an edge that drags, or drags one, so that it takes the shape for resizing sideways.
    pub over_edge: bool,
    /// A press was released on the button of this side, which asks to open the sidebar or close it.
    pub toggled: Option<SidebarSide>,
    /// It looks different, so that a frame is wanted.
    pub redraw: bool,
    /// A swipe ended, or a wheel stepped, leaving these sidebars open, which its user applies with
    /// [`Sidebars::set_open`].
    pub settled_open: Option<OpenSidebars>,
}

/// The middle part between a left and a right sidebar, laid out side by side.
///
/// It holds where each lies, how wide, how far open, the spring each opens and closes on, the drag of an edge, the
/// buttons that open them, and what it asks of the host's window.
///
/// Its user tells it the room and which sidebars are open, passes it pointer events and the time, and reads where
/// each part lies. It keeps the middle part's place as state, because a sidebar moves the middle part only as far as
/// it must: the middle part slides clear of an opening sidebar while the area has room for both, and when it has
/// none it asks the host to widen the window, on the sidebar's own side where it can, so that what the middle part
/// shows stays where it is on the screen. Whatever room has not come when the sidebar's spring settles, the middle
/// part takes by narrowing. On a host that cannot widen its window it narrows at once as the sidebar starts to open.
/// A closing sidebar moves nothing. The middle part's width changes only then and when the area is resized, never
/// frame by frame as a sidebar moves.
///
/// Dragging an open sidebar's inner edge sets its width, within its range, pushing the middle part aside; when the
/// middle part has nowhere left to go it asks for the room on the far side from the sidebar, so the pointer and the
/// edge stay together, and where none can come the middle part narrows down to its least width.
///
/// A sideways swipe of the fingers on a trackpad that no scroll view took moves a sidebar with the fingers and lets
/// it settle as they lift, and a wheel's sideways clicks open or close one in a step ([`Sidebars::handle_scroll`]).
///
/// It asks the host for the window's least size: the middle part's least width with each open sidebar's, and the
/// least height.
#[derive(Clone, Debug, PartialEq)]
pub struct Sidebars {
    sizes: SidebarsSizes,
    theme: Theme,
    widths: SidebarWidths,
    room: Option<SidebarsRoom>,
    open: OpenSidebars,
    left_progress: SpringValue,
    right_progress: SpringValue,
    now: HostTime,
    middle_left: f32,
    middle_width: f32,
    awaited_room: Option<AwaitedRoom>,
    drag: Option<EdgeDrag>,
    fingers: Option<FingersGesture>,
    wheel_burst: WheelBurst,
    buttons: SidebarButtons,
    window_buttons: Option<Rect>,
    least_size_sent: Option<Size>,
    requests: Vec<HostRequest>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct AwaitedRoom {
    side: SidebarSide,
    lacking: f32,
}

const SHOWN_PROGRESS: f64 = 0.001;
const PIXEL_SLACK: f32 = 0.5;
const EDGE_DRAGS_FROM_PROGRESS: f32 = 0.99;
const STILL_WITHIN_PIXELS: f64 = 0.5;

impl Sidebars {
    /// The division with both sidebars closed, at `widths`, kept to `sizes`, moving and drawn by `theme`.
    #[must_use]
    pub fn new(sizes: SidebarsSizes, widths: SidebarWidths, theme: Theme) -> Self {
        Self {
            widths: SidebarWidths {
                left: widths.left.clamp(sizes.left.least, sizes.left.most),
                right: widths.right.clamp(sizes.right.least, sizes.right.most),
            },
            sizes,
            theme,
            room: None,
            open: OpenSidebars::default(),
            left_progress: SpringValue::at_rest(0.0),
            right_progress: SpringValue::at_rest(0.0),
            now: HostTime::default(),
            middle_left: 0.0,
            middle_width: 0.0,
            awaited_room: None,
            drag: None,
            fingers: None,
            wheel_burst: WheelBurst::default(),
            buttons: SidebarButtons::default(),
            window_buttons: None,
            least_size_sent: None,
            requests: Vec::new(),
        }
    }

    /// The division as it opens: with `open` already open, still, and laid out in `room`.
    #[must_use]
    pub fn opened(mut self, open: OpenSidebars, room: SidebarsRoom, time: HostTime) -> Self {
        self.open = open;
        self.left_progress = SpringValue::at_rest(if open.left { 1.0 } else { 0.0 });
        self.right_progress = SpringValue::at_rest(if open.right { 1.0 } else { 0.0 });
        self.lay_out(room, time);
        self
    }

    /// The same division showing a button at the top of the area for each side asked for, which opens and closes
    /// that side's sidebar.
    #[must_use]
    pub const fn with_buttons(mut self, left: bool, right: bool) -> Self {
        self.buttons.left = left;
        self.buttons.right = right;
        self
    }

    /// The room, sent again whenever any of it changes. A widening that follows a request for room is taken as
    /// that room; any other change of width places the middle part afresh.
    pub fn lay_out(&mut self, room: SidebarsRoom, time: HostTime) {
        self.now = self.now.max(time);
        self.window_buttons = room.window_buttons;
        let before = self.room.replace(room);
        let widened_by = before.map_or(0.0, |before| room.area.width - before.area.width);
        match before {
            None => self.fit_middle(),
            Some(_) if widened_by > 0.0 && self.drag.is_some() => {
                self.take_room_for_drag(widened_by);
            }
            Some(_) if widened_by > 0.0 && self.awaited_room.is_some() => {
                self.take_awaited_room(widened_by);
            }
            Some(_) if widened_by != 0.0 => {
                self.awaited_room = None;
                self.fit_middle();
            }
            Some(_) => {}
        }
        self.ask_for_least_size();
    }

    /// Follows which sidebars are open: each that changed heads for its goal on the spring, or goes there at once
    /// with less motion, and an opening one asks for room.
    pub fn set_open(&mut self, open: OpenSidebars, time: HostTime) {
        self.advance(time);
        let before = std::mem::replace(&mut self.open, open);
        for (side, was_open, is_open) in [
            (SidebarSide::Left, before.left, open.left),
            (SidebarSide::Right, before.right, open.right),
        ] {
            if was_open != is_open {
                self.move_progress(side, is_open, time);
                if is_open {
                    self.make_room_for(side);
                }
            }
        }
        self.ask_for_least_size();
        self.requests.push(HostRequest::Frame);
    }

    /// Moves what moves with time on to `time`: each sidebar's progress, and the middle part pushed by it.
    pub fn advance(&mut self, time: HostTime) {
        self.now = self.now.max(time);
        self.push_middle();
        if self.awaited_room.is_some() && self.springs_still() {
            self.awaited_room = None;
            if self.middle_overlaps_open_sidebars() {
                self.fit_middle();
            }
        }
    }

    /// Whether the fingers on a trackpad are moving a sidebar now.
    #[must_use]
    pub const fn is_swiped(&self) -> bool {
        matches!(
            self.fingers,
            Some(FingersGesture::Locked { .. } | FingersGesture::Free { .. })
        )
    }

    /// Whether nothing moves any more, so that its user asks for frames only while it does.
    #[must_use]
    pub fn is_still(&self) -> bool {
        self.springs_still() && self.awaited_room.is_none()
    }

    /// Takes a press and its release on a button, and a press, a move and a release of the pointer on an open
    /// sidebar's inner edge, which drag its width.
    pub fn handle_pointer(&mut self, pointer: &PointerEvent, time: HostTime) -> SidebarsResponse {
        self.advance(time);
        match self.press_button(pointer) {
            Some(ButtonPress::Pressed(side)) => SidebarsResponse {
                taken: true,
                toggled: Some(side),
                redraw: true,
                ..SidebarsResponse::default()
            },
            Some(ButtonPress::Held) => SidebarsResponse {
                taken: true,
                redraw: true,
                ..SidebarsResponse::default()
            },
            looks => SidebarsResponse {
                redraw: looks == Some(ButtonPress::LooksDifferent),
                ..self.drag_edge(pointer)
            },
        }
    }

    /// Where each part lies now.
    #[must_use]
    pub fn places(&self) -> SidebarPlaces {
        let area = self.area();
        SidebarPlaces {
            left: self.place_of(SidebarSide::Left),
            middle: Rect::new(
                Point::new(self.middle_left, 0.0),
                Size::new(self.middle_width, area.height),
            ),
            right: self.place_of(SidebarSide::Right),
        }
    }

    /// The widths the person set, for saving.
    #[must_use]
    pub const fn widths(&self) -> SidebarWidths {
        self.widths
    }

    /// Draws each sidebar that shows as a panel of `fill`, with a hairline along its inner edge, and over them the
    /// buttons.
    pub fn draw(&self, fill: Colour, display_list: &mut DisplayList) {
        self.draw_panels(fill, display_list);
        self.draw_buttons(display_list);
    }

    fn draw_panels(&self, fill: Colour, display_list: &mut DisplayList) {
        for side in [SidebarSide::Left, SidebarSide::Right] {
            self.draw_panel(side, fill, display_list);
        }
    }

    /// Draws the sidebar of `side`, if it shows, as a panel of `fill` with a hairline along its inner edge, so that
    /// its user may draw each sidebar and button apart, as when they fade apart.
    pub fn draw_panel(&self, side: SidebarSide, fill: Colour, display_list: &mut DisplayList) {
        if self.progress_of(side) <= SHOWN_PROGRESS {
            return;
        }
        let hairline = f32::from(self.theme.sizes.sidebar_hairline_width);
        let shown = self.place_of(side).shown;
        display_list.push(DisplayItem::FillRect {
            rect: shown,
            colour: fill,
        });
        let hairline_left = match side {
            SidebarSide::Left => shown.origin.x + shown.size.width - hairline,
            SidebarSide::Right => shown.origin.x,
        };
        display_list.push(DisplayItem::FillRect {
            rect: Rect::new(
                Point::new(hairline_left, 0.0),
                Size::new(hairline, shown.size.height),
            ),
            colour: self.theme.pane_border,
        });
    }

    /// Adds what it asks of the host since the last call: a frame while it moves, and the window's least size and
    /// growth.
    pub fn drain_requests(&mut self, requests: &mut Vec<HostRequest>) {
        if !self.is_still() {
            self.requests.push(HostRequest::Frame);
        }
        requests.append(&mut self.requests);
    }

    fn move_progress(&mut self, side: SidebarSide, open: bool, time: HostTime) {
        let goal = if open { 1.0 } else { 0.0 };
        let reduce_motion = self.room.is_some_and(|room| room.reduce_motion);
        let times = self.theme.panel_spring;
        let progress = self.progress_spring(side);
        if reduce_motion {
            progress.jump_to(goal, time);
        } else {
            progress.head_for(goal, time, times);
        }
    }

    const fn progress_spring(&mut self, side: SidebarSide) -> &mut SpringValue {
        match side {
            SidebarSide::Left => &mut self.left_progress,
            SidebarSide::Right => &mut self.right_progress,
        }
    }

    fn progress_of(&self, side: SidebarSide) -> f64 {
        let spring = match side {
            SidebarSide::Left => self.left_progress,
            SidebarSide::Right => self.right_progress,
        };
        if self.spring_still(spring, self.width_of(side)) {
            return spring.goal();
        }
        spring
            .value(self.now, self.theme.panel_spring)
            .clamp(0.0, 1.0)
    }

    fn spring_still(&self, spring: SpringValue, width: f32) -> bool {
        let distance = STILL_WITHIN_PIXELS / f64::from(width.max(1.0));
        spring.is_still(self.now, self.theme.panel_spring, distance)
    }

    fn springs_still(&self) -> bool {
        self.spring_still(self.left_progress, self.widths.left)
            && self.spring_still(self.right_progress, self.widths.right)
    }

    const fn width_of(&self, side: SidebarSide) -> f32 {
        match side {
            SidebarSide::Left => self.widths.left,
            SidebarSide::Right => self.widths.right,
        }
    }

    fn shown_width(&self, side: SidebarSide) -> f32 {
        let unrounded =
            geometry::pixels_from_f64(f64::from(self.width_of(side)) * self.progress_of(side));
        geometry::pixels_on_whole_device_pixels(unrounded, self.scale())
    }

    fn scale(&self) -> Scale {
        self.room.map_or(Scale(1.0), |room| room.scale)
    }

    fn place_of(&self, side: SidebarSide) -> SidebarPlace {
        let area = self.area();
        let width = self.width_of(side);
        let shown_width = if self.progress_of(side) <= SHOWN_PROGRESS {
            0.0
        } else {
            self.shown_width(side)
        };
        let (shown_left, content_left) = match side {
            SidebarSide::Left => (0.0, shown_width - width),
            SidebarSide::Right => (area.width - shown_width, area.width - shown_width),
        };
        SidebarPlace {
            shown: Rect::new(
                Point::new(shown_left, 0.0),
                Size::new(shown_width, area.height),
            ),
            content: Rect::new(Point::new(content_left, 0.0), Size::new(width, area.height)),
            progress: geometry::pixels_from_f64(self.progress_of(side)),
        }
    }

    fn area(&self) -> Size {
        self.room.map_or_else(Size::default, |room| room.area)
    }

    fn window_growth(&self) -> WindowGrowth {
        self.room
            .map_or(WindowGrowth::Never, |room| room.window_growth)
    }

    fn ask_for_least_size(&mut self) {
        let open_width = |open: bool, width: f32| if open { width } else { 0.0 };
        let least = Size::new(
            self.sizes.middle_least
                + open_width(self.open.left, self.widths.left)
                + open_width(self.open.right, self.widths.right),
            self.sizes.least_height,
        );
        if self.least_size_sent.replace(least) != Some(least) {
            self.requests.push(HostRequest::SetMinimumWindowSize(least));
        }
    }

    fn edge_takes_presses(&self, side: SidebarSide) -> bool {
        self.place_of(side).progress > EDGE_DRAGS_FROM_PROGRESS
    }
}
