mod drawing_bands;

use drawing::{DisplayList, Group, Layer};
use geometry::{Scale, pixels_from_whole};
use skia_safe::{
    AlphaType, Canvas, Color, FilterMode, IPoint, IRect, ISize, Image, ImageInfo, M44, Matrix,
    Paint, SamplingOptions, Surface,
};

use super::bands::BandsLie;
use super::cut_layer::{CutLayer, Part, PlacedItem, enter};
use super::memory::bytes_inside;
use super::{
    FrameLayer, FrameLayers, KeptImage, KeptImageName, KeptPieces, LARGEST_DISTANCE_FROM_WHOLE,
    PieceImage,
};
use crate::display_list_drawing::{KeptForDrawing, draw_item, enter_coordinates_of};
use crate::ink_bounds::ink_bounds_of;

const LARGEST_SCALE_DIFFERENCE: f32 = 1.0 / 65_536.0;

/// Draws `display_list` onto `canvas` at `scale`, with each layer group in it composed from the kept images of its
/// layer pieces, of which it draws again those that `frame_layers` does not hold as they are now.
///
/// What lies in no layer group, a layer piece Skia makes no image for, and what shows after the frame has reached the
/// memory limit, is drawn straight through. A layer piece no pixel of which shows is not drawn.
pub fn compose_frame(
    canvas: &Canvas,
    kept_for_drawing: &mut KeptForDrawing,
    frame_layers: &mut FrameLayers,
    display_list: &DisplayList,
    scale: Scale,
) {
    let frame_size = canvas.base_layer_size();
    frame_layers.start_drawing(frame_size);
    let cut = CutLayer::new(display_list);
    canvas.save();
    canvas.scale((scale.0, scale.0));
    Compositor {
        canvas,
        kept_for_drawing,
        frame_layers: &mut *frame_layers,
        scale,
        frame_size,
    }
    .compose_parts(&cut.parts, &cut.pieces, None);
    canvas.restore();
    frame_layers.stay_within_the_limit();
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HowToDraw {
    NotAtAll,
    FromItsImage,
    StraightThrough,
}

struct LayerPieces<'layer> {
    layer_key: u64,
    pieces: &'layer mut KeptPieces,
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
        let mut frame_layer = match self.frame_layers.take(layer) {
            Some(kept) if kept.is_still_good(layer, self.scale, bands_lie, &cut.cuts()) => {
                self.covering_now(kept, layer, &cut)
            }
            kept_before => {
                if let Some(before) = &kept_before {
                    self.frame_layers.forget_replaced(&before.pieces);
                }
                self.start_again(layer, bands_lie, &cut, kept_before.as_ref())
            }
        };
        frame_layer.composed_in_frame = self.frame_layers.frame;
        if !self.compose_as_one_image(layer.key, group, &cut, &mut frame_layer.pieces) {
            self.canvas.save();
            if group.opacity < u8::MAX {
                self.canvas.save_layer_alpha(None, group.opacity.into());
            }
            enter_coordinates_of(self.canvas, group);
            let mut layer_pieces = LayerPieces {
                layer_key: layer.key,
                pieces: &mut frame_layer.pieces,
            };
            self.compose_parts(&cut.parts, &cut.pieces, Some(&mut layer_pieces));
            if let KeptPieces::Bands(bands) = &mut frame_layer.pieces {
                self.draw_a_band_ahead(layer.key, bands, &cut.pieces);
            }
            if group.opacity < u8::MAX {
                self.canvas.restore();
            }
            self.canvas.restore();
        }
        self.frame_layers.keep(layer, frame_layer);
    }

    fn compose_as_one_image(
        &mut self,
        layer_key: u64,
        group: &Group,
        cut: &CutLayer<'_>,
        pieces: &mut KeptPieces,
    ) -> bool {
        let ([Part::Piece(_)], KeptPieces::Whole(images)) = (cut.parts.as_slice(), pieces) else {
            return false;
        };
        let ([image], [items]) = (images.as_mut_slice(), cut.pieces.as_slice()) else {
            return false;
        };
        if group.opacity == 0 {
            return true;
        }
        self.canvas.save();
        enter_coordinates_of(self.canvas, group);
        let how = self.ready_whole(KeptImageName::whole(layer_key, 0), image, items);
        if let (HowToDraw::FromItsImage, Some(kept)) = (how, image.kept()) {
            self.compose_kept(kept, group.opacity);
        }
        self.canvas.restore();
        how != HowToDraw::StraightThrough
    }

    fn compose_parts(
        &mut self,
        parts: &[Part<'_>],
        items: &[Vec<PlacedItem<'_>>],
        mut in_layer: Option<&mut LayerPieces<'_>>,
    ) {
        let layer_to_device = self.canvas.local_to_device();
        for part in parts {
            match part {
                Part::Piece(number) => match in_layer.as_deref_mut() {
                    Some(layer) => self.compose_piece(layer, *number, &items[*number]),
                    None => draw_piece(self.canvas, self.kept_for_drawing, &items[*number]),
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
                    self.compose_parts(parts, items, in_layer.as_deref_mut());
                    self.canvas.restore();
                    self.canvas.restore();
                }
            }
        }
    }

    fn compose_piece(
        &mut self,
        layer: &mut LayerPieces<'_>,
        number: usize,
        items: &[PlacedItem<'_>],
    ) {
        let name = KeptImageName::whole(layer.layer_key, number);
        match layer.pieces {
            KeptPieces::Whole(images) => self.compose_whole(name, &mut images[number], items),
            KeptPieces::Bands(bands) => self.compose_bands(name, bands, items),
        }
    }

    fn compose_whole(
        &mut self,
        name: KeptImageName,
        image: &mut PieceImage,
        items: &[PlacedItem<'_>],
    ) {
        match self.ready_whole(name, image, items) {
            HowToDraw::NotAtAll => {}
            HowToDraw::FromItsImage => {
                if let Some(kept) = image.kept() {
                    self.compose_kept(kept, u8::MAX);
                }
            }
            HowToDraw::StraightThrough => {
                self.frame_layers.drawn_straight_through.push(name);
                draw_piece(self.canvas, self.kept_for_drawing, items);
            }
        }
    }

    fn ready_whole(
        &mut self,
        name: KeptImageName,
        image: &mut PieceImage,
        items: &[PlacedItem<'_>],
    ) -> HowToDraw {
        let bounds = match image {
            PieceImage::DrawsNothing => return HowToDraw::NotAtAll,
            PieceImage::NoneMadeBySkia => return HowToDraw::StraightThrough,
            PieceImage::NotDrawnYet(bounds) => *bounds,
            PieceImage::Kept(kept) => kept.bounds(),
        };
        let shows = (self.shown_in_layer())
            .is_some_and(|shown| IRect::intersect(&bounds, &shown).is_some());
        if !shows {
            return HowToDraw::NotAtAll;
        }
        let has_room = match image.kept() {
            Some(kept) => self.frame_layers.takes_in_to_show_kept(kept),
            None => (self.frame_layers.bytes).takes_in_to_show(bytes_inside(Some(bounds))),
        };
        if !has_room {
            if image.let_go() {
                self.frame_layers.let_go.push(name);
            }
            return HowToDraw::StraightThrough;
        }
        if image.kept().is_none() {
            *image = self.image_of(items, bounds);
        }
        let Some(kept) = image.kept_mut() else {
            return HowToDraw::StraightThrough;
        };
        self.frame_layers.mark_shown(kept);
        HowToDraw::FromItsImage
    }

    fn start_again(
        &mut self,
        layer: &Layer,
        bands_lie: Option<BandsLie>,
        cut: &CutLayer<'_>,
        kept_before: Option<&FrameLayer>,
    ) -> FrameLayer {
        let pieces = match bands_lie {
            None => {
                let images = cut.pieces.iter().map(|items| self.piece_to_draw(items));
                KeptPieces::Whole(images.collect())
            }
            Some(lie) => {
                let mut bands = self.pieces_in_bands(lie, layer.covered, cut);
                if let Some(KeptPieces::Bands(before)) = kept_before.map(|kept| &kept.pieces) {
                    bands.go_on_from(before);
                }
                KeptPieces::Bands(bands)
            }
        };
        FrameLayer {
            content_number: layer.content_number,
            covered: layer.covered,
            scale: self.scale,
            cuts: cut.cuts(),
            composed_in_frame: self.frame_layers.frame,
            pieces,
        }
    }

    fn piece_to_draw(&mut self, items: &[PlacedItem<'_>]) -> PieceImage {
        self.ink_bounds(items)
            .map_or(PieceImage::DrawsNothing, PieceImage::NotDrawnYet)
    }

    fn ink_bounds(&mut self, items: &[PlacedItem<'_>]) -> Option<IRect> {
        ink_bounds_of(&mut self.kept_for_drawing.typefaces, |gathering| {
            let canvas = gathering.canvas();
            canvas.scale((self.scale.0, self.scale.0));
            for placed in items {
                canvas.save();
                enter(canvas, &placed.around);
                gathering.add_item(placed.item);
                canvas.restore();
            }
        })
    }

    fn image_of(&mut self, items: &[PlacedItem<'_>], bounds: IRect) -> PieceImage {
        let Some(mut surface) = self.clear_surface(bounds) else {
            return PieceImage::NoneMadeBySkia;
        };
        let canvas = surface.canvas();
        canvas.scale((self.scale.0, self.scale.0));
        draw_piece(canvas, self.kept_for_drawing, items);
        PieceImage::Kept(KeptImage {
            image: surface.image_snapshot(),
            left: bounds.left,
            top: bounds.top,
            bytes: bytes_inside(Some(bounds)),
            drawn_in_drawing: self.frame_layers.drawing_number,
            last_wanted_in_frame: self.frame_layers.frame,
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

    fn compose_kept(&self, kept: &KeptImage, opacity: u8) {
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
