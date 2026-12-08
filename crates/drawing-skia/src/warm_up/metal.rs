use drawing::{DisplayList, FrameRenderer};
use geometry::Scale;

use crate::{GraphicsCardRenderer, NotDrawn, TextureLike};

/// Draws `display_list` at `scale` onto one texture made as `like` says, whole, again cut by a clip on whole pixels,
/// again moved by a group and one item of each kind alone, and hands its commands to the graphics card, so that Metal compiles the pipelines
/// a frame onto such a texture needs, which depend on its pixel format and sample count.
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
    let drawn_whole_and_cut =
        super::drawn_whole_and_cut_by_a_scissor(display_list, like.size, scale);
    renderer.draw_frame(&drawn_whole_and_cut, scale, &mut texture)?;
    for alone in super::drawn_apart(display_list, scale) {
        renderer.draw_frame(&alone, scale, &mut texture)?;
    }
    Ok(())
}
