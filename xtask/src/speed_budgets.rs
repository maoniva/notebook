#![deny(dead_code)]

mod printed;

pub use printed::{printed_budget, usage};

mod limits;

pub use limits::{
    BudgetLimit, Frames, Milliseconds, Pixels, ShareAtMost, ShareWithin, SlowFrameShare,
};

/// This file, as a report names it.
pub const SPEED_BUDGETS_FILE: &str = "xtask/src/speed_budgets.rs";

/// A machine a budget is held on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Machine {
    /// The Linux machine, measured by `cargo xtask speed`.
    Linux,
    /// The Mac app, measured by `tools/speed-mac.sh` and `tools/compare-scrolling-mac.sh`.
    MacApp,
    /// The iOS simulator on the Mac, measured by the measuring build through `tools/measuring-simulator.sh`.
    Simulator,
}

impl Machine {
    const fn words(self) -> &'static str {
        match self {
            Self::Linux => "Linux",
            Self::MacApp => "the Mac app",
            Self::Simulator => "the iOS simulator",
        }
    }
}

/// A budget known not to hold: the issue that holds it, and the row of `docs/not-yet.md` that says what is missing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotHeld {
    /// The issue that holds the budget.
    pub issue: u32,
    /// How the row of `docs/not-yet.md` starts.
    pub not_yet_row: &'static str,
}

/// One speed budget. A measurement of `cargo xtask speed` reports through its budget, so that it cannot report without
/// one, and a budget nothing reads does not build. The Mac's and the simulator's budgets for a scroll and for a frame,
/// and the Mac's for a cold open, are the exception: their measurement is outside `xtask`, which prints them by name
/// for `tools/compare-scrolling-mac.sh`, `tools/speed-mac.sh` and `tools/measuring-simulator.sh`, and the script
/// driver checks those names only when it runs (`docs/not-yet.md`). `docs/architecture.md`, "Speed budgets", says how
/// a budget is set, and `docs/speed-measurements.md` holds the runs each was set from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpeedBudget<Limit> {
    /// The name its report gives it.
    pub name: &'static str,
    /// What it measures, in one line.
    pub measures: &'static str,
    /// The machines it is held on.
    pub held_on: &'static [Machine],
    /// The limit.
    pub limit: Limit,
    /// Whether it is known not to hold.
    pub not_held: Option<NotHeld>,
}

const LINUX: &[Machine] = &[Machine::Linux];
const LINUX_AND_MAC_APP: &[Machine] = &[Machine::Linux, Machine::MacApp];
const MAC_APP: &[Machine] = &[Machine::MacApp];
const SIMULATOR: &[Machine] = &[Machine::Simulator];

const fn within(count: f64, milliseconds: f64) -> ShareWithin {
    ShareWithin {
        count,
        out_of: 100.0,
        milliseconds,
    }
}

const fn on_linux<Limit>(
    name: &'static str,
    measures: &'static str,
    limit: Limit,
) -> SpeedBudget<Limit> {
    SpeedBudget {
        name,
        measures,
        held_on: LINUX,
        limit,
        not_held: None,
    }
}

/// 95 in 100 within 3 ms.
pub const TYPING_WORK: SpeedBudget<ShareWithin> = SpeedBudget {
    held_on: LINUX_AND_MAC_APP,
    ..on_linux(
        "The work for one keystroke",
        "edit, layout and display list, from the key arriving to the end of the app's part of its frame",
        within(95.0, 3.0),
    )
};

/// 99 in 100 within 20 ms, each key in one frame with its glyph and its caret.
pub const KEY_TO_FRAME: SpeedBudget<ShareWithin> = SpeedBudget {
    held_on: LINUX_AND_MAC_APP,
    ..on_linux(
        "A key press to its frame",
        "from the key arriving to its frame presented, and how many frames it took",
        within(99.0, 20.0),
    )
};

/// At most 4 frames in 100 over 16.7 ms: the slowest of three runs in each note order had 2.85
/// (`docs/speed-measurements.md`).
pub const SCROLLING_SLOW_FRAMES: SpeedBudget<SlowFrameShare> = on_linux(
    "Scrolling fast through 200 notes",
    "frames of a fast wheel from the end of the large generated library to its start whose app part, drawing and \
     presenting take over the time",
    SlowFrameShare {
        count: 4.0,
        out_of: 100.0,
        milliseconds: 16.7,
    },
);

