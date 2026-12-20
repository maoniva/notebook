/// Which way a change of the text size steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextSizeChange {
    /// To the next larger size.
    Larger,
    /// To the next smaller size.
    Smaller,
    /// Back to the default, clearing the value that set it.
    Default,
}
