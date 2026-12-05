#![deny(dead_code)]

use std::fmt::Write as _;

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

/// A limit a budget holds a measurement to, which decides whether the measurement is within it.
pub trait BudgetLimit {
    /// What a measurement gives the limit to decide on.
    type Measured;
    /// Whether the measurement is within the limit.
    fn holds(&self, measured: Self::Measured) -> bool;
    /// The limit, as a report writes it.
    fn words(&self) -> String;
}

/// At most so many milliseconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Milliseconds(pub f64);

impl BudgetLimit for Milliseconds {
    type Measured = f64;
    fn holds(&self, measured: f64) -> bool {
        measured <= self.0
    }
    fn words(&self) -> String {
        format!("{} ms", self.0)
    }
}

/// At most so many pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pixels(pub u32);

impl BudgetLimit for Pixels {
    type Measured = f64;
    fn holds(&self, measured: f64) -> bool {
        measured <= f64::from(self.0)
    }
    fn words(&self) -> String {
        format!("{} pixels", self.0)
    }
}

/// At most so many frames.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frames(pub usize);

impl BudgetLimit for Frames {
    type Measured = usize;
    fn holds(&self, measured: usize) -> bool {
        measured <= self.0
    }
    fn words(&self) -> String {
        format!("{} frames", self.0)
    }
}

/// At least `count` in `out_of` within `milliseconds`. It is given the time at that rank, or none when nothing was
/// measured or a measurement does not count.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShareWithin {
    /// How many.
    pub count: f64,
    /// Out of how many.
    pub out_of: f64,
    /// The time they are within.
    pub milliseconds: f64,
}

impl ShareWithin {
    /// The share as a fraction.
    pub fn fraction(&self) -> f64 {
        self.count / self.out_of
    }
}

impl BudgetLimit for ShareWithin {
    type Measured = Option<f64>;
    fn holds(&self, measured: Option<f64>) -> bool {
        measured.is_some_and(|at_rank| at_rank <= self.milliseconds)
    }
    fn words(&self) -> String {
        format!(
            "{} in {} within {} ms",
            self.count, self.out_of, self.milliseconds
        )
    }
}

impl std::fmt::Display for ShareWithin {
    /// As a script reads it: `<count>/<out of>/<milliseconds>`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}/{}/{}", self.count, self.out_of, self.milliseconds)
    }
}

/// At most `count` in `out_of`. It is given the share, as a fraction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShareAtMost {
    /// How many.
    pub count: f64,
    /// Out of how many.
    pub out_of: f64,
}

impl std::fmt::Display for ShareAtMost {
    /// As a script reads it: `<count>/<out of>`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}/{}", self.count, self.out_of)
    }
}

/// At most `count` frames in `out_of` over `milliseconds`. It is given the share of frames over, as a fraction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SlowFrameShare {
    /// How many.
    pub count: f64,
    /// Out of how many.
    pub out_of: f64,
    /// The time a slow frame is over.
    pub milliseconds: f64,
}

