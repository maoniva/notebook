use drawing::Layer;
use geometry::pixels_from_whole;
use skia_safe::{Canvas, IPoint, IRect, Rect};

use super::{Compositor, draw_piece};
use crate::frame_layers::bands::{BandsLie, PiecesInBands, whole_device_pixels_holding};
use crate::frame_layers::cut_layer::{CutLayer, PlacedItem};
use crate::frame_layers::memory::bytes_inside;
use crate::frame_layers::{
    FrameLayer, KeptImage, KeptImageName, KeptPieces, LARGEST_DISTANCE_FROM_WHOLE, PieceImage,
};

const SHORTEST_MOVE: f32 = LARGEST_DISTANCE_FROM_WHOLE;

impl Compositor<'_> {
    pub(super) fn pieces_in_bands(
        &mut self,
        lie: BandsLie,
        covered: geometry::Rect,
        cut: &CutLayer<'_>,
    ) -> PiecesInBands {
        let ink = self.ink_of_pieces(cut);
        PiecesInBands::new(
            lie,
            self.frame_layers.band_length,
            self.scale,
            self.covered_in_device_pixels(covered),
            ink,
        )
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
            bands.cover(self.covered_in_device_pixels(layer.covered), ink);
        }
        kept
    }

    pub(super) fn compose_bands(
        &mut self,
        layer_piece: KeptImageName,
        bands: &mut PiecesInBands,
        items: &[PlacedItem<'_>],
    ) {
        let piece = layer_piece.piece;
        let Some(shown) = self.shown_in_layer() else {
            return;
        };
        bands.show_part(piece, shown);
        let mut numbers = bands.bands_in(piece, shown);
        for number in &numbers {
            if bands.must_be_drawn(piece, *number, shown) {
                self.ready_new_band(bands, layer_piece, *number, items);
            } else {
                self.ready_kept_band(bands, layer_piece, *number);
            }
        }
        numbers.retain(|number| {
            !matches!(bands.image(piece, *number), Some(PieceImage::DrawsNothing))
        });
        if numbers.is_empty() {
            return;
        }
        let not_kept: Vec<KeptImageName> = (numbers.iter())
            .filter(|number| {
                bands
                    .image(piece, **number)
                    .and_then(PieceImage::kept)
                    .is_none()
            })
            .map(|number| layer_piece.in_band(*number))
            .collect();
        if not_kept.len() == numbers.len() {
            self.frame_layers.drawn_straight_through.push(layer_piece);
            draw_piece(self.canvas, self.kept_for_drawing, items);
            return;
        }
        self.frame_layers.drawn_straight_through.extend(not_kept);
        if self.is_sampled()
            && numbers.len() > 1
            && self.compose_bands_joined(bands, piece, &numbers, items)
        {
            return;
        }
        for number in numbers {
            match bands.image(piece, number).and_then(PieceImage::kept) {
                Some(image) => self.compose_kept(image, u8::MAX),
                None => {
                    self.draw_straight_through_inside(bands.image_bounds(piece, number), items);
                }
            }
        }
    }

    fn ready_new_band(
        &mut self,
        bands: &mut PiecesInBands,
        layer_piece: KeptImageName,
        number: i32,
        items: &[PlacedItem<'_>],
    ) {
        let piece = layer_piece.piece;
        let bytes = bytes_inside(bands.image_bounds(piece, number));
        if !self.frame_layers.bytes.takes_in_to_show(bytes) {
            self.let_go_of_band(bands, layer_piece, number);
            return;
        }
        self.draw_band(bands, piece, number, items);
        if let Some(PieceImage::Kept(image)) = bands.image_mut(piece, number) {
            self.frame_layers.mark_shown(image);
        }
    }

    fn ready_kept_band(
        &mut self,
        bands: &mut PiecesInBands,
        layer_piece: KeptImageName,
        number: i32,
    ) {
        let Some(PieceImage::Kept(image)) = bands.image_mut(layer_piece.piece, number) else {
            return;
        };
        if self.frame_layers.takes_in_to_show_kept(image) {
            self.frame_layers.mark_shown(image);
            return;
        }
        self.let_go_of_band(bands, layer_piece, number);
    }

    fn let_go_of_band(
        &mut self,
        bands: &mut PiecesInBands,
        layer_piece: KeptImageName,
        number: i32,
    ) {
        if bands.let_go(layer_piece.piece, number) {
            self.frame_layers.let_go.push(layer_piece.in_band(number));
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
        let moved = bands.move_frame_to(lie.start_of(frame));
        if moved.abs() < SHORTEST_MOVE {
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
        let nearest = bands.nearest_to_draw(ahead, towards_the_end);
        self.hold_bands_ahead(bands, ahead, towards_the_end, nearest.map(|(_, band)| band));
        if let Some((piece, band)) = nearest
            && self.frame_layers.drawn_ahead.is_none()
            && self.has_room_ahead(bands.image_bounds(piece, band))
        {
            self.draw_band(bands, piece, band, &items[piece]);
            self.frame_layers.counts_of_frame.drawn_ahead += 1;
            self.frame_layers.drawn_ahead = Some(KeptImageName {
                layer_key,
                piece,
                band: Some(band),
            });
        }
    }

    fn hold_bands_ahead(
        &mut self,
        bands: &mut PiecesInBands,
        ahead: IRect,
        towards_the_end: bool,
        until: Option<i32>,
    ) {
        let frame = self.frame_layers.frame;
        for held in bands.held_ahead(ahead, towards_the_end, until) {
            if !held.was_shown_in(frame) {
                held.last_wanted_in_frame = frame;
                self.frame_layers.bytes.hold_ahead(held.bytes);
            }
        }
    }

    fn has_room_ahead(&self, bounds: Option<IRect>) -> bool {
        (self.frame_layers.bytes).has_room_ahead(bytes_inside(bounds))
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
        if let Some(replaced) = bands.image(piece, number).and_then(PieceImage::kept) {
            self.frame_layers.forget_replaced_image(replaced);
        }
        bands.put(piece, number, image);
    }

    fn compose_bands_joined(
        &mut self,
        bands: &PiecesInBands,
        piece: usize,
        numbers: &[i32],
        items: &[PlacedItem<'_>],
    ) -> bool {
        let bounds = (numbers.iter())
            .filter_map(|number| {
                (bands.image(piece, *number).and_then(PieceImage::kept))
                    .map(KeptImage::bounds)
                    .or_else(|| bands.image_bounds(piece, *number))
            })
            .reduce(|bounds, band| IRect::join(&bounds, &band));
        let Some(bounds) = bounds else {
            return true;
        };
        let Some(mut surface) = self.clear_surface(bounds) else {
            return false;
        };
        for number in numbers {
            match bands.image(piece, *number).and_then(PieceImage::kept) {
                Some(band) => {
                    let place = (pixels_from_whole(band.left), pixels_from_whole(band.top));
                    surface.canvas().draw_image(&band.image, place, None);
                }
                None => {
                    self.draw_band_onto(
                        surface.canvas(),
                        bands.image_bounds(piece, *number),
                        items,
                    );
                }
            }
        }
        let corner = IPoint::new(bounds.left, bounds.top);
        self.compose_image(&surface.image_snapshot(), corner, u8::MAX);
        true
    }

    fn draw_band_onto(
        &mut self,
        device_pixels_of_the_layer: &Canvas,
        bounds: Option<IRect>,
        items: &[PlacedItem<'_>],
    ) {
        let Some(bounds) = bounds else {
            return;
        };
        let canvas = device_pixels_of_the_layer;
        canvas.save();
        canvas.clip_rect(Rect::from(bounds), None, Some(false));
        canvas.scale((self.scale.0, self.scale.0));
        draw_piece(canvas, self.kept_for_drawing, items);
        canvas.restore();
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

    fn covered_in_device_pixels(&self, covered: geometry::Rect) -> Rect {
        let scale = self.scale.0;
        Rect::from_xywh(
            covered.origin.x * scale,
            covered.origin.y * scale,
            covered.size.width * scale,
            covered.size.height * scale,
        )
    }

    pub(super) fn shown_in_layer(&self) -> Option<IRect> {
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
