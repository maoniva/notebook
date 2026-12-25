mod compositor;
mod cut_layer;
mod ink_bounds;

use std::collections::HashMap;

use drawing::Layer;
use geometry::{Rect, Scale};
use skia_safe::Image;

pub use compositor::compose_frame;

/// How a renderer draws the layer groups of a frame: the renderer's switch, which is no setting of the app.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LayerGroupDrawing {
    /// Each as the plain group with the same items, neither reading what is kept of earlier frames nor changing it.
    #[default]
    StraightThrough,
    /// Each from its kept images, drawn again only when its content number, its covered rectangle or the scale
    /// changed.
    FromKeptImages,
}

impl LayerGroupDrawing {
    pub(crate) const fn composed_from(
        self,
        frame_layers: &mut FrameLayers,
    ) -> Option<&mut FrameLayers> {
        match self {
            Self::StraightThrough => None,
            Self::FromKeptImages => Some(frame_layers),
        }
    }
}

/// Which kept image: a layer piece of a layer group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeptImageName {
    /// The layer group's key.
    pub layer_key: u64,
    /// Which of the layer's pieces it is, from back to front: 0 for what it draws before its first inner layer group,
    /// 1 for what it draws after that one, and so on. Pieces that draw nothing are counted and have no image.
    pub piece: usize,
}

/// The frame layers a renderer keeps: a table from a layer group's key to the kept images of its layer pieces, each
/// at the device's scale in the group's own coordinates.
///
/// What it reports is of the last frame drawn from kept images, or of the last stretch, where a host draws each
/// stretch between its platform view slots by itself.
#[derive(Default)]
pub struct FrameLayers {
    frame: u64,
    images_shown_in_frame: usize,
    layers: HashMap<u64, FrameLayer>,
}

impl std::fmt::Debug for FrameLayers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FrameLayers")
            .field("kept", &self.layers.len())
            .field("bytes_kept", &self.bytes_kept())
            .finish_non_exhaustive()
    }
}

struct FrameLayer {
    content_number: u64,
    covered: Rect,
    scale: Scale,
    pieces: Vec<LayerPiece>,
}

enum LayerPiece {
    DrawsNothing,
    Kept(KeptImage),
    NotKept,
}

struct KeptImage {
    image: Image,
    left: i32,
    top: i32,
    drawn_in_frame: u64,
    last_shown: Option<LastShown>,
}

#[derive(Clone, Copy)]
struct LastShown {
    frame: u64,
    place_in_frame: usize,
}

impl FrameLayers {
    /// The kept images the last frame drew again, from back to front.
    #[must_use]
    pub fn drawn_again(&self) -> Vec<KeptImageName> {
        self.shown_in_last_frame(|image| image.drawn_in_frame == self.frame)
    }

    /// The kept images the last frame only composed, from back to front.
    #[must_use]
    pub fn only_composed(&self) -> Vec<KeptImageName> {
        self.shown_in_last_frame(|image| image.drawn_in_frame < self.frame)
    }

    /// How many bytes the pixels of every kept image take, shown in the last frame or not.
    #[must_use]
    pub fn bytes_kept(&self) -> usize {
        self.images()
            .map(|(_, kept)| kept.image.image_info().compute_min_byte_size())
            .sum()
    }

    fn shown_in_last_frame(&self, wanted: impl Fn(&KeptImage) -> bool) -> Vec<KeptImageName> {
        let mut shown: Vec<(LastShown, KeptImageName)> = self
            .images()
            .filter(|(_, image)| wanted(image))
            .filter_map(|(name, image)| Some((image.last_shown?, name)))
            .filter(|(last_shown, _)| last_shown.frame == self.frame)
            .collect();
        shown.sort_by_key(|(last_shown, _)| last_shown.place_in_frame);
        shown.into_iter().map(|(_, name)| name).collect()
    }

    fn images(&self) -> impl Iterator<Item = (KeptImageName, &KeptImage)> {
        self.layers.iter().flat_map(|(layer_key, layer)| {
            layer
                .pieces
                .iter()
                .enumerate()
                .filter_map(|(piece, kept)| match kept {
                    LayerPiece::Kept(image) => Some((
                        KeptImageName {
                            layer_key: *layer_key,
                            piece,
                        },
                        image,
                    )),
                    LayerPiece::DrawsNothing | LayerPiece::NotKept => None,
                })
        })
    }

    fn take_still_good(
        &mut self,
        layer: &Layer,
        scale: Scale,
        piece_count: usize,
    ) -> Option<FrameLayer> {
        self.layers
            .remove(&layer.key)
            .filter(|kept| kept.is_still_good(layer, scale, piece_count))
    }

    fn keep(&mut self, layer: &Layer, frame_layer: FrameLayer) {
        self.layers.insert(layer.key, frame_layer);
    }

    const fn start_frame(&mut self) {
        self.frame += 1;
        self.images_shown_in_frame = 0;
    }

    const fn next_shown(&mut self) -> LastShown {
        let place_in_frame = self.images_shown_in_frame;
        self.images_shown_in_frame += 1;
        LastShown {
            frame: self.frame,
            place_in_frame,
        }
    }
}

impl FrameLayer {
    fn is_still_good(&self, layer: &Layer, scale: Scale, piece_count: usize) -> bool {
        self.content_number == layer.content_number
            && self.covered == layer.covered
            && self.scale == scale
            && self.pieces.len() == piece_count
    }
}
