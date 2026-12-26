use std::cmp::Reverse;

use drawing::{KeptImageCounts, KeptImagesToLetGo};
use skia_safe::{IRect, ISize};

use super::{FrameLayers, KeptImage, KeptImageName, KeptPieces, LastShown, PieceImage};

const BYTES_IN_A_PIXEL: usize = 4;

/// How many bytes of kept images a renderer holds before it lets go of some: those of so many frames as large as the
/// one it draws, at four bytes a pixel, over every stretch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MemoryLimit {
    /// How many frames as large as the current one, 4 unless a renderer is given another limit.
    pub screens: u16,
}

impl Default for MemoryLimit {
    fn default() -> Self {
        Self { screens: 4 }
    }
}

/// The bytes of the kept images a frame has shown so far, in all its stretches, and of those it holds ahead of a move.
#[derive(Default)]
pub struct BytesInFrame {
    limit: usize,
    limit_reached: bool,
    shown: usize,
    shown_in_frame_before: usize,
    newly_shown: usize,
    ahead: usize,
}

impl BytesInFrame {
    const fn start_frame(&mut self) {
        self.shown_in_frame_before = self.shown;
        self.shown = 0;
        self.newly_shown = 0;
        self.ahead = 0;
        self.limit_reached = false;
    }

    /// Whether the frame takes in one more image of `bytes` that shows. Once it turns one away, it takes in no other.
    pub const fn takes_in_to_show(&mut self, bytes: usize) -> bool {
        self.limit_reached |= self.shown + bytes > self.limit;
        !self.limit_reached
    }

    pub const fn show(&mut self, bytes: usize, shown_in_frame_before: bool) {
        self.shown += bytes;
        if !shown_in_frame_before {
            self.newly_shown += bytes;
        }
    }

    /// Takes that images of `bytes`, which the frame before showed, are gone, to be drawn again if they show.
    pub const fn forget_shown_before(&mut self, bytes: usize) {
        self.shown_in_frame_before = self.shown_in_frame_before.saturating_sub(bytes);
    }

    pub const fn hold_ahead(&mut self, bytes: usize) {
        self.ahead += bytes;
    }

    /// Whether one more image of `bytes` can be kept ahead of a move beside everything this frame shows, taking that
    /// it shows all the frame before did besides what it newly shows.
    pub const fn has_room_ahead(&self, bytes: usize) -> bool {
        let shown = self.shown_in_frame_before + self.newly_shown;
        !self.limit_reached && shown + self.ahead + bytes <= self.limit
    }
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct PlaceInOrderOfLettingGo {
    last_wanted_in_frame: u64,
    farthest_first: Reverse<i32>,
    last_in_frame_first: Reverse<Option<LastShown>>,
    layer_key: u64,
    piece: usize,
    band: Option<i32>,
}

impl FrameLayers {
    /// Holds the kept images to `memory_limit` from the next frame on.
    pub const fn set_memory_limit(&mut self, memory_limit: MemoryLimit) {
        self.memory_limit = memory_limit;
    }

    /// Takes the next `stretches` drawings as the stretches of one frame.
    pub const fn start_frame_in_stretches(&mut self, stretches: usize) {
        self.stretches_of_next_frame = Some(stretches);
    }

    pub(super) fn start_drawing(&mut self, size: ISize) {
        self.let_go.clear();
        let stretches_declared = self.stretches_of_next_frame.take();
        if stretches_declared.is_some() && self.stretches_to_come > 0 {
            self.stretches_to_come = 0;
            self.stay_within_the_limit();
        }
        if stretches_declared.is_some() || self.stretches_to_come == 0 {
            self.frame += 1;
            self.bytes.start_frame();
            self.counts_of_frame = KeptImageCounts::default();
            self.stretches_to_come = stretches_declared.unwrap_or(1).max(1);
        }
        self.stretches_to_come -= 1;
        self.drawing_number += 1;
        self.images_shown_in_drawing = 0;
        self.drawn_ahead = None;
        self.drawn_straight_through.clear();
        self.bytes.limit = usize::from(self.memory_limit.screens) * bytes_of(size);
    }

    pub(super) fn stay_within_the_limit(&mut self) {
        let mut kept = self.bytes_kept();
        if self.stretches_to_come > 0 || kept <= self.bytes.limit {
            return;
        }
        for (name, bytes) in self.not_shown_in_order_of_letting_go() {
            if kept <= self.bytes.limit {
                break;
            }
            self.let_go_of_image(name);
            kept -= bytes;
        }
        self.forget_layers_with_no_image();
    }

