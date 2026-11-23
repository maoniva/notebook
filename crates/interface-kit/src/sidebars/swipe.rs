use std::time::Duration;

use geometry::Vector;
use host_contract::{HostRequest, HostTime, ScrollDelta, ScrollEvent, ScrollPhase};

use super::{OpenSidebars, SidebarSide, Sidebars, SidebarsResponse};

const CLAIMING_TRAVEL: f32 = 8.0;
const SIDEWAYS_OVER_UP_AND_DOWN: f32 = 1.2;
const FLICK_TRAVEL: f32 = 3.0;
const WHEEL_STEP_TRAVEL: f32 = 70.0;
const WHEEL_BURST_GAP: Duration = Duration::from_millis(300);

/// A gesture of the fingers on a trackpad, from `FingerStart` to `FingerEnd`, as the division sees it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum FingersGesture {
    /// Not yet a swipe or not: the travel to the right and down added up so far.
    Undecided { right: f32, down: f32 },
    /// Not a swipe, left alone to its end.
    NotASwipe,
    /// A swipe moving only the sidebar of `side`, which was `progress_at_start` open as it was claimed.
    Locked {
        side: SidebarSide,
        progress_at_start: f32,
        travel: f32,
        last_travel: f32,
    },
    /// A swipe that opens the left sidebar to the right and the right one to the left, from `reach_at_start`:
    /// how far the left sidebar showed, less how far the right one did, in pixels.
    Free {
        reach_at_start: f32,
        travel: f32,
        last_travel: f32,
    },
}

/// Sideways clicks of a wheel, added up while each comes soon after the one before.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct WheelBurst {
    travel: f32,
    last_at: Option<HostTime>,
    stepped: bool,
}

impl Sidebars {
    /// Takes a sideways swipe that no scroll view took: the fingers on a trackpad moving a sidebar with them and
    /// letting it settle as they lift, or a wheel's clicks opening or closing one in a step. A line of a wheel is
    /// `line_length` pixels.
    ///
    /// A swipe is claimed once its travel passes 8, when it is more sideways than up and down by 1.2 times. If its
    /// travel would close a sidebar that shows, it moves only that sidebar; otherwise travel to the right opens the
    /// left sidebar and to the left the right one, and travel back closes the one it opened and opens the other. As
    /// the fingers lift each sidebar part way goes the way its last move went, when that was more than 3, and
    /// otherwise to the nearer end, and the response says which are then open, for its user to apply as
    /// [`Sidebars::set_open`]. A wheel's sideways clicks within 300 ms of one another step once at 70, and then
    /// wait for 300 ms of quiet.
    pub fn handle_scroll(
        &mut self,
        scroll: &ScrollEvent,
        line_length: f32,
        time: HostTime,
    ) -> SidebarsResponse {
        self.advance(time);
        let delta = match scroll.delta {
            ScrollDelta::Lines(lines) => Vector::new(lines.x * line_length, lines.y * line_length),
            ScrollDelta::Pixels(pixels) => pixels,
        };
        let right = -delta.x;
        let down = -delta.y;
        match scroll.phase {
            ScrollPhase::Wheel => self.step_for_wheel(right, down, time),
            ScrollPhase::FingerStart => {
                self.fingers = Some(FingersGesture::Undecided {
                    right: 0.0,
                    down: 0.0,
                });
                self.move_with_fingers(right, down, time)
            }
            ScrollPhase::FingerMove => self.move_with_fingers(right, down, time),
            ScrollPhase::FingerEnd => {
                let moved = self.move_with_fingers(right, down, time);
                match self.fingers.take() {
                    Some(gesture) if is_a_swipe(gesture) => self.let_go(gesture, time),
                    _ => moved,
                }
            }
        }
    }

