use geometry::Size;

/// Where the window is on the desktop, which the host reports and the app keeps to open it there again.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowPlace {
    /// The size of the window's inside, in pixels, as the app area's size. While maximised, the size it had before,
    /// which it takes again when it is no longer maximised.
    pub size: Size,
    /// Where the top left corner of the window's frame is, in the platform's screen coordinates, or `None` where a
    /// program cannot learn or choose where its window is. While maximised, the position it had before.
    pub position: Option<ScreenPosition>,
    /// Whether the window is maximised.
    pub maximised: bool,
}

/// A point of the screen, in the platform's own screen coordinates, which only the host reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ScreenPosition {
    /// How far right of the platform's origin.
    pub x: i32,
    /// How far below the platform's origin.
    pub y: i32,
}
