/// What a host does so that the frames of a first use draw without a stutter while the graphics card compiles the
/// pipelines they need.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FirstUse {
    /// Whether the host warms its renderer up with the app's display lists after the first frame (`WarmUp`).
    pub warm_up: bool,
    /// Whether the pipelines the graphics card compiles are kept between launches in the app's cache folder.
    pub keep_pipelines: bool,
}

/// One of the arrangements for a first use that are measured against each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FirstUseArrangement {
    /// No warm-up and no kept pipelines.
    Nothing,
    /// A warm-up with the app's views after the first frame.
    WarmUp,
    /// The pipelines kept between launches.
    KeptPipelines,
    /// A warm-up and kept pipelines.
    Both,
}

impl FirstUseArrangement {
    /// Every arrangement.
    pub const ALL: [Self; 4] = [Self::Nothing, Self::WarmUp, Self::KeptPipelines, Self::Both];

    /// The arrangement the programs start with when none is asked for, on Linux, the Mac and the iPhone: the warm-up
    /// alone, the simplest that holds no stutter after an install on Linux in three runs, where kept pipelines add
    /// nothing to it (`docs/speed-measurements.md`).
    pub const KEPT: Self = Self::WarmUp;

    /// Its name, as `NOTEBOOK_FIRST_USE` gives it: `nothing`, `warm-up`, `kept-pipelines` or `both`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Nothing => "nothing",
            Self::WarmUp => "warm-up",
            Self::KeptPipelines => "kept-pipelines",
            Self::Both => "both",
        }
    }

    /// The arrangement named `name`, or none.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|arrangement| arrangement.name() == name)
    }
}

impl FirstUse {
    /// What `arrangement` does.
    #[must_use]
    pub const fn arranged(arrangement: FirstUseArrangement) -> Self {
        let (warm_up, keep_pipelines) = match arrangement {
            FirstUseArrangement::Nothing => (false, false),
            FirstUseArrangement::WarmUp => (true, false),
            FirstUseArrangement::KeptPipelines => (false, true),
            FirstUseArrangement::Both => (true, true),
        };
        Self {
            warm_up,
            keep_pipelines,
        }
    }
}
