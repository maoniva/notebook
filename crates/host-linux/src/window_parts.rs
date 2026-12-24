use drawing::FrameSize;
use geometry::{Size, device_pixels_covering};
use host_contract::{Appearance, Frame, PointerShape, WindowPlace};
use winit::cursor::CursorIcon;
use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use winit::window::{Theme, Window, WindowAttributes};

use super::window_host::{SurfaceSize, WindowChange};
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
        PointerShape::ResizeSideways => CursorIcon::EwResize,
    }
}

/// Makes `changes` to `window` at once, as one resize.
///
/// Each least size is set, and the window is enlarged to the last one when it is under it after the growths; each
/// growth widens it, moving it left by as much as it grows on the left, in the same turn of the event loop.
pub fn change_window(window: &dyn Window, changes: &[WindowChange]) {
    if changes.is_empty() {
        return;
    }
    let scale = window.scale_factor();
    let surface = window.surface_size();
    let mut width = f64::from(surface.width) / scale;
    let mut height = f64::from(surface.height) / scale;
    let mut moved_left = 0.0;
    let mut least = None;
    for change in changes {
        match *change {
            WindowChange::LeastSize(size) => {
                window.set_min_surface_size(Some(
                    LogicalSize::new(f64::from(size.width), f64::from(size.height)).into(),
                ));
                least = Some(size);
            }
            WindowChange::Appearance(appearance) => window.set_theme(Some(theme_of(appearance))),
            WindowChange::Grow { left, right } => {
                width += f64::from(left + right);
                moved_left += f64::from(left);
            }
        }
    }
    if let Some(least) = least {
        width = width.max(f64::from(least.width));
        height = height.max(f64::from(least.height));
    }
    let wanted = PhysicalSize::new((width * scale).round(), (height * scale).round());
    if wanted.width > f64::from(surface.width) || wanted.height > f64::from(surface.height) {
        let _resized_at_once = window.request_surface_size(wanted.into());
    }
    if moved_left > 0.0
        && let Ok(position) = window.outer_position()
    {
        let x = f64::from(position.x) - (moved_left * scale).round();
        window.set_outer_position(PhysicalPosition::new(x, f64::from(position.y)).into());
    }
}

const fn theme_of(appearance: Appearance) -> Theme {
    match appearance {
        Appearance::Light => Theme::Light,
        Appearance::Dark => Theme::Dark,
    }
}
