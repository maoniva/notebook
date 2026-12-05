use geometry::Scale;

use crate::DisplayList;

/// How many device pixels wide and tall a frame is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameSize {
    /// The width, in device pixels.
    pub width: u16,
    /// The height, in device pixels.
    pub height: u16,
}

/// Draws a display list onto a target: the one seam every renderer stands behind, so a host draws a frame the same
/// way whichever renderer it chose.
///
/// The renderers differ in their target and in what follows the drawing. One on the processor draws onto pixels in
/// memory, which the host then presents; one on the graphics card draws onto a surface of the graphics card and
/// presents it there. A renderer keeps what it prepares between frames, such as glyph outlines, for as long as it
/// lives.
pub trait FrameRenderer {
    /// What a frame is drawn onto. It knows its own size in device pixels.
    type Target;
    /// Why a frame was not drawn, which leaves the target showing the last frame drawn onto it.
    type NotDrawn;

    /// Draws `display_list` onto `target`, at `scale` device pixels to a pixel of the display list, replacing what
    /// the target showed. Whatever the display list leaves undrawn is clear.
    ///
    /// # Errors
    ///
    /// Returns [`Self::NotDrawn`] when the target could not take the frame.
    fn draw_frame(
        &mut self,
        display_list: &DisplayList,
        scale: Scale,
        target: &mut Self::Target,
    ) -> Result<(), Self::NotDrawn>;

    /// Warms up by drawing `display_list` off the screen, at `scale`, as it would be drawn onto `target`, so that
    /// what the renderer prepares for such a frame, such as the graphics card's pipelines, is ready before a frame
    /// onto `target` needs it. `target` shows nothing of it. The default does nothing, for a renderer that prepares
    /// nothing a frame would wait for.
    ///
    /// # Errors
    ///
    /// Returns [`Self::NotDrawn`] when the renderer could not draw it, which leaves the next frames to prepare what
    /// they need themselves.
    fn warm_up(
        &mut self,
        display_list: &DisplayList,
        scale: Scale,
        target: &Self::Target,
    ) -> Result<(), Self::NotDrawn> {
        let _ = (display_list, scale, target);
        Ok(())
    }
}