    /// Lets go of kept images as the host asks, whatever the limit is.
    pub fn let_go_of(&mut self, which: KeptImagesToLetGo) {
        self.let_go.clear();
        for (name, _) in self.not_shown_in_order_of_letting_go() {
            self.let_go_of_image(name);
        }
        match which {
            KeptImagesToLetGo::NotShownInTheLastFrame => self.forget_layers_with_no_image(),
            KeptImagesToLetGo::All => {
                let mut shown: Vec<_> = (self.images())
                    .map(|(name, kept)| (kept.last_shown, name))
                    .collect();
                shown.sort_by_key(|(last_shown, _)| *last_shown);
                self.let_go.extend(shown.into_iter().map(|(_, name)| name));
                self.layers.clear();
            }
        }
    }

    pub(super) const fn takes_in_to_show_kept(&mut self, kept: &KeptImage) -> bool {
        kept.was_shown_in(self.frame) || self.bytes.takes_in_to_show(kept.bytes)
    }

    pub(super) fn forget_replaced(&mut self, replaced: &KeptPieces) {
        for (_, _, image) in replaced.images() {
            self.forget_replaced_image(image);
        }
    }

    pub(super) const fn forget_replaced_image(&mut self, replaced: &KeptImage) {
        if replaced.was_shown_in(self.frame - 1) {
            self.bytes.forget_shown_before(replaced.bytes);
        }
    }

    fn not_shown_in_order_of_letting_go(&self) -> Vec<(KeptImageName, usize)> {
        let mut order: Vec<_> = (self.images())
            .filter(|(_, kept)| !kept.was_shown_in(self.frame))
            .map(|(name, kept)| (self.place_in_order(name, kept), name, kept.bytes))
            .collect();
        order.sort_by(|(one, ..), (other, ..)| one.cmp(other));
        (order.into_iter())
            .map(|(_, name, bytes)| (name, bytes))
            .collect()
    }

    fn place_in_order(&self, name: KeptImageName, kept: &KeptImage) -> PlaceInOrderOfLettingGo {
        let distance = match (self.layers.get(&name.layer_key), name.band) {
            (Some(layer), Some(band)) => layer.pieces.distance_of_band(name.piece, band),
            _ => 0,
        };
        PlaceInOrderOfLettingGo {
            last_wanted_in_frame: kept.last_wanted_in_frame,
            farthest_first: Reverse(distance),
            last_in_frame_first: Reverse(kept.last_shown),
            layer_key: name.layer_key,
            piece: name.piece,
            band: name.band,
        }
    }

    fn let_go_of_image(&mut self, name: KeptImageName) {
        if let Some(layer) = self.layers.get_mut(&name.layer_key)
            && layer.pieces.let_go(name.piece, name.band)
        {
            self.let_go.push(name);
        }
    }

    fn forget_layers_with_no_image(&mut self) {
        let frame = self.frame;
        self.layers.retain(|_, layer| {
            layer.composed_in_frame == frame || layer.pieces.images().next().is_some()
        });
    }
}

impl KeptPieces {
    fn distance_of_band(&self, piece: usize, band: i32) -> i32 {
        match self {
            Self::Whole(_) => 0,
            Self::Bands(bands) => bands.distance_from_what_shows(piece, band),
        }
    }

    fn let_go(&mut self, piece: usize, band: Option<i32>) -> bool {
        match (self, band) {
            (Self::Whole(images), None) => images[piece].let_go(),
            (Self::Bands(bands), Some(band)) => bands.let_go(piece, band),
            _ => false,
        }
    }
}

impl PieceImage {
    /// Lets go of the kept image, and says whether there was one.
    pub fn let_go(&mut self) -> bool {
        let Self::Kept(kept) = self else {
            return false;
        };
        *self = Self::NotDrawnYet(kept.bounds());
        true
    }
}

impl KeptImage {
    /// Where the image lies in the layer, in device pixels.
    pub fn bounds(&self) -> IRect {
        IRect::from_pt_size((self.left, self.top), self.image.dimensions())
    }
}

/// How many bytes the pixels of an image with these `bounds` take: none where there is nothing to draw.
pub fn bytes_inside(bounds: Option<IRect>) -> usize {
    bounds.map_or(0, |bounds| bytes_of(bounds.size()))
}

fn bytes_of(size: ISize) -> usize {
    let length = |length: i32| usize::try_from(length).unwrap_or(0);
    length(size.width) * length(size.height) * BYTES_IN_A_PIXEL
}
