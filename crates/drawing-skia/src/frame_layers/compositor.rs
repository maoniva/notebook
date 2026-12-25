use drawing::{DisplayList, Group, Layer};
use geometry::{Scale, pixels_from_whole};
use skia_safe::{
    AlphaType, Canvas, Color, FilterMode, ImageInfo, M44, Matrix, Paint, SamplingOptions,
};

use super::cut_layer::{CutLayer, Part, PlacedItem, enter};
use super::ink_bounds::ink_bounds;
use super::{FrameLayer, FrameLayers, KeptImage, LayerPiece};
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
    let mut pieces: Vec<LayerPiece> = cut.pieces.iter().map(|_| LayerPiece::NotKept).collect();
    canvas.save();
    canvas.scale((scale.0, scale.0));
    Compositor {
        canvas,
        kept_for_drawing,
        frame_layers,
        scale,
    }
    .compose_parts(&cut.parts, &cut.pieces, &mut pieces);
    canvas.restore();
}

struct Compositor<'frame> {
    canvas: &'frame Canvas,
    kept_for_drawing: &'frame mut KeptForDrawing,
    frame_layers: &'frame mut FrameLayers,
    scale: Scale,
}

impl Compositor<'_> {
    fn compose_layer_group(&mut self, group: &Group, layer: &Layer) {
        let cut = CutLayer::new(&group.items);
        let kept = self.frame_layers.layers.remove(&layer.key);
        let mut frame_layer = kept
            .filter(|kept| kept.is_still_good(layer, self.scale, cut.pieces.len()))
            .unwrap_or_else(|| self.draw_again(layer, &cut));
        self.canvas.save();
        if let ([Part::Piece(_)], [LayerPiece::Kept(image)]) =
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
            if group.opacity < u8::MAX {
                self.canvas.restore();
            }
        }
        self.canvas.restore();
        self.frame_layers.layers.insert(layer.key, frame_layer);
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
                    LayerPiece::DrawsNothing => {}
                    LayerPiece::Kept(image) => self.show(image, u8::MAX),
                    LayerPiece::NotKept => {
                        draw_piece(self.canvas, self.kept_for_drawing, &items[*number]);
                    }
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

    fn draw_again(&mut self, layer: &Layer, cut: &CutLayer<'_>) -> FrameLayer {
        FrameLayer {
            content_number: layer.content_number,
            covered: layer.covered,
            scale: self.scale,
            pieces: cut
                .pieces
                .iter()
                .map(|items| self.keep_piece(items))
                .collect(),
        }
    }

    fn keep_piece(&mut self, items: &[PlacedItem<'_>]) -> LayerPiece {
        let Some(bounds) = ink_bounds(items, self.scale, &mut self.kept_for_drawing.typefaces)
        else {
            return LayerPiece::DrawsNothing;
        };
        let info = ImageInfo::new(
            bounds.size(),
            self.canvas.image_info().color_type(),
            AlphaType::Premul,
            None,
        );
        let Some(mut surface) = self.canvas.new_surface(&info, None) else {
            return LayerPiece::NotKept;
        };
        let canvas = surface.canvas();
        canvas.clear(Color::TRANSPARENT);
        canvas.translate((-bounds.left, -bounds.top));
        canvas.scale((self.scale.0, self.scale.0));
        draw_piece(canvas, self.kept_for_drawing, items);
        LayerPiece::Kept(KeptImage {
            image: surface.image_snapshot(),
            left: bounds.left,
            top: bounds.top,
            drawn_in_frame: self.frame_layers.frame,
            last_shown: None,
        })
    }

    fn show(&mut self, kept: &mut KeptImage, opacity: u8) {
        kept.last_shown = Some(self.frame_layers.next_shown());
        let mut paint = Paint::default();
        paint.set_alpha(opacity);
        self.canvas.save();
        let sampling = self.enter_device_pixels_of_the_layer(&mut paint);
        self.canvas.draw_image_with_sampling_options(
            &kept.image,
            (pixels_from_whole(kept.left), pixels_from_whole(kept.top)),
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
        if [left, top]
            .into_iter()
            .all(|length| (length - length.round()).abs() <= LARGEST_DISTANCE_FROM_WHOLE)
        {
            let moved = M44::translate(left.round(), top.round(), 0.0);
            self.canvas.set_matrix(&moved);
            return SamplingOptions::from(FilterMode::Nearest);
        }
        paint.set_anti_alias(true);
        self.canvas.set_matrix(&M44::translate(left, top, 0.0));
        SamplingOptions::from(FilterMode::Linear)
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
