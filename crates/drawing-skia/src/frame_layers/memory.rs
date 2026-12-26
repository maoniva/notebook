use std::cmp::Reverse;

use drawing::KeptImagesToLetGo;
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

    /// Whether the frame can keep one more image of `bytes` that shows. Once it cannot, it keeps no other after it.
    pub const fn has_room_to_show(&mut self, bytes: usize) -> bool {
        self.limit_reached |= self.shown + bytes > self.limit;
        !self.limit_reached
    }

    pub const fn show(&mut self, bytes: usize, shown_in_frame_before: bool) {
        self.shown += bytes;
        if !shown_in_frame_before {
            self.newly_shown += bytes;
        }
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

    /// Takes the next drawing as a further stretch of the frame the last one drew.
    pub const fn go_on_with_the_frame(&mut self) {
        self.goes_on_with_the_frame = true;
    }

    /// Starts drawing a frame of `size` device pixels, or a further stretch of one.
    pub fn start_drawing(&mut self, size: ISize) {
        if !std::mem::take(&mut self.goes_on_with_the_frame) || self.frame == 0 {
            self.frame += 1;
            self.bytes.start_frame();
        }
        self.drawing += 1;
        self.images_shown_in_drawing = 0;
        self.drawn_ahead = None;
        self.let_go.clear();
        self.bytes.limit = usize::from(self.memory_limit.screens) * bytes_of(size);
    }

    /// Lets go of kept images until those left are within the memory limit, and of none the frame has shown.
    pub fn stay_within_the_limit(&mut self) {
        let mut kept = self.bytes_kept();
        if kept <= self.bytes.limit {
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
        if let Some(layer) = self.layers.get_mut(&name.layer_key) {
            layer.pieces.let_go(name.piece, name.band);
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

    fn let_go(&mut self, piece: usize, band: Option<i32>) {
        match (self, band) {
            (Self::Whole(images), None) => images[piece].let_go(),
            (Self::Bands(bands), Some(band)) => bands.let_go(piece, band),
            _ => {}
        }
    }
}

impl PieceImage {
    pub fn let_go(&mut self) {
        if let Self::Kept(kept) = self {
            *self = Self::NotDrawnYet(kept.bounds());
        }
    }
}

impl KeptImage {
    /// Where the image lies in the layer, in device pixels.
    pub fn bounds(&self) -> IRect {
        IRect::from_pt_size((self.left, self.top), self.image.dimensions())
    }
}

/// How many bytes the pixels of an image of `size` take.
pub fn bytes_of(size: ISize) -> usize {
    let length = |length: i32| usize::try_from(length).unwrap_or(0);
    length(size.width) * length(size.height) * BYTES_IN_A_PIXEL
}
