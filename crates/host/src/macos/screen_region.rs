/// The environment variable that names the region of the screens a window of the macOS host opens in.
///
/// It holds `x,y,width,height` ([`ScreenRegion::parse`]). A tool that leases a display sets it; with it unset, a
/// window opens where `AppKit` puts it.
pub const WINDOW_REGION_VARIABLE: &str = "NOTEBOOK_WINDOW_REGION";

/// A rectangle of the screens, in points, with the origin at the main display's top left corner and y running
/// downwards, as a tool that leases a display names it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenRegion {
    /// The left edge.
    pub x: f64,
    /// The top edge, below the main display's top.
    pub y: f64,
    /// The width.
    pub width: f64,
    /// The height.
    pub height: f64,
}

impl ScreenRegion {
    /// Reads `x,y,width,height`, four numbers with a width and a height above zero, or gives `None`.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let numbers: Vec<f64> = text
            .split(',')
            .map(|part| part.trim().parse::<f64>().ok())
            .collect::<Option<_>>()?;
        let [x, y, width, height] = numbers[..] else {
            return None;
        };
        (width > 0.0 && height > 0.0).then_some(Self {
            x,
            y,
            width,
            height,
        })
    }

    /// The frame `AppKit` takes for a window of `width` by `height` points placed at the region's top left corner and
    /// fitted into it, as `(x, y, width, height)` with `AppKit`'s origin at the main display's bottom left corner and y
    /// running upwards, for a main display `main_display_height` points tall.
    #[must_use]
    pub fn window_frame(
        &self,
        width: f64,
        height: f64,
        main_display_height: f64,
    ) -> (f64, f64, f64, f64) {
        let width = width.min(self.width);
        let height = height.min(self.height);
        let top = main_display_height - self.y;
        (self.x, top - height, width, height)
    }
}
