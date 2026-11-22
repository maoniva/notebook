use drawing_vello::ProcessorRenderer;
use geometry::{Point, Rect, Scale, Size};
use host_contract::SelectionCover;

/// How much of the selection a host draws over the frame shows at each device pixel under a selection cover.
///
/// That is what the cover leaves clear there: everything where the cover draws nothing, and nothing under its opaque
/// parts. It is the cover drawn whole and at its whole size, so that a host lays it out once and scales and fades it
/// with the toolbar it belongs to.
#[derive(Clone, Debug, PartialEq)]
pub struct SelectionCoverMask {
    /// The rectangle of the app area the mask covers: the cover's own, grown out to whole device pixels.
    pub rect: Rect,
    /// How many device pixels wide the mask is.
    pub width: u16,
    /// How many device pixels tall the mask is.
    pub height: u16,
    /// For each device pixel, row by row from the top, how much of the selection shows there: from 0 for none of it
    /// to 255 for all of it.
    pub shown: Vec<u8>,
}

impl SelectionCoverMask {
    /// The mask under `cover` at `scale` device pixels per pixel, drawn with `renderer` on the processor.
    #[must_use]
    pub fn of(cover: &SelectionCover, scale: Scale, renderer: &mut ProcessorRenderer) -> Self {
        let device = |length: f32| length * scale.0;
        let left = device(cover.rect.origin.x).floor();
        let top = device(cover.rect.origin.y).floor();
        let right = device(cover.rect.origin.x + cover.rect.size.width).ceil();
        let bottom = device(cover.rect.origin.y + cover.rect.size.height).ceil();
        let rect = Rect::new(
            Point::new(left / scale.0, top / scale.0),
            Size::new((right - left) / scale.0, (bottom - top) / scale.0),
        );
        let image = renderer.draw_part(&cover.items, rect, scale);
        let shown = image
            .premultiplied_rgba()
            .as_chunks::<4>()
            .0
            .iter()
            .map(|[_, _, _, alpha]| u8::MAX - alpha)
            .collect();
        let (width, height) = (image.width(), image.height());
        Self {
            rect,
            width,
            height,
            shown,
        }
    }
}