    fn move_with_fingers(&mut self, right: f32, down: f32, time: HostTime) -> SidebarsResponse {
        let Some(gesture) = self.fingers else {
            return SidebarsResponse::default();
        };
        let gesture = match gesture {
            FingersGesture::Undecided {
                right: right_before,
                down: down_before,
            } => self.claim(right_before + right, down_before + down),
            FingersGesture::NotASwipe => FingersGesture::NotASwipe,
            FingersGesture::Locked {
                side,
                progress_at_start,
                travel,
                last_travel,
            } => FingersGesture::Locked {
                side,
                progress_at_start,
                travel: self.locked_travel_within_reach(side, progress_at_start, travel + right),
                last_travel: if right == 0.0 { last_travel } else { right },
            },
            FingersGesture::Free {
                reach_at_start,
                travel,
                last_travel,
            } => FingersGesture::Free {
                reach_at_start,
                travel: self.free_travel_within_reach(reach_at_start, travel + right),
                last_travel: if right == 0.0 { last_travel } else { right },
            },
        };
        self.fingers = Some(gesture);
        if !is_a_swipe(gesture) {
            return SidebarsResponse::default();
        }
        self.follow_fingers(gesture, time);
        SidebarsResponse {
            taken: true,
            redraw: true,
            ..SidebarsResponse::default()
        }
    }

    fn claim(&self, right: f32, down: f32) -> FingersGesture {
        if right.abs() <= CLAIMING_TRAVEL && down.abs() <= CLAIMING_TRAVEL {
            return FingersGesture::Undecided { right, down };
        }
        if right.abs() <= SIDEWAYS_OVER_UP_AND_DOWN * down.abs() {
            return FingersGesture::NotASwipe;
        }
        let (left_progress, right_progress) = self.progresses();
        let closing = if right > 0.0 {
            (right_progress > 0.0).then_some((SidebarSide::Right, right_progress))
        } else {
            (left_progress > 0.0).then_some((SidebarSide::Left, left_progress))
        };
        if let Some((side, progress_at_start)) = closing {
            return FingersGesture::Locked {
                side,
                progress_at_start,
                travel: self.locked_travel_within_reach(side, progress_at_start, right),
                last_travel: right,
            };
        }
        let reach_at_start =
            left_progress.mul_add(self.widths.left, -(right_progress * self.widths.right));
        FingersGesture::Free {
            reach_at_start,
            travel: self.free_travel_within_reach(reach_at_start, right),
            last_travel: right,
        }
    }

    fn locked_travel_within_reach(
        &self,
        side: SidebarSide,
        progress_at_start: f32,
        travel: f32,
    ) -> f32 {
        let width = self.width_of(side).max(1.0);
        match side {
            SidebarSide::Left => travel.clamp(
                -progress_at_start * width,
                (1.0 - progress_at_start) * width,
            ),
            SidebarSide::Right => travel.clamp(
                -(1.0 - progress_at_start) * width,
                progress_at_start * width,
            ),
        }
    }

    fn free_travel_within_reach(&self, reach_at_start: f32, travel: f32) -> f32 {
        (reach_at_start + travel).clamp(-self.widths.right, self.widths.left) - reach_at_start
    }

    fn follow_fingers(&mut self, gesture: FingersGesture, time: HostTime) {
        let (left_progress, right_progress) = progresses_under(gesture, self.widths);
        let (left_now, right_now) = self.progresses();
        if let Some(progress) = left_progress {
            self.left_progress.jump_to(f64::from(progress), time);
        }
        if let Some(progress) = right_progress {
            self.right_progress.jump_to(f64::from(progress), time);
        }
        if (
            left_progress.unwrap_or(left_now),
            right_progress.unwrap_or(right_now),
        ) != (left_now, right_now)
        {
            self.push_middle();
            self.requests.push(HostRequest::Frame);
        }
    }

