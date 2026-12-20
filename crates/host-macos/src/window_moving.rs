use geometry::Point;

const WINDOW_MOVING_BAND_HEIGHT: f32 = 32.0;
const MOVES_WINDOW_FROM_DISTANCE: f32 = 3.0;

/// Where the mouse's main button was pressed, and what decides whether a drag from there may move the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PressPlace {
    /// The point of the app area it was pressed at.
    pub position: Point,
    /// Whether the app says only paper lies there.
    pub on_bare_paper: bool,
    /// Whether the window fills the screen, where no drag moves it.
    pub in_full_screen: bool,
    /// Whether the window was inactive, so that the press is the one that activates it.
    pub activates_window: bool,
}

impl PressPlace {
    /// Whether a drag from it moves the window: on bare paper in the top 32 points, as high as a title bar with no
    /// toolbar. The host's window has a taller title bar, whose whole height `AppKit` would take drags in, text and
    /// controls among them.
    #[must_use]
    pub fn may_move_window(&self) -> bool {
        self.position.y < WINDOW_MOVING_BAND_HEIGHT && self.on_bare_paper && !self.in_full_screen
    }
}

/// Where a press goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PressGoes {
    /// To the app, as it comes.
    ToApp,
    /// Nowhere yet, since a drag from it may move the window.
    Nowhere,
}

/// Where a move of the mouse goes while its button is down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragGoes<E> {
    /// To the app, as it comes.
    ToApp,
    /// Nowhere.
    Nowhere,
    /// To the platform, which moves the window from this press on.
    MovesWindow(E),
}

/// Where a release goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReleaseGoes<E> {
    /// To the app, as it comes.
    ToApp,
    /// To the app after this press, which was held back from it.
    ToAppAfter(E),
    /// Nowhere.
    Nowhere,
}

/// Tells a drag that moves the window from a press that is the app's, holding the press back until it is known which
/// it is. `E` is the platform's event.
#[derive(Debug)]
pub struct WindowMoving<E> {
    last_press: LastPress<E>,
}

#[derive(Debug)]
enum LastPress<E> {
    Apps,
    Held { event: E, place: PressPlace },
    MovedWindow,
}

impl<E> Default for WindowMoving<E> {
    fn default() -> Self {
        Self {
            last_press: LastPress::Apps,
        }
    }
}

impl<E> WindowMoving<E> {
    /// Takes the press `event` is, at `place`.
    pub fn press(&mut self, event: E, place: PressPlace) -> PressGoes {
        if place.may_move_window() {
            self.last_press = LastPress::Held { event, place };
            PressGoes::Nowhere
        } else {
            self.last_press = LastPress::Apps;
            PressGoes::ToApp
        }
    }

    /// Takes a move to `position` with the button down.
    pub fn drag(&mut self, position: Point) -> DragGoes<E> {
        match std::mem::replace(&mut self.last_press, LastPress::MovedWindow) {
            LastPress::Apps => {
                self.last_press = LastPress::Apps;
                DragGoes::ToApp
            }
            LastPress::Held { event, place } if far_enough(place.position, position) => {
                DragGoes::MovesWindow(event)
            }
            held @ LastPress::Held { .. } => {
                self.last_press = held;
                DragGoes::Nowhere
            }
            LastPress::MovedWindow => DragGoes::Nowhere,
        }
    }

    /// Takes a press of another button, and gives the held press the app is to be told of before it. One that activated
    /// the window stays held.
    pub fn other_button_pressed(&mut self) -> Option<E> {
        match std::mem::replace(&mut self.last_press, LastPress::Apps) {
            LastPress::Held { event, place } if !place.activates_window => Some(event),
            kept => {
                self.last_press = kept;
                None
            }
        }
    }

    /// Takes the button's release. A held press that activated the window has done all it does.
    pub fn release(&mut self) -> ReleaseGoes<E> {
        match std::mem::replace(&mut self.last_press, LastPress::Apps) {
            LastPress::Apps => ReleaseGoes::ToApp,
            LastPress::Held { event, place } if !place.activates_window => {
                ReleaseGoes::ToAppAfter(event)
            }
            LastPress::Held { .. } | LastPress::MovedWindow => ReleaseGoes::Nowhere,
        }
    }
}

fn far_enough(from: Point, to: Point) -> bool {
    (to.x - from.x).hypot(to.y - from.y) >= MOVES_WINDOW_FROM_DISTANCE
}
