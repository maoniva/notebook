use drawing_skia::Image;
use geometry::Scale;
use host_contract::HeldRow;

use super::LayerDrawing;
use super::area_surfaces::{device_pixels_of, draw_onto};

impl LayerDrawing {
    /// What the app draws for `row` at `scale`, read back from the graphics card, since `UIKit` copies the view it
    /// lifts from its place and copies nothing of a layer the graphics card presents to.
    ///
    /// # Errors
    ///
    /// Why there is no picture, in words for a log.
    pub fn picture_of_held_row(&mut self, row: &HeldRow, scale: Scale) -> Result<Image, String> {
        let size = device_pixels_of(row.rect.size, scale);
        let mut texture =
            (self.renderer.off_screen_texture(size)).ok_or("the graphics card gave no texture")?;
        texture.keep_readable(true);
        draw_onto(&mut self.renderer, &row.display_list, scale, &mut texture)
            .map_err(|reason| format!("{reason:?}"))?;
        let drawn = texture.take_drawn_frame().ok_or("nothing was drawn")?;
        (self.renderer.read_back(&drawn)).ok_or_else(|| "it was not read back".to_owned())
    }
}
