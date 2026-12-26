mod bands;
mod compositor;
mod cut_layer;
mod frame_layer_drawing;
mod memory;

use std::collections::HashMap;

use drawing::{KeptImageCounts, Layer};
use geometry::{Rect, Scale};
use skia_safe::{IRect, Image};

pub use bands::BandLength;
use bands::{BandsLie, PiecesInBands};
pub use compositor::compose_frame;
use cut_layer::CutBy;
pub use cut_layer::{PlacedItem, enter};
pub use frame_layer_drawing::FrameLayerDrawing;
use memory::BytesInFrame;
pub use memory::MemoryLimit;

const LARGEST_DISTANCE_FROM_WHOLE: f32 = 1.0 / 256.0;

/// How a renderer draws the layer groups of a frame: the renderer's switch, which is no setting of the app.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LayerGroupDrawing {
    /// Each as the plain group with the same items, neither reading what is kept of earlier frames nor changing it.
    #[default]
    StraightThrough,
    /// Each from its kept images, drawn again only when its content number, its covered rectangle or the scale
    /// changed, or other inner layer groups cut its pieces, and only as it shows. One larger than the frame is kept as bands, of which a
    /// frame draws those that show and are not kept, or that may show something else than now since the covered
    /// rectangle moved, and at most one ahead of a layer that moves. What the [`MemoryLimit`] leaves no room for is
    /// drawn straight through.
    FromKeptImages,
}

impl KeptImageName {
    const fn whole(layer_key: u64, piece: usize) -> Self {
        Self {
            layer_key,
            piece,
            band: None,
        }
    }

    const fn in_band(self, number: i32) -> Self {
        Self {
            band: Some(number),
            ..self
        }
    }
}

impl LayerGroupDrawing {
    /// From kept images, or straight through when a measuring program's switch says so.
    #[must_use]
    pub const fn from_kept_images_unless(straight_through: bool) -> Self {
        if straight_through {
            Self::StraightThrough
        } else {
            Self::FromKeptImages
        }
    }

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

/// The frame layers a renderer keeps: a table from a layer group's key to the kept images of its layer pieces.
///
/// Each image is at the device's scale in the group's own coordinates, and all are held to the renderer's
/// [`MemoryLimit`].
///
/// What it reports is of the last frame drawn from kept images, or of the last stretch, where a host draws each
/// stretch between its platform view slots by itself, but for [`Self::kept_image_counts`], which is of the whole frame.
#[derive(Default)]
pub struct FrameLayers {
    frame: u64,
    drawing_number: u64,
    stretches_of_next_frame: Option<usize>,
    stretches_to_come: usize,
    images_shown_in_drawing: usize,
    drawn_ahead: Option<KeptImageName>,
    counts_of_frame: KeptImageCounts,
    let_go: Vec<KeptImageName>,
    drawn_straight_through: Vec<KeptImageName>,
    memory_limit: MemoryLimit,
    band_length: BandLength,
    bytes: BytesInFrame,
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
    cuts: Vec<CutBy>,
    composed_in_frame: u64,
    pieces: KeptPieces,
}

enum KeptPieces {
    Whole(Vec<PieceImage>),
    Bands(PiecesInBands),
}

enum PieceImage {
    DrawsNothing,
    NotDrawnYet(IRect),
    Kept(KeptImage),
    NoneMadeBySkia,
}

struct KeptImage {
    image: Image,
    left: i32,
    top: i32,
    bytes: usize,
    drawn_in_drawing: u64,
    last_wanted_in_frame: u64,
    last_shown: Option<LastShown>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct LastShown {
    frame: u64,
    drawing_number: u64,
    place_in_drawing: usize,
}

impl FrameLayers {
    pub(crate) const fn set_band_length(&mut self, band_length: BandLength) {
        self.band_length = band_length;
    }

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

    /// The kept images let go of to stay within the memory limit in the last frame, or since it by
    /// [`drawing::FrameRenderer::let_go_of_kept_images`], in the order they went.
    #[must_use]
    pub fn let_go(&self) -> &[KeptImageName] {
        &self.let_go
    }

    /// The layer pieces and bands the last frame drew straight through, since the memory limit left no room for them or
    /// Skia made no image, from back to front. A piece none of whose bands was kept is named whole. The
    /// pixels are the same either way, so only this tells.
    #[must_use]
    pub fn drawn_straight_through(&self) -> &[KeptImageName] {
        &self.drawn_straight_through
    }

