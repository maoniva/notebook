use drawing::Layer;
use geometry::pixels_from_whole;
use skia_safe::{IPoint, IRect, Rect};

use super::{Compositor, draw_piece};
use crate::frame_layers::bands::{BandsLie, PiecesInBands, whole_device_pixels_holding};
use crate::frame_layers::cut_layer::{CutLayer, PlacedItem};
use crate::frame_layers::{
    FrameLayer, KeptImageName, KeptPieces, LARGEST_DISTANCE_FROM_WHOLE, PieceImage,
};

impl Compositor<'_> {
    pub(super) fn pieces_in_bands(
        &mut self,
        lie: BandsLie,
        covered: geometry::Rect,
        cut: &CutLayer<'_>,
    ) -> PiecesInBands {
        let ink = self.ink_of_pieces(cut);
        PiecesInBands::new(lie, self.scale, self.covered_pixels(covered), ink)
    }

    pub(super) fn covering_now(
        &mut self,
        mut kept: FrameLayer,
        layer: &Layer,
        cut: &CutLayer<'_>,
    ) -> FrameLayer {
        if kept.covered == layer.covered {
            return kept;
        }
        kept.covered = layer.covered;
        if let KeptPieces::Bands(bands) = &mut kept.pieces {
            let ink = self.ink_of_pieces(cut);
            bands.cover(self.covered_pixels(layer.covered), ink);
        }
        kept
    }

    pub(super) fn compose_bands(
        &mut self,
        bands: &mut PiecesInBands,
        piece: usize,
        items: &[PlacedItem<'_>],
    ) {
        let Some(shown) = self.shown_in_layer() else {
            return;
        };
        let numbers = bands.bands_in(piece, shown);
        for number in &numbers {
            if bands.lacks(piece, *number, shown) {
                self.draw_band(bands, piece, *number, items);
            }
        }
        if self.is_sampled()
            && numbers.len() > 1
            && self.compose_bands_joined(bands, piece, &numbers)
        {
            return;
        }
        for number in numbers {
            match bands.image_mut(piece, number) {
                Some(PieceImage::Kept(image)) => self.show(image, u8::MAX),
                Some(PieceImage::NotKept) => {
                    self.draw_straight_through_inside(bands.image_bounds(piece, number), items);
                }
                Some(PieceImage::DrawsNothing) | None => {}
            }
        }
    }

    pub(super) fn draw_a_band_ahead(
        &mut self,
        layer_key: u64,
        bands: &mut PiecesInBands,
        items: &[Vec<PlacedItem<'_>>],
    ) {
        let lie = bands.lie();
        let Some(frame) = self.in_layer(Rect::from_isize(self.frame_size)) else {
            return;
        };
        let start = lie.start_of(frame);
        let moved = (bands.frame_start_in_layer()).map_or(0.0, |last| start - last);
        bands.set_frame_start_in_layer(Some(start));
        if moved.abs() < LARGEST_DISTANCE_FROM_WHOLE || self.frame_layers.drawn_ahead.is_some() {
            return;
        }
        let Some(shown) = self.shown_in_layer() else {
            return;
        };
        let frame_length = lie.range_of(whole_device_pixels_holding(frame)).len();
        let frame_length = i32::try_from(frame_length).unwrap_or(i32::MAX);
        let shown_range = lie.range_of(shown);
        let towards_the_end = moved > 0.0;
        let ahead = if towards_the_end {
            shown_range.end..shown_range.end.saturating_add(frame_length)
        } else {
            shown_range.start.saturating_sub(frame_length)..shown_range.start
        };
        let ahead = lie.part(&ahead, shown);
        if let Some((piece, band)) = bands.nearest_lacking(ahead, towards_the_end) {
            self.draw_band(bands, piece, band, &items[piece]);
            self.frame_layers.drawn_ahead = Some(KeptImageName {
                layer_key,
                piece,
                band: Some(band),
            });
        }
    }

    fn draw_band(
        &mut self,
        bands: &mut PiecesInBands,
        piece: usize,
        number: i32,
        items: &[PlacedItem<'_>],
    ) {
        let image = (bands.image_bounds(piece, number))
            .map_or(PieceImage::DrawsNothing, |bounds| {
                self.image_of(items, bounds)
            });
        bands.put(piece, number, image);
    }

    fn compose_bands_joined(
        &mut self,
        bands: &mut PiecesInBands,
        piece: usize,
        numbers: &[i32],
    ) -> bool {
        let images = || (numbers.iter()).filter_map(|number| bands.image(piece, *number));
        if images().any(|image| matches!(image, PieceImage::NotKept)) {
            return false;
        }
        let bounds = images()
            .filter_map(PieceImage::kept)
            .map(|kept| IRect::from_pt_size((kept.left, kept.top), kept.image.dimensions()))
            .reduce(|bounds, band| IRect::join(&bounds, &band));
        let Some(bounds) = bounds else {
            return true;
        };
        let Some(mut surface) = self.clear_surface(bounds) else {
            return false;
        };
        for number in numbers {
            if let Some(PieceImage::Kept(band)) = bands.image_mut(piece, *number) {
                band.last_shown = Some(self.frame_layers.next_shown());
                let place = (pixels_from_whole(band.left), pixels_from_whole(band.top));
                surface.canvas().draw_image(&band.image, place, None);
            }
        }
        let corner = IPoint::new(bounds.left, bounds.top);
        self.compose_image(&surface.image_snapshot(), corner, u8::MAX);
        true
    }

    fn draw_straight_through_inside(&mut self, bounds: Option<IRect>, items: &[PlacedItem<'_>]) {
        let Some(bounds) = bounds else {
            return;
        };
        let to_layer = self.scale.0.recip();
        let (in_layer, _) =
            skia_safe::Matrix::scale((to_layer, to_layer)).map_rect(Rect::from(bounds));
        self.canvas.save();
        self.canvas.clip_rect(in_layer, None, Some(false));
        draw_piece(self.canvas, self.kept_for_drawing, items);
        self.canvas.restore();
    }

    fn ink_of_pieces(&mut self, cut: &CutLayer<'_>) -> Vec<Option<IRect>> {
        (cut.pieces.iter())
            .map(|items| self.ink_bounds(items))
            .collect()
    }

    fn covered_pixels(&self, covered: geometry::Rect) -> IRect {
        let scale = self.scale.0;
        whole_device_pixels_holding(Rect::from_xywh(
            covered.origin.x * scale,
            covered.origin.y * scale,
            covered.size.width * scale,
            covered.size.height * scale,
        ))
    }

    fn shown_in_layer(&self) -> Option<IRect> {
        let clip = self.canvas.device_clip_bounds()?;
        let shown = whole_device_pixels_holding(self.in_layer(Rect::from(clip))?);
        Some(if self.is_sampled() {
            shown.with_outset((1, 1))
        } else {
            shown
        })
    }

    fn is_sampled(&self) -> bool {
        !self.on_whole_device_pixels(&self.canvas.local_to_device_as_3x3())
    }

    fn in_layer(&self, on_device: Rect) -> Option<Rect> {
        let mut to_layer = self.canvas.local_to_device_as_3x3().invert()?;
        to_layer.post_scale((self.scale.0, self.scale.0), None);
        Some(to_layer.map_rect(on_device).0)
    }
}