/// 0 pixels: no block moves except by the scroll itself.
pub const SCROLLING_DRIFT_PIXELS: SpeedBudget<Pixels> = on_linux(
    "Drift while scrolling",
    "how far any block drawn in two frames one after the other moved other than by the scroll",
    Pixels(0),
);

/// 0 frames.
pub const SCROLLING_PAPER_FRAMES: SpeedBudget<Frames> = on_linux(
    "Paper in place of blocks while scrolling fast",
    "frames of the scrolling run that drew paper where blocks belong",
    Frames(0),
);

/// 24 ms.
pub const SCROLLING_APP_PART_MILLISECONDS: SpeedBudget<Milliseconds> = on_linux(
    "The app's part of a frame while scrolling fast",
    "the longest app part of a frame of the scrolling run",
    Milliseconds(24.0),
);

/// 95 in 100 within 8 ms: the slowest of three runs took 6.18 ms (`docs/speed-measurements.md`).
pub const STRIP_PAN: SpeedBudget<ShareWithin> = on_linux(
    "The strip's pan",
    "each frame's drawing, the main thread and the graphics card together, while the strip pans over the large \
     generated library, drawn off the screen at an iPhone's size",
    within(95.0, 8.0),
);

/// 240 ms.
pub const COLD_OPEN_AFTER_INSTALL_MILLISECONDS: SpeedBudget<Milliseconds> = on_linux(
    "Cold open on Linux, the first launch after an install",
    "the median of 5, with the program's cache folder and the driver's shader cache emptied, from process start to the first \
     presented frame",
    Milliseconds(240.0),
);

/// 150 ms.
pub const COLD_OPEN_FIRST_LAUNCH_MILLISECONDS: SpeedBudget<Milliseconds> = on_linux(
    "Cold open on Linux, the first launch on a library file",
    "the median of 10, from process start to the first presented frame",
    Milliseconds(150.0),
);

/// 150 ms.
pub const COLD_OPEN_LATER_LAUNCH_MILLISECONDS: SpeedBudget<Milliseconds> = on_linux(
    "Cold open on Linux, a later launch",
    "the median of 10, from process start to the first presented frame",
    Milliseconds(150.0),
);

/// 240 ms.
pub const COLD_OPEN_AFTER_REBOOT_MILLISECONDS: SpeedBudget<Milliseconds> = on_linux(
    "Cold open on Linux after a reboot, with the page cache dropped",
    "the median of 5, from process start to the first presented frame",
    Milliseconds(240.0),
);

/// 33.3 ms, two refreshes of the virtual monitor's 60 Hz.
pub const FIRST_USE_SLOWEST_FRAME_MILLISECONDS: SpeedBudget<Milliseconds> = on_linux(
    "No stutter on a first use on Linux",
    "the slowest frame after the first of 5 first launches after an install, each opening, scrolling with the wheel, \
     typing and opening each sidebar, with the program's cache folder and the driver's shader cache emptied",
    Milliseconds(33.3),
);

/// 33.3 ms, two refreshes of the virtual monitor's 60 Hz, on the launch a person sees every day.
pub const FIRST_USE_LATER_LAUNCH_SLOWEST_FRAME_MILLISECONDS: SpeedBudget<Milliseconds> = on_linux(
    "No stutter on a later launch on Linux",
    "the slowest frame after the first of 5 later launches, each opening, scrolling with the wheel, typing and \
     opening each sidebar, with the caches the launch after an install filled",
    Milliseconds(33.3),
);

/// 95 in 100 within 4 ms.
pub const READING: SpeedBudget<ShareWithin> = on_linux(
    "Reading one screen of blocks from storage",
    "from sending the request to the storage thread to taking in its reply, over every screen of the large \
     generated library on a first and a later launch",
    within(95.0, 4.0),
);

/// 95 in 100 within 3 ms.
pub const SAVING: SpeedBudget<ShareWithin> = SpeedBudget {
    held_on: LINUX_AND_MAC_APP,
    ..on_linux(
        "Saving 3 unsaved blocks",
        "the anchor's block of the 8,200-block note and the two after it, with the viewport anchor, from asking for \
         the save to taking in its answer, 100 saves",
        within(95.0, 3.0),
    )
};

/// 95 in 100 within 8 ms.
pub const SLICE_WRITING: SpeedBudget<ShareWithin> = on_linux(
    "Writing a remote change of one slice",
    "one ApplyRemoteChange of as many changed blocks as a slice holds, with the sync engine's receipt, from sending \
     the request to the storage thread to taking in its reply, 100 changes",
    within(95.0, 8.0),
);