impl BudgetLimit for SlowFrameShare {
    type Measured = f64;
    fn holds(&self, measured: f64) -> bool {
        measured <= self.count / self.out_of
    }
    fn words(&self) -> String {
        format!("{} in {}", self.count, self.out_of)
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
/// one, and a budget nothing reads does not build. The Mac's and the simulator's budgets for a scroll and for a frame are the exception:
/// their measurement is outside `xtask`, which prints them by name for `tools/compare-scrolling-mac.sh` and
/// `tools/speed-mac.sh`, and `tools/measuring-simulator.sh`, and the script driver checks those names only when it runs (`docs/not-yet.md`). `docs/architecture.md`, "Speed budgets", says how a budget is set,
/// and `docs/speed-measurements.md` holds the runs each was set from.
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

/// 99 in 100 within 36 ms, each key in one frame with its glyph and its caret.
pub const KEY_TO_FRAME: SpeedBudget<ShareWithin> = SpeedBudget {
    held_on: LINUX_AND_MAC_APP,
    ..on_linux(
        "A key press to its frame",
        "from the key arriving to its frame presented, and how many frames it took",
        within(99.0, 36.0),
    )
};

/// At most 12 frames in 100 over 16.7 ms.
pub const SCROLLING_SLOW_FRAMES: SpeedBudget<SlowFrameShare> = on_linux(
    "Scrolling fast through 200 notes",
    "frames of a fast wheel from the end of the large generated library to its start whose app part, drawing and \
     presenting take over the time",
    SlowFrameShare {
        count: 12.0,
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

/// 350 ms.
pub const COLD_OPEN_AFTER_INSTALL_MILLISECONDS: SpeedBudget<Milliseconds> = on_linux(
    "Cold open on Linux, the first launch after an install",
    "the median of 5, with the program's cache folder and the driver's shader cache emptied, from process start to the first \
     presented frame",
    Milliseconds(350.0),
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

/// 33.3 ms, two refreshes of the virtual monitor's 60 Hz. Not held: the notes sidebar's first opening after an
/// install takes 34 to 47 ms.
pub const FIRST_USE_SLOWEST_FRAME_MILLISECONDS: SpeedBudget<Milliseconds> = SpeedBudget {
    not_held: Some(NotHeld {
        issue: 497,
        not_yet_row: "No stutter on the notes sidebar's first opening after an install on Linux",
    }),
    ..on_linux(
        "No stutter on a first use on Linux",
        "the slowest frame after the first of 5 first launches after an install, each opening, scrolling with the \
         wheel, typing and opening each sidebar, with the program's cache folder and the driver's shader cache \
         emptied",
        Milliseconds(33.3),
    )
};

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

/// 95 in 100 within 50 ms.
pub const SWITCHING_NOTEBOOKS: SpeedBudget<ShareWithin> = on_linux(
    "Switching notebooks",
    "a press on the other notebook in the notebook switcher's menu, with the save and the read it waits for and the \
     frame after it, the app's part on the test host",
    within(95.0, 50.0),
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

/// 95 in 100 within 8.3 ms.
pub const MAC_FRAME_DRAWING: SpeedBudget<ShareWithin> = SpeedBudget {
    name: "mac-frame-drawing",
    measures: "each frame's drawing, the main thread and the graphics card together, from the start of drawing it to \
               the graphics card finishing it, in a scroll of the notebook view, a scroll of the note list and \
               typing, each the app driving itself",
    held_on: MAC_APP,
    limit: within(95.0, 8.3),
    not_held: None,
};

/// At most 1 in 100.
pub const MAC_REFRESHES_WITHOUT_A_FRAME: SpeedBudget<ShareAtMost> = SpeedBudget {
    name: "mac-refreshes-without-a-frame",
    measures: "refreshes that wanted a frame and got none, of those that wanted one, in the same three",
    held_on: MAC_APP,
    limit: ShareAtMost {
        count: 1.0,
        out_of: 100.0,
    },
    not_held: None,
};

/// 95 in 100 within 8.3 ms.
pub const SIMULATOR_FRAME_DRAWING: SpeedBudget<ShareWithin> = SpeedBudget {
    name: "simulator-frame-drawing",
    measures: "each frame's drawing, the main thread and the graphics card together, from the start of drawing it to \
               the graphics card finishing it, in the pans of the strip, scrolls of the notebook view and the note \
               list and typing of the measuring build driving itself",
    held_on: SIMULATOR,
    limit: within(95.0, 8.3),
    not_held: None,
};

/// At most 1 in 100.
pub const SIMULATOR_REFRESHES_WITHOUT_A_FRAME: SpeedBudget<ShareAtMost> = SpeedBudget {
    name: "simulator-refreshes-without-a-frame",
    measures: "refreshes that wanted a frame and got none, of those that wanted one, in the same sections",
    held_on: SIMULATOR,
    limit: ShareAtMost {
        count: 1.0,
        out_of: 100.0,
    },
    not_held: None,
};

struct PrintedBudget {
    name: &'static str,
    measures: &'static str,
    held_on: &'static [Machine],
    limit: String,
}

impl PrintedBudget {
    fn of<Limit: ToString>(budget: &SpeedBudget<Limit>) -> Self {
        Self {
            name: budget.name,
            measures: budget.measures,
            held_on: budget.held_on,
            limit: budget.limit.to_string(),
        }
    }
}

fn printed_budgets() -> [PrintedBudget; 7] {
    [
        PrintedBudget::of(&MAC_SCROLLING_LATE_FRAMES),
        PrintedBudget::of(&MAC_SCROLLING_FRAMES_DRAWING_NO_BLOCKS),
        PrintedBudget::of(&MAC_SCROLLING_BOUNCE_DRAWN_WITHIN_POINTS),
        PrintedBudget::of(&MAC_FRAME_DRAWING),
        PrintedBudget::of(&MAC_REFRESHES_WITHOUT_A_FRAME),
        PrintedBudget::of(&SIMULATOR_FRAME_DRAWING),
        PrintedBudget::of(&SIMULATOR_REFRESHES_WITHOUT_A_FRAME),
    ]
}

/// The budget named with its limit, `<name>=<limit>`, as `cargo xtask speed-budget <name>` prints it for a script
/// to hand to the program that measures.
pub fn printed_budget(name: &str) -> Option<String> {
    printed_budgets()
        .into_iter()
        .find(|budget| budget.name == name)
        .map(|budget| format!("{}={}", budget.name, budget.limit))
}

/// The usage of `cargo xtask speed-budget`, with each budget it prints.
pub fn usage() -> String {
    let mut usage = "usage: cargo xtask speed-budget <budget>\n\nbudgets:\n".to_owned();
    for budget in printed_budgets() {
        let machines: Vec<&str> = budget
            .held_on
            .iter()
            .map(|machine| machine.words())
            .collect();
        writeln!(
            usage,
            "  {}: {}, held on {}; {}",
            budget.name,
            budget.limit,
            machines.join(" and "),
            budget.measures
        )
        .unwrap_or_default();
    }
    usage
}
