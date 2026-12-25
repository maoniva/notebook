mod drawing_bands;

use drawing::{DisplayList, Group, Layer};
use geometry::{Scale, pixels_from_whole};
use skia_safe::{
    AlphaType, Canvas, Color, FilterMode, IPoint, IRect, ISize, Image, ImageInfo, M44, Matrix,
    Paint, SamplingOptions, Surface,
};

use super::bands::BandsLie;
use super::cut_layer::{CutLayer, Part, PlacedItem, enter};
use super::ink_bounds::ink_bounds;
use super::{FrameLayer, FrameLayers, KeptAs, KeptImage, LayerPiece, PieceImage};
use crate::display_list_drawing::{KeptForDrawing, draw_item, enter_coordinates_of};

const LARGEST_SCALE_DIFFERENCE: f32 = 1.0 / 65_536.0;
const LARGEST_DISTANCE_FROM_WHOLE: f32 = 1.0 / 256.0;

/// Draws `display_list` onto `canvas` at `scale`, with each layer group in it composed from the kept images of its
/// layer pieces, of which it draws again those that `frame_layers` does not hold as they are now.
///
/// What lies in no layer group, and a layer piece Skia makes no image for, is drawn straight through.
pub fn compose_frame(
    canvas: &Canvas,
    kept_for_drawing: &mut KeptForDrawing,
    frame_layers: &mut FrameLayers,
    display_list: &DisplayList,
    scale: Scale,
) {
    frame_layers.start_frame();
    let cut = CutLayer::new(display_list);
    let mut pieces: Vec<LayerPiece> = (cut.pieces.iter())
        .map(|_| LayerPiece::Whole(PieceImage::NotKept))
        .collect();
    canvas.save();
    canvas.scale((scale.0, scale.0));
    Compositor {
        canvas,
        kept_for_drawing,
        frame_layers,
        scale,
        frame_size: canvas.base_layer_size(),
    }
    .compose_parts(&cut.parts, &cut.pieces, &mut pieces);
    canvas.restore();
}

struct Compositor<'frame> {
    canvas: &'frame Canvas,
    kept_for_drawing: &'frame mut KeptForDrawing,
    frame_layers: &'frame mut FrameLayers,
    scale: Scale,
    frame_size: ISize,
}

