use drawing::FontData;

/// What a host does so that the frames of a first use draw without a stutter while the graphics card compiles the
/// pipelines they need.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FirstUse {
    /// When given, the host draws a warm-up frame off the screen before its first frame, with a glyph run of each of
    /// these fonts, the ones the app draws text with.
    pub warm_up_fonts: Option<Vec<FontData>>,
    /// Whether the pipelines the graphics card compiles are kept between launches in the app's cache folder.
    pub keep_pipelines: bool,
}

/// One of the arrangements for a first use that are measured against each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FirstUseArrangement {
    /// No warm-up frame and no kept pipelines.
    Nothing,
    /// A warm-up frame drawn before the first frame.
    WarmUpFrame,
    /// The pipelines kept between launches.
    KeptPipelines,
    /// A warm-up frame and kept pipelines.
    Both,
}

impl FirstUseArrangement {
    /// Every arrangement.
    pub const ALL: [Self; 4] = [
        Self::Nothing,
        Self::WarmUpFrame,
        Self::KeptPipelines,
        Self::Both,
    ];

    /// The arrangement the programs start with when none is asked for, on Linux, the Mac and the iPhone: nothing,
    /// since neither a warm-up frame nor kept pipelines beat it by more than the spread between runs on Linux
    /// (`docs/speed-measurements.md`).
    pub const KEPT: Self = Self::Nothing;

    /// Its name, as `NOTEBOOK_FIRST_USE` gives it: `nothing`, `warm-up-frame`, `kept-pipelines` or `both`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Nothing => "nothing",
            Self::WarmUpFrame => "warm-up-frame",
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
    /// The name of [`FirstUseArrangement::KEPT`].
    pub const KEPT_ARRANGEMENT: &str = FirstUseArrangement::KEPT.name();

    /// What `arrangement` does, with a warm-up frame drawn with `fonts`.
    #[must_use]
    pub fn arranged(arrangement: FirstUseArrangement, fonts: Vec<FontData>) -> Self {
        match arrangement {
            FirstUseArrangement::Nothing => Self::default(),
            FirstUseArrangement::WarmUpFrame => Self {
                warm_up_fonts: Some(fonts),
                keep_pipelines: false,
            },
            FirstUseArrangement::KeptPipelines => Self {
                warm_up_fonts: None,
                keep_pipelines: true,
            },
            FirstUseArrangement::Both => Self {
                warm_up_fonts: Some(fonts),
                keep_pipelines: true,
            },
        }
    }

    /// The arrangement named `name`, for measuring each, with a warm-up frame drawn with `fonts`. Any other name is
    /// none.
    #[must_use]
    pub fn arrangement_named(name: &str, fonts: Vec<FontData>) -> Option<Self> {
        FirstUseArrangement::named(name).map(|arrangement| Self::arranged(arrangement, fonts))
    }
}
