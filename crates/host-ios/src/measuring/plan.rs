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

/// A test draw the pass that drives itself makes in place of the app's frames.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TestMode {
    /// A kept frame drawn again whole from its display lists by the renderer, as the app draws every frame today.
    Redraw,
    /// The kept textures composed at moving offsets by the renderer, as images of its scene.
    Compose,
    /// The kept textures composed at moving offsets by one render pass of our own, a textured rectangle each.
    PlainCompose,
    /// A kept frame drawn again whole by Skia's Ganesh engine on Metal, onto the same layer.
    SkiaRedraw,
    /// Three images Skia keeps on the graphics card, composed at moving offsets by Skia onto the same layer.
    SkiaCompose,
    /// Three layers of the platform's, each drawn once, then only moved: nothing is drawn or presented.
    PlatformLayers,
}

impl TestMode {
    /// What the mode measures, as its section's label begins and as the screen shows while it runs.
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::Redraw => "full redraw of the app area with nothing kept",
            Self::Compose => "composing 3 kept full-screen textures at moving offsets",
            Self::PlainCompose => {
                "plain pass of our own: composing 3 kept full-screen textures at moving offsets"
            }
            Self::SkiaRedraw => "Skia: full redraw of the app area with nothing kept",
            Self::SkiaCompose => "Skia: composing 3 kept full-screen images at moving offsets",
            Self::PlatformLayers => {
                "platform layers: 3 layers drawn once, then only moved by the system, whose graphics card time \
                 is not ours to read"
            }
        }
    }

    /// Whether the mode shows the three parts side by side, sliding, rather than one part at a time.
    #[must_use]
    pub const fn slides(self) -> bool {
        !matches!(self, Self::Redraw | Self::SkiaRedraw)
    }

    /// Whether the mode draws with Skia.
    #[must_use]
    pub const fn is_skia(self) -> bool {
        matches!(self, Self::SkiaRedraw | Self::SkiaCompose)
    }
}

/// How many frames a mode that shows one part at a time shows each part for, so that the screen is steady.
pub const FRAMES_OF_EACH_PART: u32 = 100;

/// The kept frame a redraw shows at its frame `frame`, of `kept` frames: each for [`FRAMES_OF_EACH_PART`] frames,
/// in turn.
#[must_use]
pub const fn kept_frame_shown(frame: u32, kept: usize) -> usize {
    if kept == 0 {
        return 0;
    }
    (frame / FRAMES_OF_EACH_PART) as usize % kept
}

/// How far right, in widths of the screen, the three parts lie `seconds` into a mode that slides them: from the
/// third part alone at -1, through the second at 0, to the first at 1, and back, at 0.8 of a width a second.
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
}

impl HandStep {
    /// The steps, in the order the person does them.
    pub const ALL: [Self; 4] = [
        Self::NotesSidebarPans,
        Self::InfoSidebarPans,
        Self::NotebookScroll,
        Self::NoteListScroll,
    ];

