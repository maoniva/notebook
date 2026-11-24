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
    /// Composes the kept textures at moving offsets for this many frames, drawing no display list.
    Compose {
        /// How many frames.
        frames: u32,
        /// Whether each frame waits for the graphics card to finish before it is presented.
        waits_for_graphics_card: bool,
    },
    /// Draws a kept frame again whole for this many frames, as the app draws every frame today.
    Redraw {
        /// How many frames.
        frames: u32,
        /// Whether each frame waits for the graphics card to finish before it is presented.
        waits_for_graphics_card: bool,
    },
    /// Holds this many full-screen textures in all, drawing each new one.
    HoldTextures(usize),
    /// Lets go of every texture held.
    DropTextures,
    /// Posts the sections recorded since the last post.
    PostSoFar,
}

const ROUNDS: usize = 2;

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
/// the notebook view and the note list, a full redraw, composing kept textures, memory with textures held, and
/// last the two again waiting for the graphics card, each posted as it ends, so that what is surest is recorded and
/// posted first.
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
        Step::Redraw {
            frames: 300,
            waits_for_graphics_card: false,
        },
        Step::PostSoFar,
        Step::DrawKeptTextures,
        Step::Compose {
            frames: 300,
            waits_for_graphics_card: false,
        },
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
        Step::Redraw {
            frames: 300,
            waits_for_graphics_card: true,
        },
        Step::PostSoFar,
        Step::Compose {
            frames: 300,
            waits_for_graphics_card: true,
        },
        Step::DropTextures,
        Step::Rest(0.5),
        Step::Footprint("at rest after the textures were let go"),
    ]);
    steps
}
