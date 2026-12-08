use drawing::{DisplayList, FrameRenderer};
use geometry::Scale;

use crate::{GraphicsCardRenderer, NotDrawn, TextureLike};

/// Draws each list a warm-up draws for `display_list` at `scale` (`lists_to_warm_up_with`) onto one texture made as
/// `like` says, and hands its commands to the graphics card, so that Metal compiles the pipelines a frame onto such a
/// texture needs, which depend on its pixel format and sample count.
///
/// # Errors
///
/// Returns [`NotDrawn`] when the device made no texture, or Skia did not draw onto it.
pub fn warm_up_like_texture(
    renderer: &mut GraphicsCardRenderer,
    display_list: &DisplayList,
    scale: Scale,
    like: TextureLike,
) -> Result<(), NotDrawn> {
    let mut texture = renderer
        .off_screen_texture_like(like)
        .ok_or(NotDrawn::TextureNotDrawable)?;
    for list in super::lists_to_warm_up_with(display_list, like.size, scale) {
        renderer.draw_frame(&list, scale, &mut texture)?;
    }
    Ok(())
}
