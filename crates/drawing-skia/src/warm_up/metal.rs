use drawing::{DisplayList, FrameRenderer};
use geometry::Scale;

use crate::{GraphicsCardRenderer, MetalTexture, NotDrawn};

/// Draws `display_list` at `scale`, whole, again cut by a clip on whole pixels and one item of each kind alone, onto a texture made as `like` is, in its pixel format, size and sample count,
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
    let drawn_whole_and_cut =
        super::drawn_whole_and_cut_by_a_scissor(display_list, like.size(), scale);
    renderer.draw_frame(&drawn_whole_and_cut, scale, &mut texture)?;
    for alone in super::one_of_each_kind_alone(display_list, scale) {
        renderer.draw_frame(&alone, scale, &mut texture)?;
    }
    Ok(())
}
