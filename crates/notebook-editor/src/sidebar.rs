/// One of the two sidebars beside the notebook view.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sidebar {
    /// The notes sidebar, on the left.
    Notes,
    /// The info sidebar, on the right.
    Info,
}
