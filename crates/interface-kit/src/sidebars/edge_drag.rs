use geometry::Point;
use host_contract::{
    HostRequest, PointerButton, PointerEvent, PointerKind, PointerPhase, WindowGrowth,
    WindowGrowthMotion,
};

use super::{SidebarSide, SidebarWidthRange, Sidebars, SidebarsResponse};

const PIXEL_SLACK: f32 = 0.5;

/// A drag of a sidebar's inner edge under way: which sidebar, how far from the edge the pointer pressed, where it
/// last was, and how much room beyond the far side was asked for and has not come.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct EdgeDrag {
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

impl Sidebars {
    pub(super) fn drag_edge(&mut self, pointer: &PointerEvent) -> SidebarsResponse {
        let x = pointer.position.x;
        let primary = pointer.button == Some(PointerButton::Primary);
        match (pointer.phase, self.drag) {
            (PointerPhase::Move | PointerPhase::Enter, Some(_)) => {
                self.set_dragged_width(x);
                taken()
            }
            (PointerPhase::Up, Some(_)) if primary => {
                self.drag = None;
                taken()
            }
            (PointerPhase::Cancel, Some(_)) => {
                self.drag = None;
                taken()
            }
            (PointerPhase::Down, None) if primary && pointer.kind != PointerKind::Finger => {
                self.start_drag(pointer.position)
            }
            (PointerPhase::Move | PointerPhase::Enter, None) => SidebarsResponse {
                over_edge: self.edge_under(pointer.position).is_some(),
                ..SidebarsResponse::default()
            },
            _ => SidebarsResponse::default(),
        }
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

    fn start_drag(&mut self, point: Point) -> SidebarsResponse {
        let Some(side) = self.edge_under(point) else {
            return SidebarsResponse::default();
        };
        self.drag = Some(EdgeDrag {
            side,
            grab: point.x - self.inner_edge(side),
            pointer_x: point.x,
            room_asked: 0.0,
        });
        taken()
    }

    fn edge_under(&self, point: Point) -> Option<SidebarSide> {
        let half_handle = f32::from(self.theme.sizes.sidebar_edge_handle_width) / 2.0;
        let height = self.area().height;
        [SidebarSide::Left, SidebarSide::Right]
            .into_iter()
            .filter(|side| self.edge_takes_presses(*side))
            .find(|side| {
                let edge = self.inner_edge(*side);
                point.y >= 0.0
                    && point.y < height
                    && point.x >= edge - half_handle
                    && point.x < edge + half_handle
            })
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

    /// Sets the dragged sidebar's width from the pointer's place, within its range. Where the middle part has
    /// nowhere left to go, the room beyond the far side is asked for and the width follows as it comes; where none
    /// can come, the middle part narrows down to its least width and the sidebar widens no further.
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
        let wanted = from_outer_edge.clamp(range.least, range.most);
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

const fn taken() -> SidebarsResponse {
    SidebarsResponse {
        taken: true,
        over_edge: true,
        toggled: None,
        redraw: true,
    }
}