/// 95 in 100 within 3 ms.
pub const TYPING_WHILE_PULLING: SpeedBudget<ShareWithin> = on_linux(
    "The work for one keystroke while a pull is applied",
    "a letter typed every 50 ms with the frame after it, on the test host, while the sync engine pulls and applies \
     another device's library",
    within(95.0, 3.0),
);

/// 95 in 100 within 3 ms, not held.
pub const SAVING_WHILE_PULLING: SpeedBudget<ShareWithin> = SpeedBudget {
    not_held: Some(NotHeld {
        issue: 271,
        not_yet_row: "Part work within 64 rows in every case",
    }),
    ..on_linux(
        "Saving while a pull is applied",
        "the save that comes due after every 4 letters of that typing, from the host's tick that makes it to its \
         answer",
        within(95.0, 3.0),
    )
};

/// 95 in 100 within 10 ms.
pub const TAKING_IN_WHILE_PULLING: SpeedBudget<ShareWithin> = on_linux(
    "Taking in the sync engine's messages while a pull is applied",
    "each wake of that run that finds messages from the engine, taking them in and the frame after it",
    within(95.0, 10.0),
);

/// 99 in 100 within 2 ms.
pub const NOTE_LIST_SCROLLING: SpeedBudget<ShareWithin> = on_linux(
    "Scrolling the note list",
    "each turn of the wheel over the note list, one row at a time, and the frame after it, the app's part on the \
     test host",
    within(99.0, 2.0),
);

/// 95 in 100 within 12 ms.
pub const GOING_TO_A_NOTE: SpeedBudget<ShareWithin> = on_linux(
    "Going to a note from the note list",
    "a press and release on a row of the note list, with the read it waits for and the frame after it, the app's \
     part on the test host",
    within(95.0, 12.0),
);

/// 95 in 100 within 55 ms.
pub const SWITCHING_NOTEBOOKS: SpeedBudget<ShareWithin> = on_linux(
    "Switching notebooks",
    "a press on the other notebook in the notebook switcher's menu, with the save and the read it waits for and the \
     frame after it, the app's part on the test host",
    within(95.0, 55.0),
);

/// 95 in 100 within 25 ms: the slowest of three runs took 20.54 ms (`docs/speed-measurements.md`).
pub const CHANGING_A_LAYOUT_SETTING: SpeedBudget<ShareWithin> = on_linux(
    "Changing a setting the notes are laid out at",
    "each change of the font, the weight, the line height, the text width, a spacing or the first line indent in the \
     settings pane, with the frame that lays the notes out at it, the app's part on the test host",
    within(95.0, 25.0),
);

/// 95 in 100 within 8 ms: the slowest of three runs took 5.97 ms (`docs/speed-measurements.md`), and a phone's frame
/// lasts 16.7 ms.
pub const DRAGGING_OVER_THE_APPEARANCE_PREVIEW: SpeedBudget<ShareWithin> = on_linux(
    "Dragging a slider over the appearance preview",
    "each move of a finger that drags the line height in the settings pane of an iPhone, with the frame that lays out \
     the notes and the appearance preview at it, the app's part on the test host",
    within(95.0, 8.0),
);

/// 95 in 100 within 50 ms.
pub const SEARCHING: SpeedBudget<ShareWithin> = on_linux(
    "Searching",
    "each letter typed into the notes sidebar's search field, to the frame that shows the answer to its search, on \
     the test host",
    within(95.0, 50.0),
);

/// 99 in 100 within 2 ms.
pub const SIDEBARS: SpeedBudget<ShareWithin> = on_linux(
    "Opening and closing a sidebar",
    "each frame while a sidebar slides open or closed, the app's part on the test host",
    within(99.0, 2.0),
);

/// 99 in 100 within 0.05 ms.
pub const ANIMATION_FRAME: SpeedBudget<ShareWithin> = on_linux(
    "A frame with one animation running",
    "each frame while the kit's animation page moves its box on a spring, the app's part on the test host",
    within(99.0, 0.05),
);

/// 99 in 100 within 0.18 ms.
pub const UNCHANGED_FRAME: SpeedBudget<ShareWithin> = on_linux(
    "A frame in which nothing changed",
    "each frame drawn while nothing changes over the large generated library with both sidebars open, the app's part \
     on the test host",
    within(99.0, 0.18),
);

