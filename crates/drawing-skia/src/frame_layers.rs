mod bands;
mod compositor;
mod cut_layer;
mod ink_bounds;

use std::collections::HashMap;

use drawing::Layer;
use geometry::{Rect, Scale};
use skia_safe::Image;

use bands::{BandedPiece, BandsLie};
pub use compositor::compose_frame;

/// How a renderer draws the layer groups of a frame: the renderer's switch, which is no setting of the app.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LayerGroupDrawing {
    /// Each as the plain group with the same items, neither reading what is kept of earlier frames nor changing it.
    #[default]
    StraightThrough,
    /// Each from its kept images, drawn again only when its content number, its covered rectangle or the scale
    /// changed. One larger than the frame is kept as bands, of which a frame draws those that show and are not kept,
    /// or lack a part that shows, and at most one ahead of a layer that moves.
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
    /// Which band of the piece it is, where the layer is larger than the frame and kept as bands: 0 for the one that
    /// starts at the origin of the layer's own coordinates, 1 for the one after it, and -1 for the one before it.
    pub band: Option<i32>,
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
    drawn_ahead: Option<KeptImageName>,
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
    kept_as: KeptAs,
    pieces: Vec<LayerPiece>,
}

#[derive(Clone, Copy)]
enum KeptAs {
    Whole,
    Bands {
        lie: BandsLie,
        frame_start: Option<f32>,
    },
}

impl KeptAs {
    const fn bands_lie(self) -> Option<BandsLie> {
        match self {
            Self::Whole => None,
            Self::Bands { lie, .. } => Some(lie),
        }
    }
}

enum LayerPiece {
    Whole(PieceImage),
    Bands(BandedPiece),
}

enum PieceImage {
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
    /// The kept images the last frame drew again to show them, from back to front.
    #[must_use]
    pub fn drawn_again(&self) -> Vec<KeptImageName> {
        self.shown_in_last_frame(|name, image| self.was_drawn_to_show(name, image))
    }

    /// The band the last frame drew ahead of a layer that moved, before it shows: at most one a frame.
    #[must_use]
    pub const fn drawn_ahead(&self) -> Option<KeptImageName> {
        self.drawn_ahead
    }

    /// The kept images the last frame only composed, from back to front.
    #[must_use]
    pub fn only_composed(&self) -> Vec<KeptImageName> {
        self.shown_in_last_frame(|name, image| !self.was_drawn_to_show(name, image))
    }

    /// How many bytes the pixels of every kept image take, shown in the last frame or not.
    #[must_use]
    pub fn bytes_kept(&self) -> usize {
        self.images()
            .map(|(_, kept)| kept.image.image_info().compute_min_byte_size())
            .sum()
    }

    fn was_drawn_to_show(&self, name: KeptImageName, image: &KeptImage) -> bool {
        image.drawn_in_frame == self.frame && self.drawn_ahead != Some(name)
    }

    fn shown_in_last_frame(
        &self,
        wanted: impl Fn(KeptImageName, &KeptImage) -> bool,
    ) -> Vec<KeptImageName> {
        let mut shown: Vec<(LastShown, KeptImageName)> = self
            .images()
            .filter(|(name, image)| wanted(*name, image))
            .filter_map(|(name, image)| Some((image.last_shown?, name)))
            .filter(|(last_shown, _)| last_shown.frame == self.frame)
            .collect();
        shown.sort_by_key(|(last_shown, _)| last_shown.place_in_frame);
        shown.into_iter().map(|(_, name)| name).collect()
    }

    fn images(&self) -> impl Iterator<Item = (KeptImageName, &KeptImage)> {
        self.layers.iter().flat_map(|(layer_key, layer)| {
            (layer.pieces.iter().enumerate()).flat_map(move |(piece, kept)| {
                kept.images().map(move |(band, image)| {
                    let name = KeptImageName {
                        layer_key: *layer_key,
                        piece,
                        band,
                    };
                    (name, image)
                })
            })
        })
    }

    fn take_still_good(
        &mut self,
        layer: &Layer,
        scale: Scale,
        bands_lie: Option<BandsLie>,
        piece_count: usize,
    ) -> Option<FrameLayer> {
        self.layers
            .remove(&layer.key)
            .filter(|kept| kept.is_still_good(layer, scale, bands_lie, piece_count))
    }

    fn keep(&mut self, layer: &Layer, frame_layer: FrameLayer) {
        self.layers.insert(layer.key, frame_layer);
    }

    const fn start_frame(&mut self) {
        self.frame += 1;
        self.images_shown_in_frame = 0;
        self.drawn_ahead = None;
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
    fn is_still_good(
        &self,
        layer: &Layer,
        scale: Scale,
        bands_lie: Option<BandsLie>,
        piece_count: usize,
    ) -> bool {
        self.content_number == layer.content_number
            && (self.covered == layer.covered || bands_lie.is_some())
            && self.scale == scale
            && self.kept_as.bands_lie() == bands_lie
            && self.pieces.len() == piece_count
    }
}

impl LayerPiece {
    fn images(&self) -> impl Iterator<Item = (Option<i32>, &KeptImage)> {
        let (whole, bands) = match self {
            Self::Whole(image) => (image.kept(), None),
            Self::Bands(piece) => (None, Some(piece.images())),
        };
        (whole.into_iter().map(|image| (None, image)))
            .chain((bands.into_iter().flatten()).map(|(band, image)| (Some(band), image)))
    }
}

impl PieceImage {
    const fn kept(&self) -> Option<&KeptImage> {
        match self {
            Self::Kept(image) => Some(image),
            Self::DrawsNothing | Self::NotKept => None,
        }
    }
}
