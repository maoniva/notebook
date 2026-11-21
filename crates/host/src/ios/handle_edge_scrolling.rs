/// How far below the top of what the scroll view shows a finger dragging a selection handle scrolls it up, in
/// points.
///
/// `UITextView` scrolled up with the finger 2 points below the status bar and not at 4 (`docs/research/edge-scrolling.md`).
pub const HANDLE_TOP_BAND: f64 = 3.0;

/// How far past the bottom of what the scroll view shows a finger dragging a selection handle must be to scroll it
/// down, in points: the handle hangs below the text it drags.
///
/// `UITextView` scrolled down with the finger 24 points past the top of the home indicator or the keyboard, and not
/// at 22 (`docs/research/edge-scrolling.md`).
pub const HANDLE_BOTTOM_REACH: f64 = 23.0;

/// How fast the scroll view moves down while a finger dragging a selection handle is held past its bottom.
///
/// Each is a speed in points a second against how long the finger has been held there, in seconds: linear between
/// two, and the last kept after it. Fitted to `UITextView`'s scrolling in the simulator, whose speed grows with the
/// time held and not with how deep the finger is (`docs/research/edge-scrolling.md`).
pub const HANDLE_EDGE_SCROLL_SPEEDS: [(f64, f64); 10] = [
    (0.0, 13.0),
    (0.5, 18.0),
    (1.0, 36.0),
    (1.5, 87.0),
    (1.8, 240.0),
    (2.0, 710.0),
    (2.1, 1_400.0),
    (2.2, 8_600.0),
    (2.3, 12_200.0),
    (3.0, 17_000.0),
];

/// How fast the scroll view moves up while a finger dragging a selection handle is held at its top, as
/// [`HANDLE_EDGE_SCROLL_SPEEDS`] is for the bottom: `UITextView` speeds up sooner there.
pub const HANDLE_TOP_EDGE_SCROLL_SPEEDS: [(f64, f64); 11] = [
    (0.0, 13.0),
    (0.5, 24.0),
    (0.8, 45.0),
    (1.0, 85.0),
    (1.2, 200.0),
    (1.35, 400.0),
    (1.45, 1_300.0),
    (1.55, 5_600.0),
    (2.0, 6_900.0),
    (2.3, 9_200.0),
    (2.6, 17_000.0),
];

/// How fast the scroll view must be moving up for a move of the finger held at the top to start its time held
/// again, in points a second.
///
/// A finger at rest is never quite still. `UITextView`, held at the top by a finger that moved a point every tenth
/// of a second, sped up to about 1,600 points a second, stopped, and started again from its slowest
/// (`docs/research/edge-scrolling.md`).
pub const HANDLE_TOP_RESTART_SPEED: f64 = 1_000.0;

/// The part of the scroll view `UITextView` would show the text in, in points from the scroll view's top.
///
/// It reaches from the bottom of the status bar to the top of the home indicator, or of the keyboard when it is up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeenSpan {
    /// Where it starts: the bottom of the band the platform covers at the top, the status bar.
    pub top: f64,
    /// Where it ends: the top of the band the platform covers at the bottom, or of the keyboard.
    pub bottom: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ScrollEdge {
    Top,
    Bottom,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct EdgeHold {
    edge: ScrollEdge,
    finger_y: f64,
    since_s: f64,
    advanced_s: f64,
}

/// How far the iOS host scrolls its scroll view while the platform's selection handle is dragged to an edge.
///
/// It scrolls as `UITextView` does: UIKit moves the handle and the selection, but scrolls no view of the app's.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HandleEdgeScrolling {
    hold: Option<EdgeHold>,
}

