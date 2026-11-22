use std::path::PathBuf;

use host_macos::ScrollEventPhase;

/// How a program records a scroll trace: the scroll it plays, if any, and where the trace goes.
#[derive(Clone, Debug, PartialEq)]
pub struct ScrollTraceOptions {
    /// The inputs to play, one at each refresh of the display, after which the window is closed. With none, the
    /// person scrolls by hand and the trace ends when the window is closed.
    pub scroll: Vec<ScrollInputStep>,
    /// The file the trace is written to when the program ends.
    pub trace_file: PathBuf,
}

/// One input of a scroll that a trace plays, one at each refresh of the display, given to the window inside the
/// program.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ScrollInputStep {
    /// A scroll event of a gesture on the trackpad, scrolling by `delta_y` points: positive shows what lies above.
    Gesture {
        /// Where the event stands in the gesture.
        gesture: ScrollEventPhase,
        /// How far it scrolls, in points.
        delta_y: f64,
    },
    /// A wheel that clicks, turned by `lines`: positive shows what lies above.
    WheelClick {
        /// How many lines it turned.
        lines: i32,
    },
    /// Nothing, for one refresh.
    Rest,
    /// The scroll view put at its start at once, as before a scroll begins.
    JumpToStart,
    /// The scroll view put at its end at once.
    JumpToEnd,
    /// The mouse button pressed on the middle of the scroll bar's knob.
    KnobPress,
    /// The pressed mouse moved to a place along the scroll bar's track, from 0 at its top to 1 at its bottom.
    KnobDrag {
        /// The place along the track.
        track_fraction: f64,
    },
    /// The mouse button let go, where the last drag left it.
    KnobRelease,
    /// The mouse button pressed on the text in the middle of the scroll view, as a selection starts.
    SelectionPress,
    /// The pressed mouse moved to `past_the_end` points below the bottom of the scroll view, or above its top when
    /// negative, in the middle of its width.
    SelectionDrag {
        /// How far past the bottom of the scroll view the pointer is, in points.
        past_the_end: f64,
    },
    /// The mouse button let go, where the last selection drag left it.
    SelectionRelease,
}

/// The names of the scrolls that [`named_scroll`] knows, in the order a comparison runs them.
pub const SCROLL_NAMES: [&str; 8] = [
    "trackpad-drag",
    "wheel",
    "past-the-start",
    "past-the-end",
    "scroll-bar-drag",
    "selection-past-the-end",
    "selection-past-the-start",
    "selection-held-past-the-end",
];

const SETTLING_REFRESHES: usize = 180;
const RESTING_REFRESHES: usize = 60;
const DRAG_REFRESHES: usize = 60;
const DRAG_DISTANCE_EACH_REFRESH: f64 = 12.0;
const PAST_AN_END_REFRESHES: usize = 25;
const WHEEL_CLICKS: usize = 20;
const KNOB_DRAG_TO: f64 = 0.5;
const KNOB_DRAG_FROM: f64 = 0.98;
const SELECTION_DISTANCES_PAST_THE_END: [f64; 10] =
    [1.0, 2.0, 4.0, 8.0, 16.0, 32.0, 64.0, 128.0, 256.0, 512.0];
const SELECTION_DISTANCES_PAST_THE_START: [f64; 10] = [
    -1.0, -2.0, -4.0, -8.0, -16.0, -32.0, -64.0, -128.0, -256.0, -512.0,
];
const SELECTION_HOLD_REFRESHES: usize = 90;
const SELECTION_HELD_DISTANCE: f64 = 16.0;
const SELECTION_HELD_REFRESHES: usize = 360;

