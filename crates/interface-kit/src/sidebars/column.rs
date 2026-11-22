use host_contract::{HostRequest, WindowGrowth, WindowGrowthMotion};

use super::{AwaitedRoom, SidebarSide, Sidebars};

const PIXEL_SLACK: f32 = 0.5;

impl Sidebars {
    pub(super) fn open_width(&self, side: SidebarSide) -> f32 {
        let open = match side {
            SidebarSide::Left => self.open.left,
            SidebarSide::Right => self.open.right,
        };
        if open { self.width_of(side) } else { 0.0 }
    }

    /// The middle part as wide as the room between the open sidebars allows, up to its widest, centred in the whole
    /// area and moved as little as it must to lie clear of both.
    pub(super) fn fit_middle(&mut self) {
        let area_width = self.area().width;
        let lowest = self.open_width(SidebarSide::Left);
        let highest = area_width - self.open_width(SidebarSide::Right);
        self.middle_width = (highest - lowest).clamp(0.0, self.sizes.middle_widest);
        let centred = (area_width - self.middle_width) / 2.0;
        self.middle_left = centred.min(highest - self.middle_width).max(lowest);
    }

    /// As `side` opens: nothing moves when it has room beside the middle part; the middle part slides clear as far as
    /// the other side allows, frame by frame; and the host is asked for what is still lacking. Where the host cannot
    /// grow, the middle part takes its width and place at once.
    pub(super) fn make_room_for(&mut self, side: SidebarSide) {
        let growth = self.window_growth();
        if growth == WindowGrowth::Never {
            self.fit_middle();
            return;
        }
        let area_width = self.area().width;
        let middle_right = self.middle_left + self.middle_width;
        let (lacking_beside, room_beyond) = match side {
            SidebarSide::Left => (
                self.width_of(side) - self.middle_left,
                area_width - self.open_width(SidebarSide::Right) - middle_right,
            ),
            SidebarSide::Right => (
                self.width_of(side) - (area_width - middle_right),
                self.middle_left - self.open_width(SidebarSide::Left),
            ),
        };
        let lacking = lacking_beside - room_beyond.max(0.0);
        if lacking <= PIXEL_SLACK {
            return;
        }
        let (left, right) = match (side, growth) {
            (SidebarSide::Left, WindowGrowth::EitherSide) => (lacking, 0.0),
            _ => (0.0, lacking),
        };
        self.requests.push(HostRequest::GrowWindow {
            left,
            right,
            motion: WindowGrowthMotion::Spring {
                response: std::time::Duration::from_millis(u64::from(
                    self.theme.panel_spring.response_millis,
                )),
                damping: f32::from(self.theme.panel_spring.damping_percent) / 100.0,
            },
        });
        self.awaited_room = Some(AwaitedRoom { side, lacking });
    }

    /// The area widened by `widened_by` after a request for room: room for the left sidebar moves the middle part on
    /// with what it shows, which stays where it is on the screen.
    pub(super) fn take_awaited_room(&mut self, widened_by: f32) {
        let Some(awaited) = self.awaited_room.as_mut() else {
            return;
        };
        if awaited.side == SidebarSide::Left {
            self.middle_left += widened_by;
        }
        awaited.lacking -= widened_by;
        if awaited.lacking <= PIXEL_SLACK {
            self.awaited_room = None;
        }
        self.push_middle();
    }

    /// Pushes the middle part clear of each sidebar's edge as it shows now. Where the two leave it too little room,
    /// the sidebar still waiting for room covers the middle part's edge.
    pub(super) fn push_middle(&mut self) {
        let lowest = self.shown_width(SidebarSide::Left);
        let highest = self.area().width - self.shown_width(SidebarSide::Right) - self.middle_width;
        let waiting_on_right = self
            .awaited_room
            .is_some_and(|awaited| awaited.side == SidebarSide::Right);
        self.middle_left = if lowest <= highest {
            self.middle_left.clamp(lowest, highest)
        } else if waiting_on_right {
            lowest
        } else {
            highest
        };
    }

    pub(super) fn middle_overlaps_open_sidebars(&self) -> bool {
        let area_width = self.area().width;
        self.open_width(SidebarSide::Left) > self.middle_left + PIXEL_SLACK
            || self.middle_left + self.middle_width
                > area_width - self.open_width(SidebarSide::Right) + PIXEL_SLACK
    }
}
