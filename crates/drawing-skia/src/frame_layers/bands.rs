use std::collections::BTreeMap;
use std::ops::Range;

use geometry::{Rect, Scale, pixels_from_whole, whole_pixels_at_least, whole_pixels_at_most};
use skia_safe::{IRect, ISize};

use super::{KeptImage, PieceImage};

const BAND_LENGTH: f32 = 256.0;
const LARGEST_DISTANCE_FROM_WHOLE: f32 = 1.0 / 256.0;

/// How the bands of a layer larger than the frame lie: along the axis the layer is larger in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BandsLie {
    OneBelowAnother,
    SideBySide,
}

impl BandsLie {
    /// How the bands of a layer that covers `covered` lie in a frame of `frame_size` device pixels, or `None` for a
    /// layer no larger than the frame, which is kept whole. One larger both ways has bands along its height.
    pub fn in_layer_covering(covered: Rect, scale: Scale, frame_size: ISize) -> Option<Self> {
        let larger = |length: f32, frame_length: i32| {
            (length * scale.0).round() > pixels_from_whole(frame_length)
        };
        if larger(covered.size.height, frame_size.height) {
            Some(Self::OneBelowAnother)
        } else if larger(covered.size.width, frame_size.width) {
            Some(Self::SideBySide)
        } else {
            None
        }
    }

    pub const fn length_of(self, rect: IRect) -> Range<i32> {
        match self {
            Self::OneBelowAnother => rect.top..rect.bottom,
            Self::SideBySide => rect.left..rect.right,
        }
    }

    /// The part of the layer that is `along` its bands and as far across them as `across` is.
    pub const fn part(self, along: &Range<i32>, across: IRect) -> IRect {
        match self {
            Self::OneBelowAnother => IRect::new(across.left, along.start, across.right, along.end),
            Self::SideBySide => IRect::new(along.start, across.top, along.end, across.bottom),
        }
    }
}

/// A layer piece of a layer larger than the frame: the bands of it drawn so far, by their numbers, fixed in the
/// layer's own coordinates. Every rectangle is in device pixels counted from the layer's origin.
pub struct BandedPiece {
    lie: BandsLie,
    scale: Scale,
    covered: IRect,
    ink: Option<IRect>,
    bands: BTreeMap<i32, Band>,
}

struct Band {
    layer_covered: IRect,
    image: PieceImage,
}

impl BandedPiece {
    pub const fn new(lie: BandsLie, scale: Scale, covered: IRect, ink: Option<IRect>) -> Self {
        Self {
            lie,
            scale,
            covered,
            ink,
            bands: BTreeMap::new(),
        }
    }

    /// Takes the piece's `covered` rectangle and `ink` bounds of a frame whose layer covers another rectangle, keeping
    /// every band.
    pub const fn cover(&mut self, covered: IRect, ink: Option<IRect>) {
        self.covered = covered;
        self.ink = ink;
    }

    /// The numbers of the bands that draw something in `part`, from the layer's start to its end.
    pub fn bands_in(&self, part: IRect) -> Vec<i32> {
        let Some(inked) = self.ink.and_then(|ink| IRect::intersect(&ink, &part)) else {
            return Vec::new();
        };
        let inked = self.lie.length_of(inked);
        let length = BAND_LENGTH * self.scale.0;
        let number_at = |place: i32| whole_pixels_at_most(pixels_from_whole(place) / length);
        (number_at(inked.start) - 1..=number_at(inked.end) + 1)
            .filter(|number| {
                let band = self.length_of_band(*number);
                band.start < inked.end && inked.start < band.end
            })
            .collect()
    }

    /// Whether the band `number` has yet to be drawn, or was drawn while the layer covered another part of `part`.
    pub fn lacks(&self, number: i32, part: IRect) -> bool {
        let part_of_band = self.part_of_band(number, part);
        let covered_there =
            |covered: IRect| part_of_band.and_then(|part| IRect::intersect(&part, &covered));
        self.bands
            .get(&number)
            .is_none_or(|band| covered_there(band.layer_covered) != covered_there(self.covered))
    }

    /// What the image of the band `number` holds: the part of the piece's ink in it.
    pub fn image_bounds(&self, number: i32) -> Option<IRect> {
        self.ink.and_then(|ink| self.part_of_band(number, ink))
    }

    pub fn put(&mut self, number: i32, image: PieceImage) {
        let band = Band {
            layer_covered: self.covered,
            image,
        };
        self.bands.insert(number, band);
    }

    /// As [`Self::put`], for a band drawn ahead, which may be one the frame has already shown.
    pub fn put_ahead(&mut self, number: i32, mut image: PieceImage) {
        let last_shown = (self.bands.get(&number))
            .and_then(|band| band.image.kept())
            .and_then(|image| image.last_shown);
        if let PieceImage::Kept(kept) = &mut image {
            kept.last_shown = last_shown;
        }
        self.put(number, image);
    }

    pub fn image_mut(&mut self, number: i32) -> Option<&mut PieceImage> {
        self.bands.get_mut(&number).map(|band| &mut band.image)
    }

    pub fn images(&self) -> impl Iterator<Item = (i32, &KeptImage)> {
        (self.bands.iter()).filter_map(|(number, band)| Some((*number, band.image.kept()?)))
    }

    pub const fn covered(&self) -> IRect {
        self.covered
    }

    fn part_of_band(&self, number: i32, part: IRect) -> Option<IRect> {
        let band = self.lie.part(&self.length_of_band(number), part);
        IRect::intersect(&band, &part)
    }

    fn length_of_band(&self, number: i32) -> Range<i32> {
        let start_of = |number: i32| {
            let place = pixels_from_whole(number) * BAND_LENGTH * self.scale.0;
            whole_pixels_at_most(place.round())
        };
        start_of(number)..start_of(number + 1)
    }
}

/// The whole device pixels that hold `rect`, but for an edge that lies on a whole one within a rounding error.
pub fn whole_device_pixels_holding(rect: skia_safe::Rect) -> IRect {
    IRect::new(
        whole_pixels_at_most(rect.left + LARGEST_DISTANCE_FROM_WHOLE),
        whole_pixels_at_most(rect.top + LARGEST_DISTANCE_FROM_WHOLE),
        whole_pixels_at_least(rect.right - LARGEST_DISTANCE_FROM_WHOLE),
        whole_pixels_at_least(rect.bottom - LARGEST_DISTANCE_FROM_WHOLE),
    )
}
