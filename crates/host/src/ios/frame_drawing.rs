use std::time::Instant;

use drawing_vello::GraphicsCardRenderer;
use host_contract::{App, Frame, HostTime};
use objc2::rc::Retained;
use objc2_core_foundation::CGRect;
use objc2_quartz_core::CATransaction;
use objc2_ui_kit::UIView;

use crate::apple::{LayerDrawing, ScrollerHost};
use crate::frame_log::FrameLog;

/// The app's frames drawn on the graphics card onto a `CAMetalLayer` that lies over the drawing view, presented with
/// the commit that also moves the scroll view.
///
/// A frame is drawn only while the scene can be seen. One the app asks for while it cannot, or one the graphics card
/// gives no drawable for, is owed, and drawn at the next layout pass once the scene can be seen again.
pub struct FrameDrawing {
    drawing_view: Retained<UIView>,
    layer_drawing: Option<LayerDrawing>,
    last_presented: Option<Frame>,
    frame_owed: bool,
    visible: bool,
}

impl FrameDrawing {
    /// Draws into `drawing_view`, which has no layer of the graphics card's until [`Self::use_renderer`].
    pub const fn new(drawing_view: Retained<UIView>) -> Self {
        Self {
            drawing_view,
            layer_drawing: None,
            last_presented: None,
            frame_owed: true,
            visible: true,
        }
    }

    /// Draws with `renderer` from now on, onto a layer added over the drawing view, and writes why not to the frame
    /// log, or to standard error without one, when the graphics card cannot draw onto it. The drawing view then
    /// shows its background, the paper's colour, and nothing else.
    pub fn use_renderer(&mut self, renderer: GraphicsCardRenderer, frame_log: Option<&FrameLog>) {
        if let Some(frame_log) = frame_log {
            let times = renderer.preparation_times();
            frame_log.happening(
                "graphics card ready",
                &format!(
                    "device_ms={:.3} shaders_ms={:.3}",
                    times.device.as_secs_f64() * 1000.0,
                    times.shaders.as_secs_f64() * 1000.0
                ),
            );
        }
        match LayerDrawing::new(renderer) {
            Ok(layer_drawing) => {
                self.drawing_view.layer().addSublayer(layer_drawing.layer());
                self.layer_drawing = Some(layer_drawing);
                self.frame_owed = true;
            }
            Err(unavailable) => note_unavailable(&unavailable.to_string(), frame_log),
        }
    }

    /// Sets whether the scene can be seen. A frame is owed from the moment it can again, since what the layer
    /// shows was drawn before it went.
    pub fn set_visible(&mut self, visible: bool) {
        if visible && !self.visible {
            self.frame_owed = true;
            self.last_presented = None;
        }
        self.visible = visible;
    }

    /// Whether frames are held back, because the scene cannot be seen or the graphics card is not ready: a layout
    /// pass asked for only to draw would draw nothing.
    pub const fn holds_frames_back(&self) -> bool {
        !self.visible || self.layer_drawing.is_none()
    }

    /// Draws and presents the app's frame if the app asked for one or one is owed, the scene can be seen and the
    /// graphics card is ready, keeping the layer's frame equal to the drawing view's bounds. A frame equal to the last one presented
    /// is not drawn again.
    pub fn draw_if_wanted<A: App>(
        &mut self,
        host: &mut ScrollerHost<A>,
        frame_log: Option<&mut FrameLog>,
        now: HostTime,
    ) {
        let wanted = host.wants_frame() || self.frame_owed;
        if !wanted {
            return;
        }
        if self.holds_frames_back() {
            self.frame_owed = true;
            return;
        }
        let bounds = self.drawing_view.bounds();
        self.frame_owed = !self.draw(host, bounds, frame_log, now);
    }

    fn draw<A: App>(
        &mut self,
        host: &mut ScrollerHost<A>,
        bounds: CGRect,
        frame_log: Option<&mut FrameLog>,
        now: HostTime,
    ) -> bool {
        let Some(layer_drawing) = self.layer_drawing.as_mut() else {
            return false;
        };
        let frame_started = Instant::now();
        let frame = host.frame(now);
        if self.last_presented.as_ref() == Some(&frame) {
            if let Some(frame_log) = frame_log {
                frame_log.happening("frame already presented", "");
            }
            return true;
        }
        let frame_drawn = Instant::now();
        fit_layer(layer_drawing, bounds);
        let presented = layer_drawing.draw(&frame, host.frame_size());
        let image_drawn = Instant::now();
        if let Some(frame_log) = frame_log {
            match &presented {
                Ok(()) => frame_log.frame_presented(frame_started, frame_drawn, image_drawn),
                Err(not_presented) => {
                    frame_log.happening("frame not presented", &not_presented.reason());
                }
            }
        }
        let was_presented = presented.is_ok();
        self.last_presented = was_presented.then_some(frame);
        was_presented
    }
}

fn fit_layer(layer_drawing: &LayerDrawing, bounds: CGRect) {
    let layer = layer_drawing.layer();
    if layer.frame() == bounds {
        return;
    }
    CATransaction::begin();
    CATransaction::setDisableActions(true);
    layer.setFrame(bounds);
    CATransaction::commit();
}

/// Writes to the frame log, or to standard error without one, that the graphics card cannot draw.
pub fn note_unavailable(reason: &str, frame_log: Option<&FrameLog>) {
    match frame_log {
        Some(frame_log) => frame_log.happening("graphics card unavailable", reason),
        None => eprintln!("notebook-ios: {reason}"),
    }
}
