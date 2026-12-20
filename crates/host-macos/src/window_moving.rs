use geometry::Point;
use host_contract::HitKind;

const WINDOW_MOVING_BAND_HEIGHT: f32 = 32.0;
const MOVES_WINDOW_FROM_DISTANCE: f32 = 3.0;

/// A press of the mouse held back from the app, since a drag from it moves the window.
///
/// It is on bare paper in the band a title bar with no toolbar covers, 32 points tall. The host's window has a taller
/// title bar, whose whole height `AppKit` would take drags in, text and controls among them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowMovingPress {
    position: Point,
}

impl WindowMovingPress {
    /// The press at `position` of the app area, over what the app says is `under` it, or `None` when it is the app's.
    #[must_use]
    pub fn held_at(position: Point, under: HitKind) -> Option<Self> {
        (position.y < WINDOW_MOVING_BAND_HEIGHT && under == HitKind::Background)
            .then_some(Self { position })
    }

    /// Whether the mouse, dragged to `position`, is far enough from the press to move the window.
    #[must_use]
    pub fn moves_window_at(&self, position: Point) -> bool {
        let across = position.x - self.position.x;
        let down = position.y - self.position.y;
        across.hypot(down) >= MOVES_WINDOW_FROM_DISTANCE
    }
}
