/// How far to either side of the caret a finger may touch down for its tap to be a tap on the caret in place, in
/// points.
///
/// `UITextView` takes a tap as on the caret wherever it would put the caret where it already is, which reached 5
/// points to the right and 6 to the left of a caret at the start of a word in 17-point text, and not 6 to the right,
/// where it went to the word's end, or 8 to the left, where it went to the end of the word before
/// (`docs/design/toolbar.md`). The owner asked on 22 November 2026 for about that,
/// "maybe just a slight bit more forgiving".
pub const CARET_TAP_SIDEWAYS: f64 = 8.0;

/// How far above the top of the caret's line or below its bottom a finger may touch down to tap the caret, in points.
///
/// `UITextView` takes any tap on the caret's line, and no tap on another.
pub const CARET_TAP_ABOVE_AND_BELOW: f64 = 2.0;

/// How far a finger that touched down on the caret may move before it lifts and still be a tap on the caret in place,
/// in points.
///
/// `UITextView` still showed its edit menu after a finger moved 1 point, and dragged the caret after 3, and then
/// showed none (`docs/design/toolbar.md`).
pub const CARET_TAP_MOVEMENT: f64 = 4.0;

/// How long after a finger lifts another touch is the second of the platform's double tap, which selects a word and
/// is no tap on the caret, in seconds.
pub const DOUBLE_TAP_INTERVAL: f64 = 0.35;

/// Where the caret stands on the screen, in points: across at `x`, from the top of its line to the bottom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CaretPlace {
    /// Where it stands across.
    pub x: f64,
    /// The top of its line.
    pub top: f64,
    /// The bottom of its line.
    pub bottom: f64,
}

/// Where a finger is on the screen, in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FingerPoint {
    /// Across, from the left.
    pub x: f64,
    /// Down, from the top.
    pub y: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct TouchOnCaret {
    down: FingerPoint,
    moved_off: bool,
}

/// Whether a finger's touch on the text is a tap on the caret in place: it touched down near the caret, while the
/// selection was a caret, and lifted without moving further than a tap may.
///
/// While such a touch lasts the iOS host keeps the caret where it was, and tells the app of no drag of the selection,
/// whatever UIKit's gestures do with the touch; when it lifts the host asks the app for its toolbar itself, as UIKit
/// asks after a tap on the caret, since UIKit asks after no touch that held or moved.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CaretTap {
    touch: Option<TouchOnCaret>,
    last_lift_s: Option<f64>,
}

impl CaretTap {
    /// A finger touched down at `down` at `at_s` seconds, with the caret at `caret`, or with a selection that holds
    /// characters, or none, when `caret` is `None`.
    pub fn finger_down(&mut self, down: FingerPoint, caret: Option<CaretPlace>, at_s: f64) {
        let double_tap = self
            .last_lift_s
            .is_some_and(|lift_s| at_s - lift_s < DOUBLE_TAP_INTERVAL);
        self.touch = caret
            .filter(|_| !double_tap)
            .filter(|caret| {
                (down.x - caret.x).abs() <= CARET_TAP_SIDEWAYS
                    && down.y >= caret.top - CARET_TAP_ABOVE_AND_BELOW
                    && down.y <= caret.bottom + CARET_TAP_ABOVE_AND_BELOW
            })
            .map(|_| TouchOnCaret {
                down,
                moved_off: false,
            });
    }

    /// The finger is at `finger`. Once it has moved further from where it touched down than a tap may, its touch is
    /// no tap on the caret, even if it comes back.
    pub fn finger_at(&mut self, finger: FingerPoint) {
        if let Some(touch) = self.touch.as_mut()
            && (finger.x - touch.down.x).hypot(finger.y - touch.down.y) > CARET_TAP_MOVEMENT
        {
            touch.moved_off = true;
        }
    }

    /// Whether the finger that is down may still be tapping the caret in place.
    #[must_use]
    pub fn holds(&self) -> bool {
        self.touch.is_some_and(|touch| !touch.moved_off)
    }

    /// The finger lifted at `at_s` seconds; whether its touch was a tap on the caret in place.
    pub fn finger_lifted(&mut self, at_s: f64) -> bool {
        let tapped = self.holds();
        self.touch = None;
        self.last_lift_s = Some(at_s);
        tapped
    }

    /// The platform took the finger away at `at_s` seconds, which taps nothing.
    pub const fn finger_cancelled(&mut self, at_s: f64) {
        self.touch = None;
        self.last_lift_s = Some(at_s);
    }
}
