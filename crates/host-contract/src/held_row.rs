use drawing::DisplayList;
use geometry::Rect;

/// Which row of the app's a [`HeldRow`] is. Only the app reads what is in it; a host hands it back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct HeldRowId {
    /// The list the row is in.
    pub list: u64,
    /// The row in it.
    pub row: u64,
}

/// A row of a list for the platform to lift as a finger is held on it ([`App::held_row`](crate::App::held_row)).
#[derive(Clone, Debug, PartialEq)]
pub struct HeldRow {
    /// Which row it is.
    pub id: HeldRowId,
    /// Where it lies in the app area. Part of it may lie past the edge of its list or under something drawn over it.
    pub rect: Rect,
    /// The radius of the continuous corners it has once it is lifted.
    pub corner_radius: f32,
    /// What the app draws for it, over the paper it lies on, from its own top left corner: opaque, and whole.
    pub display_list: DisplayList,
}