impl Compositor<'_> {
    fn compose_layer_group(&mut self, group: &Group, layer: &Layer) {
        let cut = CutLayer::new(&group.items);
        let bands_lie = BandsLie::in_layer_covering(layer.covered, self.scale, self.frame_size);
        let still_good =
            (self.frame_layers).take_still_good(layer, self.scale, bands_lie, cut.pieces.len());
        let mut frame_layer = match still_good {
            Some(kept) => self.covering_now(kept, layer, &cut),
            None => self.start_again(layer, bands_lie, &cut),
        };
        self.canvas.save();
        if let ([Part::Piece(_)], [LayerPiece::Whole(PieceImage::Kept(image))]) =
            (cut.parts.as_slice(), frame_layer.pieces.as_mut_slice())
        {
            enter_coordinates_of(self.canvas, group);
            self.show(image, group.opacity);
        } else {
            if group.opacity < u8::MAX {
                self.canvas.save_layer_alpha(None, group.opacity.into());
            }
            enter_coordinates_of(self.canvas, group);
            self.compose_parts(&cut.parts, &cut.pieces, &mut frame_layer.pieces);
            self.draw_a_band_ahead(layer.key, &mut frame_layer, &cut.pieces);
            if group.opacity < u8::MAX {
                self.canvas.restore();
            }
        }
        self.canvas.restore();
        self.frame_layers.keep(layer, frame_layer);
    }

    fn compose_parts(
        &mut self,
        parts: &[Part<'_>],
        items: &[Vec<PlacedItem<'_>>],
        pieces: &mut [LayerPiece],
    ) {
        let layer_to_device = self.canvas.local_to_device();
        for part in parts {
            match part {
                Part::Piece(number) => match &mut pieces[*number] {
                    LayerPiece::Whole(PieceImage::DrawsNothing) => {}
                    LayerPiece::Whole(PieceImage::Kept(image)) => self.show(image, u8::MAX),
                    LayerPiece::Whole(PieceImage::NotKept) => {
                        draw_piece(self.canvas, self.kept_for_drawing, &items[*number]);
                    }
                    LayerPiece::Bands(piece) => self.compose_bands(piece, &items[*number]),
                },
                Part::Layer {
                    around,
                    group,
                    layer,
                } => {
                    self.canvas.save();
                    enter(self.canvas, around);
                    self.compose_layer_group(group, layer);
                    self.canvas.restore();
                }
                Part::Faded {
                    around,
                    opacity,
                    parts,
                } => {
                    self.canvas.save();
                    enter(self.canvas, around);
                    self.canvas.save_layer_alpha(None, (*opacity).into());
                    self.canvas.set_matrix(&layer_to_device);
                    self.compose_parts(parts, items, pieces);
                    self.canvas.restore();
                    self.canvas.restore();
                }
            }
        }
    }

    fn start_again(
        &mut self,
        layer: &Layer,
        bands_lie: Option<BandsLie>,
        cut: &CutLayer<'_>,
    ) -> FrameLayer {
        FrameLayer {
            content_number: layer.content_number,
            covered: layer.covered,
            scale: self.scale,
            kept_as: bands_lie.map_or(KeptAs::Whole, |lie| KeptAs::Bands {
                lie,
                frame_start: None,
            }),
            pieces: cut
                .pieces
                .iter()
                .map(|items| match bands_lie {
                    None => LayerPiece::Whole(self.keep_piece(items)),
                    Some(lie) => LayerPiece::Bands(self.piece_in_bands(lie, layer.covered, items)),
                })
                .collect(),
        }
    }

    fn keep_piece(&mut self, items: &[PlacedItem<'_>]) -> PieceImage {
        self.ink_bounds(items)
            .map_or(PieceImage::DrawsNothing, |bounds| {
                self.image_of(items, bounds)
            })
    }

    fn ink_bounds(&mut self, items: &[PlacedItem<'_>]) -> Option<IRect> {
        ink_bounds(items, self.scale, &mut self.kept_for_drawing.typefaces)
    }

    fn image_of(&mut self, items: &[PlacedItem<'_>], bounds: IRect) -> PieceImage {
        let Some(mut surface) = self.clear_surface(bounds) else {
            return PieceImage::NotKept;
        };
        let canvas = surface.canvas();
        canvas.scale((self.scale.0, self.scale.0));
        draw_piece(canvas, self.kept_for_drawing, items);
        PieceImage::Kept(KeptImage {
            image: surface.image_snapshot(),
            left: bounds.left,
            top: bounds.top,
            drawn_in_frame: self.frame_layers.frame,
            last_shown: None,
        })
    }

    fn clear_surface(&self, bounds: IRect) -> Option<Surface> {
        let info = ImageInfo::new(
            bounds.size(),
            self.canvas.image_info().color_type(),
            AlphaType::Premul,
            None,
        );
        let mut surface = self.canvas.new_surface(&info, None)?;
        let canvas = surface.canvas();
        canvas.clear(Color::TRANSPARENT);
        canvas.translate((-bounds.left, -bounds.top));
        Some(surface)
    }

    fn show(&mut self, kept: &mut KeptImage, opacity: u8) {
        kept.last_shown = Some(self.frame_layers.next_shown());
        self.compose_image(&kept.image, IPoint::new(kept.left, kept.top), opacity);
    }

    fn compose_image(&self, image: &Image, corner: IPoint, opacity: u8) {
        let mut paint = Paint::default();
        paint.set_alpha(opacity);
        self.canvas.save();
        let sampling = self.enter_device_pixels_of_the_layer(&mut paint);
        self.canvas.draw_image_with_sampling_options(
            image,
            (pixels_from_whole(corner.x), pixels_from_whole(corner.y)),
            sampling,
            Some(&paint),
        );
        self.canvas.restore();
    }

    fn enter_device_pixels_of_the_layer(&self, paint: &mut Paint) -> SamplingOptions {
        let layer_to_device = self.canvas.local_to_device_as_3x3();
        if !self.at_its_own_size(&layer_to_device) {
            paint.set_anti_alias(true);
            self.canvas
                .scale((self.scale.0.recip(), self.scale.0.recip()));
            return SamplingOptions::from(FilterMode::Linear);
        }
        let (left, top) = (layer_to_device.translate_x(), layer_to_device.translate_y());
        if self.on_whole_device_pixels(&layer_to_device) {
            let moved = M44::translate(left.round(), top.round(), 0.0);
            self.canvas.set_matrix(&moved);
            return SamplingOptions::from(FilterMode::Nearest);
        }
        paint.set_anti_alias(true);
        self.canvas.set_matrix(&M44::translate(left, top, 0.0));
        SamplingOptions::from(FilterMode::Linear)
    }

    fn on_whole_device_pixels(&self, layer_to_device: &Matrix) -> bool {
        self.at_its_own_size(layer_to_device)
            && [layer_to_device.translate_x(), layer_to_device.translate_y()]
                .into_iter()
                .all(|length| (length - length.round()).abs() <= LARGEST_DISTANCE_FROM_WHOLE)
    }

    fn at_its_own_size(&self, layer_to_device: &Matrix) -> bool {
        layer_to_device.is_scale_translate()
            && [layer_to_device.scale_x(), layer_to_device.scale_y()]
                .into_iter()
                .all(|scale| (scale / self.scale.0 - 1.0).abs() <= LARGEST_SCALE_DIFFERENCE)
    }
}

fn draw_piece(canvas: &Canvas, kept_for_drawing: &mut KeptForDrawing, items: &[PlacedItem<'_>]) {
    for placed in items {
        canvas.save();
        enter(canvas, &placed.around);
        draw_item(canvas, kept_for_drawing, placed.item);
        canvas.restore();
    }
}