impl HandleEdgeScrolling {
    /// The finger dragging a handle is `finger_y` points from the top of the scroll view, which shows `seen`, at
    /// `at_s` seconds. A finger that comes to an edge starts the time it is held there, and so does one at the top
    /// that moves while the view scrolls up at [`HANDLE_TOP_RESTART_SPEED`] or more; one that leaves it stops the
    /// scrolling.
    pub fn finger_at(&mut self, finger_y: f64, seen: SeenSpan, at_s: f64) {
        let edge = if finger_y < seen.top + HANDLE_TOP_BAND {
            Some(ScrollEdge::Top)
        } else if finger_y > seen.bottom + HANDLE_BOTTOM_REACH {
            Some(ScrollEdge::Bottom)
        } else {
            None
        };
        let Some(edge) = edge else {
            self.hold = None;
            return;
        };
        if let Some(hold) = self.hold.as_mut()
            && hold.edge == edge
            && !hold.restarts_at(finger_y)
        {
            hold.finger_y = finger_y;
            return;
        }
        self.hold = Some(EdgeHold {
            edge,
            finger_y,
            since_s: at_s,
            advanced_s: at_s,
        });
    }

    /// The finger lifted, or the drag ended: nothing scrolls until a finger is held at an edge again.
    pub const fn finger_lifted(&mut self) {
        self.hold = None;
    }

    /// Whether a finger is held at an edge, so that the scroll view scrolls at each refresh.
    #[must_use]
    pub const fn is_scrolling(&self) -> bool {
        self.hold.is_some()
    }

    /// How far to scroll the view from the last advance to `at_s` seconds, in points: down when positive, up when
    /// negative, and none while no finger is held at an edge.
    pub fn advance(&mut self, at_s: f64) -> f64 {
        let Some(hold) = self.hold.as_mut() else {
            return 0.0;
        };
        let from_s = hold.advanced_s - hold.since_s;
        let to_s = (at_s - hold.since_s).max(from_s);
        hold.advanced_s = hold.since_s + to_s;
        let speeds = hold.edge.speeds();
        let distance = distance_held(speeds, to_s) - distance_held(speeds, from_s);
        match hold.edge {
            ScrollEdge::Top => -distance,
            ScrollEdge::Bottom => distance,
        }
    }
}

impl ScrollEdge {
    const fn speeds(self) -> &'static [(f64, f64)] {
        match self {
            Self::Top => &HANDLE_TOP_EDGE_SCROLL_SPEEDS,
            Self::Bottom => &HANDLE_EDGE_SCROLL_SPEEDS,
        }
    }
}

impl EdgeHold {
    fn restarts_at(&self, finger_y: f64) -> bool {
        let held_s = self.advanced_s - self.since_s;
        self.edge == ScrollEdge::Top
            && (finger_y - self.finger_y).abs() > f64::EPSILON
            && speed_held(self.edge.speeds(), held_s) >= HANDLE_TOP_RESTART_SPEED
    }
}

fn speed_held(speeds: &[(f64, f64)], held_s: f64) -> f64 {
    for pair in speeds.windows(2) {
        let [(from_s, from_speed), (to_s, to_speed)] = [pair[0], pair[1]];
        if held_s < to_s {
            let share = ((held_s - from_s) / (to_s - from_s)).max(0.0);
            return (to_speed - from_speed).mul_add(share, from_speed);
        }
    }
    speeds.last().map_or(0.0, |&(_, speed)| speed)
}

fn distance_held(speeds: &[(f64, f64)], held_s: f64) -> f64 {
    let mut distance = 0.0;
    for pair in speeds.windows(2) {
        let [(from_s, from_speed), (to_s, to_speed)] = [pair[0], pair[1]];
        if held_s <= from_s {
            return distance;
        }
        let until_s = held_s.min(to_s);
        let speed_at_until =
            from_speed + (to_speed - from_speed) * (until_s - from_s) / (to_s - from_s);
        distance = f64::midpoint(from_speed, speed_at_until).mul_add(until_s - from_s, distance);
    }
    let (last_s, last_speed) = speeds.last().copied().unwrap_or_default();
    last_speed.mul_add((held_s - last_s).max(0.0), distance)
}
