use drawing::FrameSize;
use geometry::{Size, device_pixels_covering};
use host_contract::{Frame, PointerShape, WindowPlace};
use winit::cursor::CursorIcon;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::window::{Window, WindowAttributes};

use super::window_host::SurfaceSize;
use host_shared::FrameLog;

/// The attributes a window of the host opens with: `attributes` at `place`, or at `default_size` where the app
/// names no place.
#[must_use]
pub fn window_attributes(
    attributes: WindowAttributes,
    default_size: Size,
    place: Option<WindowPlace>,
) -> WindowAttributes {
    let size = place.map_or(default_size, |place| place.size);
    let attributes = attributes
        .with_surface_size(LogicalSize::new(
            f64::from(size.width),
            f64::from(size.height),
        ))
        .with_maximized(place.is_some_and(|place| place.maximised));
    match place.and_then(|place| place.position) {
        Some(position) => attributes.with_position(PhysicalPosition::new(position.x, position.y)),
        None => attributes,
    }
}

/// Writes to `frame_log` the sizes of `frame`, of what was `presented` and of `window`.
pub fn log_frame_sizes(
    frame_log: &FrameLog,
    frame: &Frame,
    presented: FrameSize,
    window: &dyn Window,
) {
    let device_scale = frame.scale.0;
    let drawn_for = (
        device_pixels_covering(frame.size.width, device_scale),
        device_pixels_covering(frame.size.height, device_scale),
    );
    let window_size = window.surface_size();
    frame_log.frame_sizes(
        drawn_for,
        (u32::from(presented.width), u32::from(presented.height)),
        (window_size.width, window_size.height),
    );
}

/// The size of `window`'s drawing surface, with its scale.
pub fn surface_size(window: &dyn Window) -> SurfaceSize {
    let size = window.surface_size();
    SurfaceSize {
        width: size.width,
        height: size.height,
        scale_factor: window.scale_factor(),
    }
}

/// The cursor winit shows for the contract's pointer `shape`.
#[must_use]
pub const fn cursor_icon(shape: PointerShape) -> CursorIcon {
    match shape {
        PointerShape::Arrow => CursorIcon::Default,
        PointerShape::Text => CursorIcon::Text,
        PointerShape::Hand => CursorIcon::Pointer,
        PointerShape::Grab => CursorIcon::Grab,
        PointerShape::Grabbing => CursorIcon::Grabbing,
    }
}
