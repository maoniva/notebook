use drawing::Layer;
use geometry::pixels_from_whole;
use skia_safe::{IPoint, IRect, Rect};

use super::{Compositor, draw_piece};
use crate::frame_layers::bands::{BandedPiece, BandsLie, whole_device_pixels_holding};
use crate::frame_layers::cut_layer::{CutLayer, PlacedItem};
use crate::frame_layers::{FrameLayer, KeptAs, KeptImageName, LayerPiece, PieceImage};

const SHORTEST_MOVE: f32 = 1.0 / 256.0;

impl Compositor<'_> {
    pub(super) fn piece_in_bands(
        &mut self,
        lie: BandsLie,
        covered: geometry::Rect,
        items: &[PlacedItem<'_>],
    ) -> BandedPiece {
        let ink = self.ink_bounds(items);
        BandedPiece::new(lie, self.scale, self.covered_pixels(covered), ink)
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
        for (piece, items) in kept.pieces.iter_mut().zip(&cut.pieces) {
            if let LayerPiece::Bands(piece) = piece {
                let ink = self.ink_bounds(items);
                piece.cover(self.covered_pixels(layer.covered), ink);
            }
        }
        kept
    }

    pub(super) fn compose_bands(&mut self, piece: &mut BandedPiece, items: &[PlacedItem<'_>]) {
        let Some(shown) = self.shown_in_layer() else {
            return;
        };
        let numbers = piece.bands_in(shown);
        for number in &numbers {
            if piece.lacks(*number, shown) {
                let image = self.band_image(piece, *number, items);
                piece.put(*number, image);
            }
        }
        let sampled = !self.on_whole_device_pixels(&self.canvas.local_to_device_as_3x3());
        if sampled && numbers.len() > 1 && self.compose_bands_joined(piece, &numbers) {
            return;
        }
        for number in numbers {
            match piece.image_mut(number) {
                Some(PieceImage::Kept(image)) => self.show(image, u8::MAX),
                Some(PieceImage::NotKept) => self.draw_band_straight_through(piece, number, items),
                Some(PieceImage::DrawsNothing) | None => {}
            }
        }
    }

    pub(super) fn draw_a_band_ahead(
        &mut self,
        layer_key: u64,
        frame_layer: &mut FrameLayer,
        items: &[Vec<PlacedItem<'_>>],
    ) {
        let KeptAs::Bands { lie, frame_start } = &mut frame_layer.kept_as else {
            return;
        };
        let lie = *lie;
        let Some(frame) = self.in_layer(Rect::from_isize(self.frame_size)) else {
            return;
        };
        let start = match lie {
            BandsLie::OneBelowAnother => frame.top,
            BandsLie::SideBySide => frame.left,
        };
        let moved = frame_start.replace(start).map_or(0.0, |last| start - last);
        if moved.abs() < SHORTEST_MOVE || self.frame_layers.drawn_ahead.is_some() {
            return;
        }
        let Some(shown) = self.shown_in_layer() else {
            return;
        };
        let screen = lie.length_of(whole_device_pixels_holding(frame)).len();
        let screen = i32::try_from(screen).unwrap_or(i32::MAX);
        let shown_length = lie.length_of(shown);
        let towards_the_end = moved > 0.0;
        let ahead = if towards_the_end {
            shown_length.end..shown_length.end.saturating_add(screen)
        } else {
            shown_length.start.saturating_sub(screen)..shown_length.start
        };
        let ahead = lie.part(&ahead, shown);
        let Some((piece, band)) = nearest_band_lacking(&frame_layer.pieces, ahead, towards_the_end)
        else {
            return;
        };
        if let LayerPiece::Bands(banded) = &mut frame_layer.pieces[piece] {
            let image = self.band_image(banded, band, &items[piece]);
            banded.put_ahead(band, image);
            self.frame_layers.drawn_ahead = Some(KeptImageName {
                layer_key,
                piece,
                band: Some(band),
            });
        }
    }

    fn band_image(
        &mut self,
        piece: &BandedPiece,
        number: i32,
        items: &[PlacedItem<'_>],
    ) -> PieceImage {
        piece
            .image_bounds(number)
            .map_or(PieceImage::DrawsNothing, |bounds| {
                self.image_of(items, bounds)
            })
    }

    fn compose_bands_joined(&mut self, piece: &mut BandedPiece, numbers: &[i32]) -> bool {
        let not_kept = (numbers.iter())
            .any(|number| matches!(piece.image_mut(*number), Some(PieceImage::NotKept)));
        let bounds = (numbers.iter())
            .filter_map(|number| piece.image_bounds(*number))
            .reduce(|bounds, band| IRect::join(&bounds, &band));
        let joined = bounds.filter(|_| !not_kept);
        let Some((bounds, mut surface)) =
            joined.and_then(|bounds| Some((bounds, self.clear_surface(bounds)?)))
        else {
            return false;
        };
        for number in numbers {
            if let Some(PieceImage::Kept(band)) = piece.image_mut(*number) {
                band.last_shown = Some(self.frame_layers.next_shown());
                let place = (pixels_from_whole(band.left), pixels_from_whole(band.top));
                surface.canvas().draw_image(&band.image, place, None);
            }
        }
        let corner = IPoint::new(bounds.left, bounds.top);
        self.compose_image(&surface.image_snapshot(), corner, u8::MAX);
        true
    }

    fn draw_band_straight_through(
        &mut self,
        piece: &BandedPiece,
        number: i32,
        items: &[PlacedItem<'_>],
    ) {
        let Some(bounds) = piece.image_bounds(number) else {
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
        let sampled = !self.on_whole_device_pixels(&self.canvas.local_to_device_as_3x3());
        Some(if sampled {
            shown.with_outset((1, 1))
        } else {
            shown
        })
    }

    fn in_layer(&self, on_device: Rect) -> Option<Rect> {
        let mut to_layer = self.canvas.local_to_device_as_3x3().invert()?;
        to_layer.post_scale((self.scale.0, self.scale.0), None);
        Some(to_layer.map_rect(on_device).0)
    }
}

fn nearest_band_lacking(
    pieces: &[LayerPiece],
    ahead: IRect,
    towards_the_end: bool,
) -> Option<(usize, i32)> {
    let lacking = pieces.iter().enumerate().flat_map(|(number, piece)| {
        let bands = match piece {
            LayerPiece::Bands(banded) => bands_lacking(banded, ahead),
            LayerPiece::Whole(_) => Vec::new(),
        };
        bands.into_iter().map(move |band| (number, band))
    });
    lacking.min_by_key(|(_, band)| if towards_the_end { *band } else { -*band })
}

fn bands_lacking(banded: &BandedPiece, ahead: IRect) -> Vec<i32> {
    let Some(ahead) = IRect::intersect(&ahead, &banded.covered()) else {
        return Vec::new();
    };
    let mut bands = banded.bands_in(ahead);
    bands.retain(|band| banded.lacks(*band, ahead));
    bands
}
