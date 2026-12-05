/// What a host does so that the frames of a first use draw without a stutter while the graphics card compiles the
/// pipelines they need.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FirstUse {
    /// Whether the host warms its renderer up with the app's display lists after the first frame (`WarmUp`).
    pub warm_up: bool,
    /// Whether the pipelines the graphics card compiles are kept between launches in the app's cache folder.
    pub keep_pipelines: bool,
}

impl FirstUse {
    /// The arrangement the programs start with when none is asked for, on Linux, the Mac and the iPhone: the
    /// warm-up alone, the simplest that holds no stutter after an install on Linux in three runs, where kept
    /// pipelines add nothing to it (`docs/speed-measurements.md`).
    pub const KEPT_ARRANGEMENT: &str = "warm-up";

    /// The arrangement named `name`, for measuring each: `nothing`, `warm-up`, `kept-pipelines`, or `both`. Any
    /// other name is none.
    #[must_use]
    pub fn arrangement_named(name: &str) -> Option<Self> {
        let (warm_up, keep_pipelines) = match name {
            "nothing" => (false, false),
            "warm-up" => (true, false),
            "kept-pipelines" => (false, true),
            "both" => (true, true),
            _ => return None,
        };
        Some(Self {
            warm_up,
            keep_pipelines,
        })
    }
}
