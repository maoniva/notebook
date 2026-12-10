use geometry::{Point, Rect, Size};
use host_contract::{
    HostRequest, HostTime, PointerButton, PointerEvent, PointerKind, PointerPhase, WindowGrowth,
    WindowGrowthMotion,
};

use super::places::{SidePanelsEdgePointer, SidebarSide, SidebarWidthRange};
use super::state::{PIXEL_SLACK, PanelsState};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EdgeDrag {
    side: SidebarSide,
    grab: f32,
    pointer_x: f32,
    room_asked: f32,
}

impl SidebarSide {
    const fn other(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }
}

impl PanelsState {
    pub(super) fn drag_edge(
        &mut self,
        side: SidebarSide,
        pointer: PointerEvent,
        time: HostTime,
    ) -> SidePanelsEdgePointer {
        self.advance(time);
        let widths = self.widths;
        let over_edge = self.follow_edge_pointer(side, &pointer);
        SidePanelsEdgePointer {
            pointer,
            over_edge,
            set_a_width: self.widths != widths,
        }
    }

    fn follow_edge_pointer(&mut self, side: SidebarSide, pointer: &PointerEvent) -> bool {
        let primary = pointer.button == Some(PointerButton::Primary);
        let dragged = self.drag.map(|drag| drag.side == side);
        match (pointer.phase, dragged) {
            (PointerPhase::Move | PointerPhase::Enter, Some(true)) => {
                self.set_dragged_width(pointer.position.x);
            }
            (PointerPhase::Up, Some(true)) if primary => self.drag = None,
            (PointerPhase::Cancel, Some(true)) => self.drag = None,
            (PointerPhase::Leave, Some(true)) => return true,
            (PointerPhase::Down, None)
                if primary && pointer.kind != PointerKind::Finger && self.edge_drags(side) =>
            {
                self.start_drag(side, pointer.position);
            }
            (PointerPhase::Move | PointerPhase::Enter, None) => {
                return self.edge_holds(side, pointer.position);
            }
            _ => return false,
        }
        self.requests.push(HostRequest::Frame);
        true
    }

    pub(super) fn edge_place(&self, side: SidebarSide) -> Rect {
        let handle_width = f32::from(self.theme.sizes.sidebar_edge_handle_width);
        let left = if self.edge_drags(side) {
            self.inner_edge(side) - handle_width / 2.0
        } else {
            -handle_width
        };
        Rect::new(
            Point::new(left, 0.0),
            Size::new(handle_width, self.area().height),
        )
    }

    pub(super) fn edge_holds(&self, side: SidebarSide, point: Point) -> bool {
        self.edge_drags(side) && self.edge_place(side).contains(point)
    }

    pub(super) fn take_room_for_drag(&mut self, widened_by: f32) {
        let Some(drag) = self.drag.as_mut() else {
            return;
        };
        drag.room_asked = (drag.room_asked - widened_by).max(0.0);
        if drag.side == SidebarSide::Right {
            drag.pointer_x += widened_by;
            self.middle_left += widened_by;
        }
        let pointer_x = drag.pointer_x;
        self.set_dragged_width(pointer_x);
    }

    fn start_drag(&mut self, side: SidebarSide, point: Point) {
        self.drag = Some(EdgeDrag {
            side,
            grab: point.x - self.inner_edge(side),
            pointer_x: point.x,
            room_asked: 0.0,
        });
    }

    fn inner_edge(&self, side: SidebarSide) -> f32 {
        match side {
            SidebarSide::Left => self.widths.left,
            SidebarSide::Right => self.area().width - self.widths.right,
        }
    }

    const fn range_of(&self, side: SidebarSide) -> SidebarWidthRange {
        match side {
            SidebarSide::Left => self.sizes.left,
            SidebarSide::Right => self.sizes.right,
        }
    }

    fn can_grow_beyond(&self, side: SidebarSide) -> bool {
        match side {
            SidebarSide::Left => self.window_growth() != WindowGrowth::Never,
            SidebarSide::Right => self.window_growth() == WindowGrowth::EitherSide,
        }
    }

    fn set_dragged_width(&mut self, pointer_x: f32) {
        let Some(drag) = self.drag.as_mut() else {
            return;
        };
        drag.pointer_x = pointer_x;
        let drag = *drag;
        let area_width = self.area().width;
        let from_outer_edge = match drag.side {
            SidebarSide::Left => pointer_x - drag.grab,
            SidebarSide::Right => area_width - (pointer_x - drag.grab),
        };
        let range = self.range_of(drag.side);
        let to_whole_pixels =
            geometry::pixels_from_whole(geometry::whole_pixels_nearest(f64::from(from_outer_edge)));
        let wanted = to_whole_pixels.clamp(range.least, range.most);
        let beside = area_width - self.open_width(drag.side.other());
        let lacking = self.middle_width - (beside - wanted);
        if lacking > 0.0 {
            if self.can_grow_beyond(drag.side) {
                self.ask_for_room_beyond(drag, lacking);
            } else {
                self.middle_width = self
                    .middle_width
                    .min((beside - wanted).max(self.sizes.middle_least));
            }
        }
        let width = wanted.min(beside - self.middle_width).max(range.least);
        match drag.side {
            SidebarSide::Left => self.widths.left = width,
            SidebarSide::Right => self.widths.right = width,
        }
        self.push_middle();
        self.ask_for_least_size();
    }

    fn ask_for_room_beyond(&mut self, drag: EdgeDrag, lacking: f32) {
        let more = lacking - drag.room_asked;
        if more <= PIXEL_SLACK {
            return;
        }
        let (left, right) = match drag.side {
            SidebarSide::Left => (0.0, more),
            SidebarSide::Right => (more, 0.0),
        };
        self.requests.push(HostRequest::GrowWindow {
            left,
            right,
            motion: WindowGrowthMotion::AtOnce,
        });
        if let Some(kept) = self.drag.as_mut() {
            kept.room_asked += more;
        }
    }
}
