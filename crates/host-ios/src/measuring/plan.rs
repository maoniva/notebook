/// The refreshes a display link of the measuring pass asks the screen for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkRates {
    /// What a display link gets when it asks for nothing.
    Plain,
    /// [`MOVING_REFRESH_RATES`](crate::MOVING_REFRESH_RATES): 80 to 120 refreshes a second.
    Moving,
}

impl LinkRates {
    /// The rates in words, for a section's label.
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::Plain => "a display link that asks for no rate",
            Self::Moving => "a display link that asks for 80 to 120",
        }
    }
}

/// A part of the app that fills the phone's screen at one rest of the strip of sidebars.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// The notes sidebar, left of the notebook view.
    NotesSidebar,
    /// The notebook view.
    NotebookView,
    /// The info sidebar, right of the notebook view.
    InfoSidebar,
}

impl Part {
    /// The part's name.
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::NotesSidebar => "the notes sidebar",
            Self::NotebookView => "the notebook view",
            Self::InfoSidebar => "the info sidebar",
        }
    }
}

/// A test draw the pass that drives itself makes with Skia in place of the app's frames.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TestMode {
    /// A kept frame drawn again whole from its display list, as the app draws every frame.
    Redraw,
    /// An image Skia keeps on the graphics card of each kept frame, the three composed at moving offsets.
    Compose,
}

impl TestMode {
    /// What the mode measures, as its section's label begins and as the screen shows while it runs.
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::Redraw => "Skia: full redraw of the app area with nothing kept",
            Self::Compose => "Skia: composing 3 kept full-screen images at moving offsets",
        }
    }

    /// Whether the mode shows the three parts side by side, sliding, rather than one part at a time.
    #[must_use]
    pub const fn slides(self) -> bool {
        matches!(self, Self::Compose)
    }
}

/// How many frames a mode that shows one part at a time shows each part for, so that the screen is steady.
pub const FRAMES_OF_EACH_PART: u32 = 100;

/// The kept frame a redraw shows at its frame `frame`, of `kept` frames: each for [`FRAMES_OF_EACH_PART`] frames,
/// in turn.
#[must_use]
pub fn kept_frame_shown(frame: u32, kept: usize) -> usize {
    if kept == 0 {
        return 0;
    }
    usize::try_from(frame / FRAMES_OF_EACH_PART).unwrap_or(0) % kept
}

/// How far right, in widths of the screen, the three parts lie `seconds` into a mode that slides them.
///
/// They go from the third part alone at -1, through the second at 0, to the first at 1, and back, at 0.8 of a width
/// a second.
#[must_use]
pub fn sliding_shift(seconds: f64) -> f64 {
    const WIDTHS_A_SECOND: f64 = 0.8;
    let along = (WIDTHS_A_SECOND * seconds.max(0.0)) % 4.0;
    if along <= 2.0 {
        along - 1.0
    } else {
        3.0 - along
    }
}

/// Where a point that moves `travelled` back and forth over `reach` is.
#[must_use]
pub fn back_and_forth(travelled: f64, reach: f64) -> f64 {
    if reach <= 0.0 {
        return 0.0;
    }
    let along = travelled % (2.0 * reach);
    if along <= reach {
        along
    } else {
        2.0f64.mul_add(reach, -along)
    }
}

/// One key the typing section presses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TypedKey {
    /// A letter, inserted as the platform's keyboard inserts it.
    Letter(char),
    /// The key that deletes the character before the caret.
    DeleteBackward,
}

/// The keys that type `line` and then delete it again, so that the library is left as it was.
#[must_use]
pub fn typed_keys(line: &str) -> Vec<TypedKey> {
    let letters: Vec<TypedKey> = line.chars().map(TypedKey::Letter).collect();
    let deletes = std::iter::repeat_n(TypedKey::DeleteBackward, letters.len());
    letters.iter().copied().chain(deletes).collect()
}

/// The line the typing section types.
pub const TYPED_LINE: &str = "the quick brown fox jumps over the lazy dog and types on ";

/// One step of the pass by hand, which the person does and then presses Next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandStep {
    /// Swiping the notes sidebar open and closed.
    NotesSidebarPans,
    /// Swiping the info sidebar open and closed.
    InfoSidebarPans,
    /// Scrolling the notebook view.
    NotebookScroll,
    /// Scrolling the note list, with the notes sidebar open.
    NoteListScroll,
    /// Typing in a note.
    Typing,
}

impl HandStep {
    /// The steps, in the order the person does them.
    pub const ALL: [Self; 5] = [
        Self::NotesSidebarPans,
        Self::InfoSidebarPans,
        Self::NotebookScroll,
        Self::NoteListScroll,
        Self::Typing,
    ];

