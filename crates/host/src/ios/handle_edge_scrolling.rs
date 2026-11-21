/// How near the top or the bottom of the scroll view a finger dragging a selection handle scrolls it, in points.
///
/// `UITextView` scrolled with the finger 8 points from its bottom and not at 12 (`docs/research/edge-scrolling.md`).
pub const HANDLE_EDGE_BAND: f64 = 10.0;

/// How fast the scroll view moves while a finger dragging a selection handle is held near its edge.
///
/// Each is a speed in points a second against how long the finger has been held there, in seconds: linear between
/// two, and the last kept after it. Fitted to `UITextView`'s scrolling in the simulator, whose speed grows with the time held and not with how
/// deep in the band the finger is (`docs/research/edge-scrolling.md`).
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
/// It scrolls as `UITextView` does: UIKit moves the handle and the selection, but scrolls no view of the app's.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HandleEdgeScrolling {
    hold: Option<EdgeHold>,
}

impl HandleEdgeScrolling {
    /// The finger dragging a handle is `finger_y` points from the top of a scroll view `view_height` points tall, at
    /// `at_s` seconds. A finger that comes into the band at an edge starts the time it is held there; one that leaves
    /// it stops the scrolling.
    pub fn finger_at(&mut self, finger_y: f64, view_height: f64, at_s: f64) {
        let edge = if finger_y < HANDLE_EDGE_BAND {
            Some(ScrollEdge::Top)
        } else if finger_y > view_height - HANDLE_EDGE_BAND {
            Some(ScrollEdge::Bottom)
        } else {
            None
        };
        match (edge, self.hold) {
            (Some(edge), Some(hold)) if hold.edge == edge => {}
            (Some(edge), _) => {
                self.hold = Some(EdgeHold {
                    edge,
                    since_s: at_s,
                    advanced_s: at_s,
                });
            }
            (None, _) => self.hold = None,
        }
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
        let distance = distance_held(to_s) - distance_held(from_s);
        match hold.edge {
            ScrollEdge::Top => -distance,
            ScrollEdge::Bottom => distance,
        }
    }
}

fn distance_held(held_s: f64) -> f64 {
    let mut distance = 0.0;
    for pair in HANDLE_EDGE_SCROLL_SPEEDS.windows(2) {
        let [(from_s, from_speed), (to_s, to_speed)] = [pair[0], pair[1]];
        if held_s <= from_s {
            return distance;
        }
        let until_s = held_s.min(to_s);
        let speed_at_until =
            from_speed + (to_speed - from_speed) * (until_s - from_s) / (to_s - from_s);
        distance = f64::midpoint(from_speed, speed_at_until).mul_add(until_s - from_s, distance);
    }
    let (last_s, last_speed) = HANDLE_EDGE_SCROLL_SPEEDS[HANDLE_EDGE_SCROLL_SPEEDS.len() - 1];
    last_speed.mul_add((held_s - last_s).max(0.0), distance)
}
