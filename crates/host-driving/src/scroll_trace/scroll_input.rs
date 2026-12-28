use std::path::PathBuf;

use host_macos::ScrollEventPhase;

use host_contract::Menus;

use super::drawing_scenarios::drawing_scenario;

/// How a program records a scroll trace: the scroll it plays, if any, and where the trace goes.
#[derive(Clone, Debug, PartialEq)]
pub struct ScrollTraceOptions {
    /// The inputs to play, one at each refresh of the display as [`ScrollPlayback`](super::ScrollPlayback) paces
    /// them, after which the window is closed. With none, the person scrolls by hand and the trace ends when the
    /// window is closed.
    pub scroll: Vec<ScrollInputStep>,
    /// The file the trace is written to when the program ends.
    pub trace_file: PathBuf,
    /// Who shows the menus of the app the trace is of.
    pub menus: Menus,
}

/// One input of a scroll that a trace plays, given to the window inside the program at a refresh of the display, as
/// [`ScrollPlayback`](super::ScrollPlayback) paces them.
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
    /// A wheel that clicks, turned by `lines` over the middle of the note list, with the notes sidebar open.
    NoteListWheelClick {
        /// How many lines it turned: positive shows what lies above.
        lines: i32,
    },
    /// A key pressed and let go: one that types `text`, or with ⌘ held, a shortcut.
    Key {
        /// What the key types, or the key of the shortcut.
        text: &'static str,
        /// Whether ⌘ is held.
        command: bool,
    },
    /// The mouse button pressed and let go on the text in the middle of the scroll view. Two in a row are a double
    /// click.
    Click,
    /// The mouse button pressed and let go on the button of the menu that the program that runs the app last named
    /// ([`note_frame_menu`](super::note_frame_menu)).
    MenuButtonClick,
    /// The Escape key pressed and let go, which closes the open menu with nothing chosen.
    MenuDismissal,
    /// The right arrow key pressed and let go with Shift held, which takes the selection a character further.
    SelectionExtendedByAKey,
    /// A line `scenario started` in the frame log, where the program writes one, before the frames a drawing scenario
    /// measures.
    ScenarioStarted,
    /// A line `scenario stopped` written there after those frames.
    ScenarioStopped,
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

/// The names of the scrolls that [`named_scroll`] knows: those a comparison runs, in its order, and then the runs the
/// Mac's frame budgets, its first use and its drawing scenarios are measured with.
pub const SCROLL_NAMES: [&str; 18] = [
    "trackpad-drag",
    "wheel",
    "past-the-start",
    "past-the-end",
    "scroll-bar-drag",
    "selection-past-the-end",
    "selection-past-the-start",
    "selection-held-past-the-end",
    "notebook-view-scroll",
    "note-list-scroll",
    "typing",
    "first-use",
    "menu-openings",
    "scenario-notebook-scroll",
    "scenario-note-list-scroll",
    "scenario-sidebars",
    "scenario-toolbar-fade",
    "scenario-typing",
];

pub(super) const SETTLING_REFRESHES: usize = 180;
pub(super) const RESTING_REFRESHES: usize = 60;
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
const NOTEBOOK_VIEW_CLICKS: usize = 300;
pub(super) const NOTE_LIST_CLICKS_EACH_WAY: usize = 120;
pub(super) const TYPED_WORDS: &str = "the quick brown fox jumps over the lazy dog ";
const TYPED_KEYS: usize = 200;
pub(super) const REFRESHES_EACH_KEY: usize = 3;
const FIRST_USE_CLICKS: usize = 120;
const FIRST_USE_TYPED: &str = "the quick brown fox";
const FIRST_USE_REFRESHES_EACH_KEY: usize = 4;
const SIDEBAR_REFRESHES: usize = 30;
const TIMES_THE_MENU_OPENS: usize = 11;
const MENU_REFRESHES: usize = 60;

