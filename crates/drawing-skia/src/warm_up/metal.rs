use drawing::{DisplayList, FrameRenderer};
use geometry::Scale;

use crate::{GraphicsCardRenderer, MetalTexture, NotDrawn};

/// Draws `display_list` at `scale` onto a texture made as `like` is, in its pixel format, size and sample count,
/// which every texture Skia draws onto shares on Metal, and hands its commands to the graphics card, so that Metal
/// compiles the pipelines a frame onto such a texture needs.
///
/// # Errors
///
/// Returns [`NotDrawn`] when the device made no texture, or Skia did not draw onto it.
pub fn warm_up_like_texture(
    renderer: &mut GraphicsCardRenderer,
    display_list: &DisplayList,
    scale: Scale,
    like: &MetalTexture,
) -> Result<(), NotDrawn> {
    let mut texture = renderer
        .off_screen_texture(like.size())
        .ok_or(NotDrawn::TextureNotDrawable)?;
    renderer.draw_frame(display_list, scale, &mut texture)
}