    fn let_go(&mut self, gesture: FingersGesture, time: HostTime) -> SidebarsResponse {
        let last_travel = match gesture {
            FingersGesture::Locked { last_travel, .. }
            | FingersGesture::Free { last_travel, .. } => last_travel,
            FingersGesture::Undecided { .. } | FingersGesture::NotASwipe => 0.0,
        };
        let (left_progress, right_progress) = self.progresses();
        let settled_open = OpenSidebars {
            left: settles_open(left_progress, last_travel),
            right: settles_open(right_progress, -last_travel),
        };
        for (side, open) in [
            (SidebarSide::Left, settled_open.left),
            (SidebarSide::Right, settled_open.right),
        ] {
            self.move_progress(side, open, time);
        }
        self.requests.push(HostRequest::Frame);
        SidebarsResponse {
            taken: true,
            redraw: true,
            settled_open: Some(settled_open),
            ..SidebarsResponse::default()
        }
    }

    fn step_for_wheel(&mut self, right: f32, down: f32, time: HostTime) -> SidebarsResponse {
        let burst = &mut self.wheel_burst;
        let in_burst = burst
            .last_at
            .is_some_and(|last_at| time.0.saturating_sub(last_at.0) <= WHEEL_BURST_GAP);
        burst.last_at = Some(time);
        if !in_burst {
            burst.travel = 0.0;
            burst.stepped = false;
        }
        let sideways = right.abs() > down.abs();
        if !sideways {
            return SidebarsResponse::default();
        }
        if burst.stepped {
            return SidebarsResponse {
                taken: true,
                ..SidebarsResponse::default()
            };
        }
        burst.travel += right;
        if burst.travel.abs() < WHEEL_STEP_TRAVEL {
            return SidebarsResponse {
                taken: true,
                ..SidebarsResponse::default()
            };
        }
        burst.stepped = true;
        let to_the_right = burst.travel > 0.0;
        let mut open = self.open;
        match (to_the_right, open) {
            (true, OpenSidebars { right: true, .. }) => open.right = false,
            (true, _) => open.left = true,
            (false, OpenSidebars { left: true, .. }) => open.left = false,
            (false, _) => open.right = true,
        }
        SidebarsResponse {
            taken: true,
            settled_open: Some(open),
            ..SidebarsResponse::default()
        }
    }

    fn progresses(&self) -> (f32, f32) {
        let places = self.places();
        (places.left.progress, places.right.progress)
    }
}

const fn is_a_swipe(gesture: FingersGesture) -> bool {
    matches!(
        gesture,
        FingersGesture::Locked { .. } | FingersGesture::Free { .. }
    )
}

fn progresses_under(
    gesture: FingersGesture,
    widths: super::SidebarWidths,
) -> (Option<f32>, Option<f32>) {
    match gesture {
        FingersGesture::Locked {
            side: SidebarSide::Left,
            progress_at_start,
            travel,
            ..
        } => (
            Some((progress_at_start + travel / widths.left.max(1.0)).clamp(0.0, 1.0)),
            None,
        ),
        FingersGesture::Locked {
            side: SidebarSide::Right,
            progress_at_start,
            travel,
            ..
        } => (
            None,
            Some((progress_at_start - travel / widths.right.max(1.0)).clamp(0.0, 1.0)),
        ),
        FingersGesture::Free {
            reach_at_start,
            travel,
            ..
        } => {
            let reach = reach_at_start + travel;
            (
                Some((reach / widths.left.max(1.0)).clamp(0.0, 1.0)),
                Some((-reach / widths.right.max(1.0)).clamp(0.0, 1.0)),
            )
        }
        FingersGesture::Undecided { .. } | FingersGesture::NotASwipe => (None, None),
    }
}

fn settles_open(progress: f32, travel_towards_opening: f32) -> bool {
    if progress <= 0.0 {
        return false;
    }
    if progress >= 1.0 {
        return true;
    }
    if travel_towards_opening > FLICK_TRAVEL {
        return true;
    }
    if travel_towards_opening < -FLICK_TRAVEL {
        return false;
    }
    progress >= 0.5
}
