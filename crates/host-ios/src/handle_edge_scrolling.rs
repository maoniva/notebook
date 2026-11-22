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

/// How fast the scroll view moves while a finger dragging a selection handle is held at its top or past its bottom.
///
/// Each is a speed in points a second against how long the finger has been held there, in seconds: linear between
/// two, and the last kept after it. It starts at a speed whose lines can be read as they pass, grows gently and stops
/// at one where a paragraph can still be stopped on, as the owner asked on the phone; `UITextView` in the simulator
/// starts slower and races away, or with a finger that is never quite still, ramps and falls back again and again
/// (`docs/research/edge-scrolling.md`).
pub const HANDLE_EDGE_SCROLL_SPEEDS: [(f64, f64); 4] =
    [(0.0, 120.0), (1.0, 240.0), (2.0, 480.0), (2.5, 600.0)];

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
    since_s: f64,
    advanced_s: f64,
}

/// How far the iOS host scrolls its scroll view while the platform's selection handle is dragged to an edge.
///
/// It scrolls from where `UITextView` does: UIKit moves the handle and the selection, but scrolls no view of the app's.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HandleEdgeScrolling {
    hold: Option<EdgeHold>,
}

impl HandleEdgeScrolling {
    /// The finger dragging a handle is `finger_y` points from the top of the scroll view, which shows `seen`, at
    /// `at_s` seconds. A finger that comes to an edge starts the time it is held there, a finger that moves within it
    /// keeps it, and one that leaves it stops the scrolling.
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
        if self.hold.is_some_and(|hold| hold.edge == edge) {
            return;
        }
        self.hold = Some(EdgeHold {
            edge,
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
        let distance = distance_held(&HANDLE_EDGE_SCROLL_SPEEDS, to_s)
            - distance_held(&HANDLE_EDGE_SCROLL_SPEEDS, from_s);
        match hold.edge {
            ScrollEdge::Top => -distance,
            ScrollEdge::Bottom => distance,
        }
    }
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
