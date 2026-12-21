/// Which way a change of the text size steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextSizeChange {
    /// One pixel larger.
    Larger,
    /// One pixel smaller.
    Smaller,
    /// Back to the default, clearing the value that set it.
    Default,
}