/// 1 frame more than `NSTextView`'s, for every scroll.
pub const MAC_SCROLLING_LATE_FRAMES: SpeedBudget<u64> = SpeedBudget {
    name: "mac-scrolling-late-frames-beyond-the-native-view",
    measures: "frames late after input in a scroll, beyond NSTextView's in the same run",
    held_on: MAC_APP,
    limit: 1,
    not_held: None,
};

/// 0 frames.
pub const MAC_SCROLLING_FRAMES_DRAWING_NO_BLOCKS: SpeedBudget<u64> = SpeedBudget {
    name: "mac-scrolling-frames-drawing-no-blocks",
    measures: "frames that drew no blocks, in any scroll of the large generated library",
    held_on: MAC_APP,
    limit: 0,
    not_held: None,
};

/// Within 1 point.
pub const MAC_SCROLLING_BOUNCE_DRAWN_WITHIN_POINTS: SpeedBudget<f64> = SpeedBudget {
    name: "mac-scrolling-bounce-drawn-within",
    measures: "how far in points a frame drew the notes from where the scroll view's place past an end put them",
    held_on: MAC_APP,
    limit: 1.0,
    not_held: None,
};

/// 95 in 100 within 9 ms.
pub const MAC_FRAME_DRAWING: SpeedBudget<ShareWithin> = SpeedBudget {
    name: "mac-frame-drawing",
    measures: "each frame's drawing, the main thread and the graphics card together, from the start of drawing it to \
               the graphics card finishing it, in a scroll of the notebook view, a scroll of the note list and \
               typing, each the app driving itself",
    held_on: MAC_APP,
    limit: within(95.0, 9.0),
    not_held: None,
};

/// At most 19 in 100.
pub const MAC_REFRESHES_WITHOUT_A_FRAME: SpeedBudget<ShareAtMost> = SpeedBudget {
    name: "mac-refreshes-without-a-frame",
    measures: "refreshes that wanted a frame and got none, of those that wanted one, in the same three",
    held_on: MAC_APP,
    limit: ShareAtMost {
        count: 19.0,
        out_of: 100.0,
    },
    not_held: None,
};

/// 1000 ms: the slowest of three runs' medians was 668.5 ms (`docs/speed-measurements.md`).
pub const MAC_COLD_OPEN_AFTER_INSTALL_MILLISECONDS: SpeedBudget<u32> = SpeedBudget {
    name: "mac-cold-open-after-install",
    measures: "the median of 5 first launches after an install, with the Metal shader caches emptied, from spawning \
               notebook-desktop to its first frame presented, in milliseconds",
    held_on: MAC_APP,
    limit: 1000,
    not_held: None,
};

/// 300 ms.
pub const MAC_COLD_OPEN_LATER_LAUNCH_MILLISECONDS: SpeedBudget<u32> = SpeedBudget {
    name: "mac-cold-open-later-launch",
    measures: "the median of 10 later launches, from spawning notebook-desktop to its first frame presented, in \
               milliseconds",
    held_on: MAC_APP,
    limit: 300,
    not_held: None,
};

/// 95 in 100 within 6 ms: the slowest of three runs in the simulator drew 95 in 100 within 4.364 ms
/// (`docs/speed-measurements.md`).
pub const SIMULATOR_FRAME_DRAWING: SpeedBudget<ShareWithin> = SpeedBudget {
    name: "simulator-frame-drawing",
    measures: "each frame's drawing, the main thread and the graphics card together, from the start of drawing it to \
               the graphics card finishing it, in the pans of the strip, scrolls of the notebook view and the note \
               list and typing of the measuring build driving itself",
    held_on: SIMULATOR,
    limit: within(95.0, 6.0),
    not_held: None,
};

/// At most 2 in 100: the slowest of three runs in the simulator had 33 of 2220 refreshes that wanted a frame get
/// none, 1.49 in 100 (`docs/speed-measurements.md`).
pub const SIMULATOR_REFRESHES_WITHOUT_A_FRAME: SpeedBudget<ShareAtMost> = SpeedBudget {
    name: "simulator-refreshes-without-a-frame",
    measures: "refreshes that wanted a frame and got none, of those that wanted one, in the same sections",
    held_on: SIMULATOR,
    limit: ShareAtMost {
        count: 2.0,
        out_of: 100.0,
    },
    not_held: None,
};
