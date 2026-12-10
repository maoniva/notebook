use geometry::{Point, Rect, Size};
use host_contract::{HostRequest, HostTime, WindowGrowth};

use super::edge_drag::EdgeDrag;
use super::places::{
    OpenSidebars, SHOWN_PROGRESS, SidePanelsRoom, SidePanelsSizes, SidePanelsStart, SidebarPlace,
    SidebarPlaces, SidebarSide, SidebarWidths,
};
use super::swipe::{FingersGesture, WheelBurst};
use crate::{SpringValue, Theme};

#[derive(Clone, Debug, PartialEq)]
pub struct PanelsState {
    pub(super) sizes: SidePanelsSizes,
    pub(super) theme: Theme,
    pub(super) widths: SidebarWidths,
    pub(super) room: Option<SidePanelsRoom>,
    pub(super) open: OpenSidebars,
    pub(super) left_progress: SpringValue,
    pub(super) right_progress: SpringValue,
    pub(super) now: HostTime,
    pub(super) middle_left: f32,
    pub(super) middle_width: f32,
    pub(super) awaited_room: Option<AwaitedRoom>,
    pub(super) drag: Option<EdgeDrag>,
    pub(super) fingers: Option<FingersGesture>,
    pub(super) wheel_burst: WheelBurst,
    pub(super) window_buttons: Option<Rect>,
    pub(super) least_size_sent: Option<Size>,
    pub(super) requests: Vec<HostRequest>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AwaitedRoom {
    pub(super) side: SidebarSide,
    pub(super) lacking: f32,
}

pub const PIXEL_SLACK: f32 = 0.5;
const EDGE_DRAGS_FROM_PROGRESS: f32 = 0.99;
const STILL_WITHIN_PIXELS: f64 = 0.5;

impl PanelsState {
    pub(super) fn closed(sizes: SidePanelsSizes) -> Self {
        Self {
            widths: SidebarWidths {
                left: sizes.left.least,
                right: sizes.right.least,
            },
            sizes,
            theme: Theme::LIGHT,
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
            window_buttons: None,
            least_size_sent: None,
            requests: Vec::new(),
        }
    }

    pub(super) fn started(sizes: SidePanelsSizes, start: &SidePanelsStart, time: HostTime) -> Self {
        let SidePanelsStart {
            open,
            widths,
            room,
            theme,
        } = *start;
        let mut state = Self {
            widths: SidebarWidths {
                left: widths.left.clamp(sizes.left.least, sizes.left.most),
                right: widths.right.clamp(sizes.right.least, sizes.right.most),
            },
            theme,
            open,
            left_progress: SpringValue::at_rest(if open.left { 1.0 } else { 0.0 }),
            right_progress: SpringValue::at_rest(if open.right { 1.0 } else { 0.0 }),
            ..Self::closed(sizes)
        };
        state.lay_out(room, time);
        state
    }

    pub(super) fn lay_out(&mut self, room: SidePanelsRoom, time: HostTime) {
        self.follow_time_while_moving(time);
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

    pub(super) fn set_open(&mut self, open: OpenSidebars, time: HostTime) {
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

    pub(super) fn advance(&mut self, time: HostTime) {
        self.follow_time_while_moving(time);
        self.push_middle();
        if self.awaited_room.is_some() && self.springs_still() {
            self.awaited_room = None;
            if self.middle_overlaps_open_sidebars() {
                self.fit_middle();
            }
        }
    }

    fn follow_time_while_moving(&mut self, time: HostTime) {
        if !self.springs_still() {
            self.now = self.now.max(time);
        }
    }

    pub(super) const fn is_swiped(&self) -> bool {
        matches!(
            self.fingers,
            Some(FingersGesture::Locked { .. } | FingersGesture::Free { .. })
        )
    }

    pub(super) fn is_still(&self) -> bool {
        self.springs_still() && self.awaited_room.is_none()
    }

    pub(super) fn places(&self) -> SidebarPlaces {
        SidebarPlaces {
            left: self.place_of(SidebarSide::Left),
            middle: self.middle(),
            right: self.place_of(SidebarSide::Right),
        }
    }

    pub(super) fn middle(&self) -> Rect {
        Rect::new(
            Point::new(self.middle_left, 0.0),
            Size::new(self.middle_width, self.area().height),
        )
    }

    pub(super) fn drain_requests(&mut self, requests: &mut Vec<HostRequest>) {
        if !self.is_still() {
            self.requests.push(HostRequest::Frame);
        }
        requests.append(&mut self.requests);
    }

    pub(super) fn move_progress(&mut self, side: SidebarSide, open: bool, time: HostTime) {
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

    pub(super) const fn progress_spring(&mut self, side: SidebarSide) -> &mut SpringValue {
        match side {
            SidebarSide::Left => &mut self.left_progress,
            SidebarSide::Right => &mut self.right_progress,
        }
    }

    pub(super) fn progress_of(&self, side: SidebarSide) -> f64 {
        let spring = match side {
            SidebarSide::Left => self.left_progress,
            SidebarSide::Right => self.right_progress,
        };
        let distance = still_within(self.width_of(side));
        spring
            .settled_value(self.now, self.theme.panel_spring, distance)
            .clamp(0.0, 1.0)
    }

    pub(super) fn spring_still(&self, spring: SpringValue, width: f32) -> bool {
        spring.is_still(self.now, self.theme.panel_spring, still_within(width))
    }

    pub(super) fn springs_still(&self) -> bool {
        self.spring_still(self.left_progress, self.widths.left)
            && self.spring_still(self.right_progress, self.widths.right)
    }

    pub(super) const fn width_of(&self, side: SidebarSide) -> f32 {
        match side {
            SidebarSide::Left => self.widths.left,
            SidebarSide::Right => self.widths.right,
        }
    }

    pub(super) fn place_of(&self, side: SidebarSide) -> SidebarPlace {
        let area = self.area();
        let width = self.width_of(side);
        let progress = self.progress_of(side);
        let shown_width = if progress <= SHOWN_PROGRESS {
            0.0
        } else {
            self.shown_width_at(side, progress)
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
            progress: geometry::pixels_from_f64(progress),
        }
    }

    pub(super) fn area(&self) -> Size {
        self.room.map_or_else(Size::default, |room| room.area)
    }

    pub(super) fn window_growth(&self) -> WindowGrowth {
        self.room
            .map_or(WindowGrowth::Never, |room| room.window_growth)
    }

    pub(super) fn ask_for_least_size(&mut self) {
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

    pub(super) fn edge_drags(&self, side: SidebarSide) -> bool {
        geometry::pixels_from_f64(self.progress_of(side)) > EDGE_DRAGS_FROM_PROGRESS
    }
}

fn still_within(width: f32) -> f64 {
    STILL_WITHIN_PIXELS / f64::from(width.max(1.0))
}
