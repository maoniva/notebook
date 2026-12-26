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

/// Which kept images a renderer lets go of when its host asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeptImagesToLetGo {
    /// Those no pixel of which the last frame showed, in any of its stretches, such as when the system warns that
    /// memory is short. The next frame, if it is like the last, draws none again.
    NotShownInTheLastFrame,
    /// Every one, such as when the app goes to the background on the iPhone.
    All,
}

/// What a renderer that composes frames from kept images did with them in the last frame it drew, over all the frame's
/// stretches, and what it holds now.
///
/// A frame drawn that did not reach the window is a frame of its own here: when it is drawn once more, the images it
/// drew count as only composed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KeptImageCounts {
    /// How many images the frame drew to show them, for the first time or again.
    pub drawn_again: usize,
    /// How many it drew ahead of a move, before they show.
    pub drawn_ahead: usize,
    /// How many it showed as an earlier frame drew them.
    pub only_composed: usize,
    /// How many bytes the pixels of every image kept now take, shown in the frame or not.
    pub bytes_kept: usize,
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

    /// Says that the next `stretches` display lists drawn are the stretches of one frame
    /// ([`DisplayList::split_at_slots`]), so that no image kept is let go of before the last of them is drawn, when it
    /// is known what the frame shows. Without it each display list drawn is a frame of its own.
    ///
    /// Said again before the last stretch is drawn, it gives up the unfinished frame and starts another, so a host that
    /// may leave a frame unfinished says it before every frame. A frame of 0 stretches is taken as one of 1.
    fn start_frame_in_stretches(&mut self, stretches: usize);

    /// Lets go of kept images, giving back the memory they take. The host calls it itself, between two frames, when
    /// its platform warns that memory is short, or when the app goes to the background on the iPhone. A later frame
    /// draws again what it shows and is no longer kept.
    fn let_go_of_kept_images(&mut self, which: KeptImagesToLetGo);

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
