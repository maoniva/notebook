use drawing::{DisplayList, FrameRenderer, FrameSize};
use geometry::Scale;
use skia_safe::gpu::gl::{FramebufferInfo, Interface};
use skia_safe::gpu::{DirectContext, SurfaceOrigin, backend_render_targets, direct_contexts, surfaces};
use skia_safe::{Color, ColorType, Surface};

use crate::display_list_drawing::{KeptForDrawing, draw_display_list};

const RGBA8: u32 = 0x8058;

/// PROTOTYPE: draws with Ganesh onto the canvas of the page's current WebGL context.
#[derive(Debug)]
pub struct WebGlRenderer {
    surface: Option<(FrameSize, Surface)>,
    kept_for_drawing: KeptForDrawing,
    context: DirectContext,
}

impl WebGlRenderer {
    /// A renderer on the page's current WebGL context.
    ///
    /// # Errors
    ///
    /// Says what Skia refused.
    pub fn new() -> Result<Self, String> {
        let interface = Interface::new_native().ok_or("Skia found no WebGL")?;
        let context =
            direct_contexts::make_gl(interface, None).ok_or("Skia refused the WebGL context")?;
        Ok(Self { surface: None, kept_for_drawing: KeptForDrawing::default(), context })
    }
}

impl FrameRenderer for WebGlRenderer {
    type Target = FrameSize;
    type NotDrawn = String;

    fn draw_frame(&mut self, display_list: &DisplayList, scale: Scale, size: &mut FrameSize) -> Result<(), String> {
        if self.surface.as_ref().is_none_or(|(made_for, _)| made_for != size) {
            let target = backend_render_targets::make_gl(
                (i32::from(size.width), i32::from(size.height)),
                0,
                8,
                FramebufferInfo { fboid: 0, format: RGBA8, ..FramebufferInfo::default() },
            );
            let surface = surfaces::wrap_backend_render_target(
                &mut self.context, &target, SurfaceOrigin::BottomLeft, ColorType::RGBA8888, None, None,
            )
            .ok_or("Skia made no surface on the canvas")?;
            self.surface = Some((*size, surface));
        }
        let Some((_, surface)) = &mut self.surface else { return Err("no surface".to_owned()) };
        let canvas = surface.canvas();
        canvas.clear(Color::WHITE);
        draw_display_list(canvas, &mut self.kept_for_drawing, display_list, scale);
        self.context.flush_and_submit();
        Ok(())
    }
}