/// The scroll called `name`, as the inputs a trace plays, one at each refresh, or `None` for a name it does not
/// know.
///
/// - `trackpad-drag`: a drag with two fingers from the end towards the start, 12 points a refresh for a second.
/// - `wheel`: twenty clicks of a wheel from the end towards the start, one every third refresh.
/// - `past-the-start` and `past-the-end`: a drag of 12 points a refresh past that end, held for 25 refreshes, then
///   let go.
/// - `scroll-bar-drag`: the scroll bar's knob pressed at the end and dragged a refresh at a time to the middle of
///   the track.
/// - `selection-past-the-end`: a press on the text at the start, then the pressed mouse moved 1, 2, 4 and on to 512
///   points below the scroll view, held still for a second and a half at each, then let go.
/// - `selection-past-the-start`: the same from the end, above the scroll view.
/// - `selection-held-past-the-end`: a press on the text at the start, then the pressed mouse held still 16 points
///   below the scroll view for six seconds, then let go.
///
/// Each starts with the scroll view put at the end the scroll starts from and left to settle for three seconds, and
/// ends with a second of rest.
#[must_use]
pub fn named_scroll(name: &str) -> Option<Vec<ScrollInputStep>> {
    let (start, mut steps) = match name {
        "trackpad-drag" => (
            ScrollInputStep::JumpToEnd,
            drag(DRAG_DISTANCE_EACH_REFRESH, DRAG_REFRESHES),
        ),
        "wheel" => (ScrollInputStep::JumpToEnd, wheel_clicks()),
        "past-the-start" => (
            ScrollInputStep::JumpToStart,
            drag(DRAG_DISTANCE_EACH_REFRESH, PAST_AN_END_REFRESHES),
        ),
        "past-the-end" => (
            ScrollInputStep::JumpToEnd,
            drag(-DRAG_DISTANCE_EACH_REFRESH, PAST_AN_END_REFRESHES),
        ),
        "scroll-bar-drag" => (ScrollInputStep::JumpToEnd, knob_drag()),
        "selection-past-the-end" => (
            ScrollInputStep::JumpToStart,
            selection_drag(&SELECTION_DISTANCES_PAST_THE_END, SELECTION_HOLD_REFRESHES),
        ),
        "selection-past-the-start" => (
            ScrollInputStep::JumpToEnd,
            selection_drag(
                &SELECTION_DISTANCES_PAST_THE_START,
                SELECTION_HOLD_REFRESHES,
            ),
        ),
        "selection-held-past-the-end" => (
            ScrollInputStep::JumpToStart,
            selection_drag(&[SELECTION_HELD_DISTANCE], SELECTION_HELD_REFRESHES),
        ),
        _ => return None,
    };
    let other_end = if start == ScrollInputStep::JumpToEnd {
        ScrollInputStep::JumpToStart
    } else {
        ScrollInputStep::JumpToEnd
    };
    let mut scroll = Vec::new();
    for jump in [other_end, start, start] {
        scroll.push(jump);
        scroll.extend(rest(SETTLING_REFRESHES));
    }
    scroll.append(&mut steps);
    scroll.extend(rest(RESTING_REFRESHES));
    Some(scroll)
}

fn rest(refreshes: usize) -> impl Iterator<Item = ScrollInputStep> {
    std::iter::repeat_n(ScrollInputStep::Rest, refreshes)
}

const fn gesture(gesture: ScrollEventPhase, delta_y: f64) -> ScrollInputStep {
    ScrollInputStep::Gesture { gesture, delta_y }
}

fn drag(delta_y: f64, refreshes: usize) -> Vec<ScrollInputStep> {
    let mut steps = vec![
        gesture(ScrollEventPhase::MayBegin, 0.0),
        gesture(ScrollEventPhase::Began, delta_y / 2.0),
    ];
    steps.extend(std::iter::repeat_n(
        gesture(ScrollEventPhase::Changed, delta_y),
        refreshes,
    ));
    steps.push(gesture(ScrollEventPhase::Ended, 0.0));
    steps
}

fn wheel_clicks() -> Vec<ScrollInputStep> {
    (0..WHEEL_CLICKS)
        .flat_map(|_| {
            [
                ScrollInputStep::WheelClick { lines: 1 },
                ScrollInputStep::Rest,
                ScrollInputStep::Rest,
            ]
        })
        .collect()
}

fn knob_drag() -> Vec<ScrollInputStep> {
    let mut steps = vec![ScrollInputStep::KnobPress];
    steps.extend((1..=DRAG_REFRESHES).map(|step| {
        let share = f64::from(u32::try_from(step).unwrap_or(u32::MAX))
            / f64::from(u32::try_from(DRAG_REFRESHES).unwrap_or(u32::MAX));
        ScrollInputStep::KnobDrag {
            track_fraction: (KNOB_DRAG_TO - KNOB_DRAG_FROM).mul_add(share, KNOB_DRAG_FROM),
        }
    }));
    steps.push(ScrollInputStep::KnobRelease);
    steps
}

fn selection_drag(distances_past_the_end: &[f64], hold_refreshes: usize) -> Vec<ScrollInputStep> {
    let mut steps = vec![ScrollInputStep::SelectionPress, ScrollInputStep::Rest];
    for &past_the_end in distances_past_the_end {
        steps.push(ScrollInputStep::SelectionDrag { past_the_end });
        steps.extend(rest(hold_refreshes));
    }
    steps.push(ScrollInputStep::SelectionRelease);
    steps
}
