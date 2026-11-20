use geometry::{Size, pixels_from_f64};
use host_contract::{ScreenPosition, WindowPlace};

/// Where `AppKit` has a window, in points.
///
/// That is its frame, with `AppKit`'s origin at the main display's bottom left corner and y running upwards, the size
/// of its inside, whether it is zoomed, and how tall the main display is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AppKitWindowFrame {
    /// The frame's bottom left corner and size, as `(x, y, width, height)`.
    pub frame: (f64, f64, f64, f64),
    /// The width and height of the window's inside, its content view.
    pub inside: (f64, f64),
    /// Whether the window is zoomed, `AppKit`'s maximised.
    pub zoomed: bool,
    /// The height of the main display, from which `AppKit`'s y is counted.
    pub main_display_height: f64,
}

/// The window's place as the contract says it, from where `AppKit` has it.
///
/// The position is the frame's top left corner in points, with the origin at the main display's top left corner
/// and y running downwards, as `NOTEBOOK_WINDOW_REGION` counts. While the window is zoomed, the size and position are
/// those of `before_zoomed`, the place it had before, which it takes again when it is no longer zoomed.
#[must_use]
pub fn window_place(window: AppKitWindowFrame, before_zoomed: Option<WindowPlace>) -> WindowPlace {
    if window.zoomed
        && let Some(before) = before_zoomed
    {
        return WindowPlace {
            maximised: true,
            ..before
        };
    }
    let (x, y, _, height) = window.frame;
    let top = window.main_display_height - (y + height);
    WindowPlace {
        size: Size::new(
            pixels_from_f64(window.inside.0),
            pixels_from_f64(window.inside.1),
        ),
        position: Some(ScreenPosition {
            x: whole_points(x),
            y: whole_points(top),
        }),
        maximised: window.zoomed,
    }
}

/// Where `AppKit` puts the frame's top left corner for a window placed at `position`, with its origin at the main
/// display's bottom left corner and y running upwards, as `setFrameTopLeftPoint:` takes it.
#[must_use]
pub fn frame_top_left(position: ScreenPosition, main_display_height: f64) -> (f64, f64) {
    (
        f64::from(position.x),
        main_display_height - f64::from(position.y),
    )
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "a place on the screens is well within an i32's range once rounded"
)]
const fn whole_points(value: f64) -> i32 {
    value.round_ties_even() as i32
}