    /// The step's section label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::NotesSidebarPans => "by hand: the strip's pans to the notes sidebar and back",
            Self::InfoSidebarPans => "by hand: the strip's pans to the info sidebar and back",
            Self::NotebookScroll => "by hand: scrolling the notebook view",
            Self::NoteListScroll => "by hand: scrolling the note list",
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
    /// Keeps the frame on screen as `Part`'s, to draw into a texture and to draw again whole.
    KeepFrame(Part),
    /// Scrolls the notebook view down and back at this many points a second for 300 refreshes.
    ScrollNotebook(f64),
    /// Scrolls the note list down and back at this many points a second for 300 refreshes.
    ScrollNoteList(f64),
    /// Draws each kept frame once into a full-screen texture.
    DrawKeptTextures,
    /// Makes this many test draws of one mode, one at each refresh, in place of the app's frames.
    Draw {
        /// What is drawn.
        mode: TestMode,
        /// How many frames.
        frames: u32,
        /// Whether each frame waits for the graphics card to finish before it is presented.
        waits_for_graphics_card: bool,
    },
    /// Makes the three layers of the platform's and draws a kept frame onto each, once.
    DrawPlatformLayers,
    /// Lets go of the platform's layers.
    DropPlatformLayers,
    /// Makes Skia's context and has Skia keep an image of each kept frame.
    StartSkia,
    /// Lets go of Skia's context and images.
    EndSkia,
    /// Holds this many full-screen textures in all, drawing each new one.
    HoldTextures(usize),
    /// Lets go of every texture held.
    DropTextures,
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

/// Two pans that lift part of the way to the info sidebar and part of the way back, so that the strip has something
/// left to settle: a pan across 0.7 of the width carries the strip the whole 0.6 the info sidebar is wide, and leaves none.
fn short_info_pans() -> [Step; 2] {
    let pan = |to, from_fraction, to_fraction| Step::Pan {
        to,
        from_fraction,
        to_fraction,
        rates: LinkRates::Moving,
    };
    [
        pan(Part::InfoSidebar, 0.75, 0.35),
        pan(Part::NotebookView, 0.25, 0.65),
    ]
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

/// The steps of the pass that drives itself, in order: the strip's pan each way with each display link, scrolling
/// the notebook view and the note list, a full redraw, composing kept textures, memory with textures held, the
/// two again waiting for the graphics card, and then what the second round added: short pans to the info sidebar,
/// a plain pass of our own composing, the platform's layers, and Skia. Each is posted as it ends, so that what is
/// surest is recorded and posted first, and the first round's sections come in the first round's order.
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
    steps.extend([
        Step::ScrollNotebook(1500.0),
        Step::ScrollNotebook(300.0),
        Step::PostSoFar,
        pans(LinkRates::Moving)[0],
        Step::ScrollNoteList(1500.0),
        Step::ScrollNoteList(300.0),
        pans(LinkRates::Moving)[1],
        Step::PostSoFar,
        draw(TestMode::Redraw, false),
        Step::PostSoFar,
        Step::DrawKeptTextures,
        draw(TestMode::Compose, false),
        Step::PostSoFar,
        Step::Rest(0.5),
        Step::Footprint("with 3 full-screen textures held"),
        Step::HoldTextures(6),
        Step::Rest(0.5),
        Step::Footprint("with 6 full-screen textures held"),
        Step::HoldTextures(9),
        Step::Rest(0.5),
        Step::Footprint("with 9 full-screen textures held"),
        Step::HoldTextures(3),
        Step::Rest(0.5),
        Step::Footprint("with 3 full-screen textures held again"),
        Step::PostSoFar,
        draw(TestMode::Redraw, true),
        Step::PostSoFar,
        draw(TestMode::Compose, true),
        Step::PostSoFar,
    ]);
    steps.extend(short_info_pans());
    steps.extend([
        Step::PostSoFar,
        draw(TestMode::PlainCompose, false),
        draw(TestMode::PlainCompose, true),
        Step::PostSoFar,
        Step::Rest(1.0),
        Step::DrawPlatformLayers,
        draw(TestMode::PlatformLayers, false),
        Step::Footprint("with 3 textures and 3 platform layers held"),
        Step::DropPlatformLayers,
        Step::PostSoFar,
        Step::Rest(1.0),
        Step::StartSkia,
        Step::PostSoFar,
        Step::Rest(1.0),
        draw(TestMode::SkiaRedraw, false),
        Step::PostSoFar,
        draw(TestMode::SkiaCompose, false),
        Step::PostSoFar,
        draw(TestMode::SkiaRedraw, true),
        draw(TestMode::SkiaCompose, true),
        Step::Footprint("with 3 textures and 3 Skia images held"),
        Step::EndSkia,
        Step::PostSoFar,
        Step::DropTextures,
        Step::Rest(0.5),
        Step::Footprint("at rest after the textures were let go"),
    ]);
    steps
}