    /// The step's section label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::NotesSidebarPans => "by hand: the strip's pans to the notes sidebar and back",
            Self::InfoSidebarPans => "by hand: the strip's pans to the info sidebar and back",
            Self::NotebookScroll => "by hand: scrolling the notebook view",
            Self::NoteListScroll => "by hand: scrolling the note list",
            Self::Typing => "by hand: typing",
        }
    }

    /// What the screen asks the person to do.
    #[must_use]
    pub const fn asks(self) -> &'static str {
        match self {
            Self::NotesSidebarPans => "Swipe the notes sidebar open and closed ten times.",
            Self::InfoSidebarPans => "Swipe the info sidebar open and closed ten times.",
            Self::NotebookScroll => "Scroll the notebook up and down for ten seconds.",
            Self::NoteListScroll => {
                "Open the notes sidebar and scroll the note list for ten seconds."
            }
            Self::Typing => "Tap into a note and type a line, then delete it.",
        }
    }
}

/// One step of the pass that drives itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    /// Does nothing for this many seconds.
    Rest(f64),
    /// Records the process's footprint under this label.
    Footprint(&'static str),
    /// A finger pans the strip across the screen from one fraction of its width to another, lifts, and the strip
    /// settles on `to`. It records one section for the pan and one for the settling.
    Pan {
        /// The part the strip settles on.
        to: Part,
        /// Where the finger goes down, as a fraction of the app area's width.
        from_fraction: f64,
        /// Where it lifts.
        to_fraction: f64,
        /// The display link that feeds the finger's moves.
        rates: LinkRates,
    },
    /// Keeps the frame on screen as `Part`'s, for the test draws.
    KeepFrame(Part),
    /// Scrolls the notebook view down and back at this many points a second for 300 refreshes.
    ScrollNotebook(f64),
    /// Scrolls the note list down and back at this many points a second for 300 refreshes.
    ScrollNoteList(f64),
    /// Places the caret in the middle of the notebook view and types this line, a key every 4 refreshes, then
    /// deletes it.
    Type(&'static str),
    /// Has Skia keep an image on the graphics card of each kept frame.
    KeepImages,
    /// Makes this many test draws of one mode, one at each refresh, in place of the app's frames.
    Draw {
        /// What is drawn.
        mode: TestMode,
        /// How many frames.
        frames: u32,
        /// Whether each frame waits for the graphics card to finish before the next.
        waits_for_graphics_card: bool,
    },
    /// Lets go of the images Skia keeps.
    DropImages,
    /// Posts the sections recorded since the last post.
    PostSoFar,
}

const ROUNDS: usize = 2;

const fn draw(mode: TestMode, waits_for_graphics_card: bool) -> Step {
    Step::Draw {
        mode,
        frames: 300,
        waits_for_graphics_card,
    }
}

fn pans(rates: LinkRates) -> [Step; 4] {
    let pan = |to, from_fraction, to_fraction| Step::Pan {
        to,
        from_fraction,
        to_fraction,
        rates,
    };
    [
        pan(Part::NotesSidebar, 0.15, 0.85),
        pan(Part::NotebookView, 0.85, 0.15),
        pan(Part::InfoSidebar, 0.85, 0.15),
        pan(Part::NotebookView, 0.15, 0.85),
    ]
}

/// The steps of the pass that drives itself, in order.
///
/// They are the strip's pan each way with each display link, scrolling the notebook view and the note list, typing,
/// and then Skia's test draws: a full redraw of each kept frame and composing kept images, each without and with a
/// wait for the graphics card. Each is posted as it ends, so that the app's own sections are posted before any test
/// draw.
#[must_use]
pub fn self_driving_steps() -> Vec<Step> {
    let mut steps = vec![Step::Rest(1.5), Step::Footprint("at rest")];
    for rates in [LinkRates::Plain, LinkRates::Moving] {
        for round in 0..ROUNDS {
            let [to_notes, back_from_notes, to_info, back_from_info] = pans(rates);
            let first = rates == LinkRates::Plain && round == 0;
            steps.push(to_notes);
            if first {
                steps.push(Step::KeepFrame(Part::NotesSidebar));
            }
            steps.push(back_from_notes);
            if first {
                steps.push(Step::KeepFrame(Part::NotebookView));
            }
            steps.push(to_info);
            if first {
                steps.push(Step::KeepFrame(Part::InfoSidebar));
            }
            steps.push(back_from_info);
        }
        steps.push(Step::PostSoFar);
    }
    let [to_notes, back_from_notes, _, _] = pans(LinkRates::Moving);
    steps.extend([
        Step::ScrollNotebook(1500.0),
        Step::ScrollNotebook(300.0),
        Step::PostSoFar,
        to_notes,
        Step::ScrollNoteList(1500.0),
        Step::ScrollNoteList(300.0),
        back_from_notes,
        Step::PostSoFar,
        Step::Type(TYPED_LINE),
        Step::Rest(0.5),
        Step::PostSoFar,
        Step::Rest(1.0),
        Step::KeepImages,
        Step::Footprint("with 3 Skia images held"),
        Step::PostSoFar,
        draw(TestMode::Redraw, false),
        draw(TestMode::Compose, false),
        Step::PostSoFar,
        draw(TestMode::Redraw, true),
        draw(TestMode::Compose, true),
        Step::PostSoFar,
        Step::DropImages,
        Step::Rest(0.5),
        Step::Footprint("at rest after the images were let go"),
    ]);
    steps
}