/// The scroll called `name`, as the inputs a trace plays, or `None` for a name it does not know. Where it says a
/// refresh, it means one at which [`ScrollPlayback`](super::ScrollPlayback) plays.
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
/// ends with a second of rest. The runs the Mac's frame budgets are measured with, each ending with a second of rest:
///
/// - `notebook-view-scroll`: the scroll view put at the end, then 300 clicks of a wheel towards the start, one at
///   each refresh.
/// - `note-list-scroll`: 120 clicks of a wheel over the note list towards its end and 120 back, one at each refresh,
///   with the notes sidebar open as the library opened it, as the large generated library does.
/// - `typing`: 200 keys typed where the library opened, one every third refresh.
///
/// And `first-use`, from where the library opened as a person's first use would be: 120 clicks of a wheel towards
/// the end, one at each refresh, "the quick brown fox" typed a key every fourth refresh, and each sidebar opened and
/// closed with ⌘1 and ⌘2, half a second apart.
///
/// And `menu-openings`: three seconds of rest, then the note list filter's menu opened with a click on its button and
/// dismissed with Escape eleven times, a second apart.
///
/// And the drawing scenarios the app runs on the Mac, each a pass that is not measured and then those that are,
/// between [`ScrollInputStep::ScenarioStarted`] and [`ScrollInputStep::ScenarioStopped`]:
///
/// - `scenario-notebook-scroll`: 100 clicks of a wheel up from the end, and 600 more, one at each refresh, with the info
///   sidebar open.
/// - `scenario-note-list-scroll`: 120 clicks down the note list and 120 back, and twice more.
/// - `scenario-sidebars`: the info sidebar slid open and shut and the notes sidebar shut and open, and six times more.
/// - `scenario-toolbar-fade`: a double click on a word, which shows the toolbar, and a key that hides it, and twelve
///   times more.
/// - `scenario-typing`: 50 keys typed where the library opened, one every third refresh, and 200 more.
#[must_use]
pub fn named_scroll(name: &str) -> Option<Vec<ScrollInputStep>> {
    if let Some(mut run) = frame_run(name).or_else(|| drawing_scenario(name)) {
        run.extend(rest(RESTING_REFRESHES));
        return Some(run);
    }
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

fn frame_run(name: &str) -> Option<Vec<ScrollInputStep>> {
    let run = match name {
        "notebook-view-scroll" => std::iter::once(ScrollInputStep::JumpToEnd)
            .chain(rest(SETTLING_REFRESHES))
            .chain(wheel(1, NOTEBOOK_VIEW_CLICKS))
            .collect(),
        "note-list-scroll" => rest(RESTING_REFRESHES)
            .chain(list_wheel(-1, NOTE_LIST_CLICKS_EACH_WAY))
            .chain(list_wheel(1, NOTE_LIST_CLICKS_EACH_WAY))
            .collect(),
        "typing" => rest(RESTING_REFRESHES)
            .chain(typed(TYPED_WORDS, TYPED_KEYS, REFRESHES_EACH_KEY))
            .collect(),
        "first-use" => rest(RESTING_REFRESHES)
            .chain(wheel(-1, FIRST_USE_CLICKS))
            .chain(rest(SIDEBAR_REFRESHES))
            .chain(typed(
                FIRST_USE_TYPED,
                FIRST_USE_TYPED.len(),
                FIRST_USE_REFRESHES_EACH_KEY,
            ))
            .chain(
                ["1", "1", "2", "2"]
                    .into_iter()
                    .flat_map(|key| std::iter::once(shortcut(key)).chain(rest(SIDEBAR_REFRESHES))),
            )
            .collect(),
        "menu-openings" => rest(SETTLING_REFRESHES)
            .chain((0..TIMES_THE_MENU_OPENS).flat_map(|_| {
                [
                    ScrollInputStep::MenuButtonClick,
                    ScrollInputStep::MenuDismissal,
                ]
                .into_iter()
                .flat_map(|input| std::iter::once(input).chain(rest(MENU_REFRESHES)))
            }))
            .collect(),
        _ => return None,
    };
    Some(run)
}

pub(super) fn wheel(lines: i32, clicks: usize) -> impl Iterator<Item = ScrollInputStep> {
    std::iter::repeat_n(ScrollInputStep::WheelClick { lines }, clicks)
}

pub(super) fn list_wheel(lines: i32, clicks: usize) -> impl Iterator<Item = ScrollInputStep> {
    std::iter::repeat_n(ScrollInputStep::NoteListWheelClick { lines }, clicks)
}

pub(super) const fn shortcut(text: &'static str) -> ScrollInputStep {
    ScrollInputStep::Key {
        text,
        command: true,
    }
}

pub(super) fn typed(
    words: &'static str,
    keys: usize,
    refreshes_each_key: usize,
) -> impl Iterator<Item = ScrollInputStep> {
    (0..keys).flat_map(move |index| {
        let at = index % words.len();
        std::iter::once(ScrollInputStep::Key {
            text: &words[at..=at],
            command: false,
        })
        .chain(rest(refreshes_each_key - 1))
    })
}

pub(super) fn rest(refreshes: usize) -> impl Iterator<Item = ScrollInputStep> {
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
