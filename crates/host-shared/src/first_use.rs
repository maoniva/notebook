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

impl FirstUse {
    /// The arrangement named `name`, for measuring each: `nothing`, `warm-up-frame` drawn with `fonts`,
    /// `kept-pipelines`, or `both`. Any other name is none.
    #[must_use]
    pub fn arrangement_named(name: &str, fonts: Vec<FontData>) -> Option<Self> {
        let (warm_up_frame, keep_pipelines) = match name {
            "nothing" => (false, false),
            "warm-up-frame" => (true, false),
            "kept-pipelines" => (false, true),
            "both" => (true, true),
            _ => return None,
        };
        Some(Self {
            warm_up_fonts: warm_up_frame.then_some(fonts),
            keep_pipelines,
        })
    }
}
