use geometry::{Point, Vector, pixels_from_f64};
use host_contract::{Modifiers, ScrollDelta, ScrollEvent, ScrollPhase};

use super::ScrollEventPhase;

/// A scroll event as `AppKit` gives it, in the host's own words.
///
/// It holds its scrolling deltas in points, or in lines when it is not precise, as the fingers or the wheel moved,
/// the phases of its gesture and of its momentum, and where it happened in the app area.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AppKitScroll {
    /// `scrollingDeltaX` and `scrollingDeltaY`: positive when the fingers move right and down with natural
    /// scrolling.
    pub scrolling_delta: (f64, f64),
    /// Whether the deltas are points from a trackpad, `hasPreciseScrollingDeltas`, rather than a wheel's lines.
    pub precise: bool,
    /// The phase of the gesture of the fingers.
    pub gesture: ScrollEventPhase,
    /// The phase of the momentum after it.
    pub momentum: ScrollEventPhase,
    /// Where the pointer is, in the app area.
    pub position: Point,
}

/// The gestures across the axis of a scroll view that scrolls up and down, which the app takes in its place.
///
/// No scroll view under it takes them (`docs/design/host-contract.md`, "What no scroller takes reaches the app"). It
/// decides once a gesture, at its first event that moves, by whether that move is more sideways than up and down,
/// and keeps the decision to the gesture's end and through its momentum, which is dropped. A wheel's click with no
/// gesture is decided alone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AcrossAxisGestures {
    passing_on: Option<bool>,
}

impl AcrossAxisGestures {
    /// What to pass on to the app for one scroll event of `AppKit`'s, in the contract's terms, or `None` when the
    /// scroll view takes the event. An empty list drops it: the momentum of a gesture passed on.
    pub fn pass_on(&mut self, scroll: AppKitScroll) -> Option<Vec<ScrollEvent>> {
        let (dx, dy) = scroll.scrolling_delta;
        let mostly_sideways = dx.abs() > dy.abs();
        let moved = dx != 0.0 || dy != 0.0;
        if scroll.gesture == ScrollEventPhase::Absent && scroll.momentum == ScrollEventPhase::Absent
        {
            return mostly_sideways.then(|| vec![event(scroll, ScrollPhase::Wheel, true)]);
        }
        if matches!(
            scroll.gesture,
            ScrollEventPhase::MayBegin | ScrollEventPhase::Began
        ) {
            self.passing_on = None;
        }
        if scroll.momentum != ScrollEventPhase::Absent {
            return (self.passing_on == Some(true)).then(Vec::new);
        }
        let mut passed = Vec::new();
        if self.passing_on.is_none() && moved {
            self.passing_on = Some(mostly_sideways);
            if mostly_sideways {
                passed.push(event(scroll, ScrollPhase::FingerStart, false));
            }
        }
        if self.passing_on != Some(true) {
            return None;
        }
        let phase = match scroll.gesture {
            ScrollEventPhase::Ended | ScrollEventPhase::Cancelled => ScrollPhase::FingerEnd,
            _ => ScrollPhase::FingerMove,
        };
        passed.push(event(scroll, phase, true));
        Some(passed)
    }
}

fn event(scroll: AppKitScroll, phase: ScrollPhase, with_delta: bool) -> ScrollEvent {
    let (dx, dy) = if with_delta {
        scroll.scrolling_delta
    } else {
        (0.0, 0.0)
    };
    let moved_by = Vector::new(pixels_from_f64(-dx), pixels_from_f64(-dy));
    ScrollEvent {
        delta: if scroll.precise {
            ScrollDelta::Pixels(moved_by)
        } else {
            ScrollDelta::Lines(moved_by)
        },
        phase,
        position: scroll.position,
        modifiers: Modifiers::NONE,
    }
}