    /// How many bytes the pixels of every kept image take, shown in the last frame or not.
    #[must_use]
    pub fn bytes_kept(&self) -> usize {
        self.images().map(|(_, kept)| kept.bytes).sum()
    }

    /// What the last frame did with its kept images, over all its stretches, and the bytes kept now.
    #[must_use]
    pub fn kept_image_counts(&self) -> KeptImageCounts {
        KeptImageCounts {
            bytes_kept: self.bytes_kept(),
            ..self.counts_of_frame
        }
    }

    fn was_drawn_to_show(&self, name: KeptImageName, image: &KeptImage) -> bool {
        image.drawn_in_drawing == self.drawing_number && self.drawn_ahead != Some(name)
    }

    fn shown_in_last_frame(
        &self,
        wanted: impl Fn(KeptImageName, &KeptImage) -> bool,
    ) -> Vec<KeptImageName> {
        let mut shown: Vec<(LastShown, KeptImageName)> = self
            .images()
            .filter(|(name, image)| wanted(*name, image))
            .filter_map(|(name, image)| Some((image.last_shown?, name)))
            .filter(|(last_shown, _)| last_shown.drawing_number == self.drawing_number)
            .collect();
        shown.sort_by_key(|(last_shown, _)| *last_shown);
        shown.into_iter().map(|(_, name)| name).collect()
    }

    fn images(&self) -> impl Iterator<Item = (KeptImageName, &KeptImage)> {
        self.layers.iter().flat_map(|(layer_key, layer)| {
            (layer.pieces.images()).map(|(piece, band, image)| {
                let name = KeptImageName {
                    layer_key: *layer_key,
                    piece,
                    band,
                };
                (name, image)
            })
        })
    }

    fn take(&mut self, layer: &Layer) -> Option<FrameLayer> {
        self.layers.remove(&layer.key)
    }

    fn keep(&mut self, layer: &Layer, frame_layer: FrameLayer) {
        self.layers.insert(layer.key, frame_layer);
    }

    const fn mark_shown(&mut self, kept: &mut KeptImage) {
        if !kept.was_shown_in(self.frame) {
            self.bytes
                .show(kept.bytes, kept.was_shown_in(self.frame - 1));
        }
        if kept.drawn_in_drawing == self.drawing_number {
            self.counts_of_frame.drawn_again += 1;
        } else {
            self.counts_of_frame.only_composed += 1;
        }
        kept.last_wanted_in_frame = self.frame;
        kept.last_shown = Some(LastShown {
            frame: self.frame,
            drawing_number: self.drawing_number,
            place_in_drawing: self.images_shown_in_drawing,
        });
        self.images_shown_in_drawing += 1;
    }
}

impl FrameLayer {
    fn is_still_good(
        &self,
        layer: &Layer,
        scale: Scale,
        bands_lie: Option<BandsLie>,
        cuts: &[CutBy],
    ) -> bool {
        self.content_number == layer.content_number
            && (self.covered == layer.covered || bands_lie.is_some())
            && self.scale == scale
            && self.pieces.bands_lie() == bands_lie
            && self.cuts == cuts
    }
}

impl KeptPieces {
    const fn bands_lie(&self) -> Option<BandsLie> {
        match self {
            Self::Whole(_) => None,
            Self::Bands(bands) => Some(bands.lie()),
        }
    }

    fn images(&self) -> impl Iterator<Item = (usize, Option<i32>, &KeptImage)> {
        let (whole, bands) = match self {
            Self::Whole(pieces) => (Some(pieces), None),
            Self::Bands(bands) => (None, Some(bands.images())),
        };
        let whole = (whole.into_iter().flatten().enumerate())
            .filter_map(|(piece, image)| Some((piece, None, image.kept()?)));
        whole.chain(
            (bands.into_iter().flatten()).map(|(piece, band, image)| (piece, Some(band), image)),
        )
    }
}

impl KeptImage {
    const fn was_shown_in(&self, frame: u64) -> bool {
        matches!(self.last_shown, Some(shown) if shown.frame == frame)
    }
}

impl PieceImage {
    const fn kept(&self) -> Option<&KeptImage> {
        match self {
            Self::Kept(image) => Some(image),
            Self::DrawsNothing | Self::NotDrawnYet(_) | Self::NoneMadeBySkia => None,
        }
    }

    const fn kept_mut(&mut self) -> Option<&mut KeptImage> {
        match self {
            Self::Kept(image) => Some(image),
            Self::DrawsNothing | Self::NotDrawnYet(_) | Self::NoneMadeBySkia => None,
        }
    }
}
