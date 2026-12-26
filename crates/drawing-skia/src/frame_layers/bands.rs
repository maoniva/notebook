use std::collections::BTreeMap;
use std::ops::Range;

use geometry::{Rect, Scale, pixels_from_whole, whole_pixels_at_least, whole_pixels_at_most};
use skia_safe::{IRect, ISize};

use super::{KeptImage, LARGEST_DISTANCE_FROM_WHOLE, PieceImage};

/// How long each band of a layer larger than the frame is, along the axis the bands lie on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BandLength {
    /// The length in points, a pixel of the display list each: 256 unless a renderer is given another.
    pub points: u16,
}

impl Default for BandLength {
    fn default() -> Self {
        Self { points: 256 }
    }
}

impl BandLength {
    /// A length of `points`, or the renderer's own when it is `None`.
    #[must_use]
    pub fn of_points(points: Option<u16>) -> Self {
        points.map_or_else(Self::default, |points| Self { points })
    }

    fn in_device_pixels(self, scale: Scale) -> f32 {
        f32::from(self.points) * scale.0
    }
}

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

    /// Where `rect` starts along the bands.
    pub const fn start_of(self, rect: skia_safe::Rect) -> f32 {
        match self {
            Self::OneBelowAnother => rect.top,
            Self::SideBySide => rect.left,
        }
    }

    /// From where to where `rect` reaches along the bands.
    pub const fn range_of(self, rect: IRect) -> Range<i32> {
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

/// The layer pieces of a layer larger than the frame, each as the bands of it drawn so far, by their numbers, fixed in
/// the layer's own coordinates. Every rectangle is in device pixels counted from the layer's origin, and what the layer
/// covers may end between two of them.
pub struct PiecesInBands {
    lie: BandsLie,
    band_length: BandLength,
    scale: Scale,
    covered: skia_safe::Rect,
    frame_start_in_layer: Option<f32>,
    pieces: Vec<BandedPiece>,
}

struct BandedPiece {
    ink: Option<IRect>,
    last_showed: Range<i32>,
    bands: BTreeMap<i32, Band>,
}

struct Band {
    layer_covered: skia_safe::Rect,
    piece_ink: Option<IRect>,
    image: PieceImage,
}

impl PiecesInBands {
    /// The pieces with the bounds `ink` of a layer that covers `covered`, with no band drawn yet.
    pub fn new(
        lie: BandsLie,
        band_length: BandLength,
        scale: Scale,
        covered: skia_safe::Rect,
        ink: Vec<Option<IRect>>,
    ) -> Self {
        let pieces = (ink.into_iter())
            .map(|ink| BandedPiece {
                ink,
                last_showed: 0..0,
                bands: BTreeMap::new(),
            })
            .collect();
        Self {
            lie,
            band_length,
            scale,
            covered,
            frame_start_in_layer: None,
            pieces,
        }
    }

    /// Takes the `covered` rectangle and the `ink` bounds of the same pieces in a frame whose layer covers another
    /// rectangle, keeping every band.
    pub fn cover(&mut self, covered: skia_safe::Rect, ink: Vec<Option<IRect>>) {
        self.covered = covered;
        for (piece, ink) in self.pieces.iter_mut().zip(ink) {
            piece.ink = ink;
        }
    }

    pub const fn lie(&self) -> BandsLie {
        self.lie
    }

    /// Takes where the frame starts along the bands from `before`, the pieces kept until now, if their bands lie the
    /// same way at the same scale.
    pub fn go_on_from(&mut self, before: &Self) {
        if before.lie == self.lie && before.scale == self.scale {
            self.frame_start_in_layer = before.frame_start_in_layer;
        }
    }

    /// How far along the bands the frame, which now starts at `start` in the layer, moved since it was last told.
    pub fn move_frame_to(&mut self, start: f32) -> f32 {
        (self.frame_start_in_layer.replace(start)).map_or(0.0, |last| start - last)
    }

    /// The numbers of the bands of `piece` that draw something in `part`, from the layer's start to its end.
    pub fn bands_in(&self, piece: usize, part: IRect) -> Vec<i32> {
        let ink = self.pieces[piece].ink;
        let Some(inked) = ink.and_then(|ink| IRect::intersect(&ink, &part)) else {
            return Vec::new();
        };
        let inked = self.lie.range_of(inked);
        let length = self.band_length.in_device_pixels(self.scale);
        let number_at = |place: i32| whole_pixels_at_most(pixels_from_whole(place) / length);
        (number_at(inked.start) - 1..=number_at(inked.end) + 1)
            .filter(|number| {
                let band = self.range_of_band(*number);
                band.start < inked.end && inked.start < band.end
            })
            .collect()
    }

    /// Whether the band `number` of `piece` has yet to be drawn, or may hold something else in `part` than it would
    /// if drawn now. Its layer's content number promises the same only inside what the layer covered then and covers now.
    pub fn must_be_drawn(&self, piece: usize, number: i32, part: IRect) -> bool {
        let banded = &self.pieces[piece];
        let Some(band) = banded.bands.get(&number) else {
            return true;
        };
        if band.layer_covered == self.covered {
            return false;
        }
        let same_as_now = IRect::intersect(
            &whole_device_pixels_inside(band.layer_covered),
            &whole_device_pixels_inside(self.covered),
        );
        let part_of_band = self.part_of_band(number, part);
        [band.piece_ink, banded.ink]
            .into_iter()
            .filter_map(|ink| IRect::intersect(&ink?, &part_of_band?))
            .any(|inked| IRect::intersect(&inked, &same_as_now.unwrap_or_default()) != Some(inked))
    }

    /// The piece and the number of the band nearest to what shows that draws something in the covered part of `ahead`
    /// and must be drawn for it, where `ahead` lies `towards_the_end` of what shows or towards the start.
    pub fn nearest_to_draw(&self, ahead: IRect, towards_the_end: bool) -> Option<(usize, i32)> {
        let ahead = IRect::intersect(&ahead, &whole_device_pixels_holding(self.covered))?;
        (0..self.pieces.len())
            .flat_map(|piece| {
                let bands = self.bands_in(piece, ahead).into_iter();
                bands.map(move |number| (piece, number))
            })
            .filter(|(piece, number)| self.must_be_drawn(*piece, *number, ahead))
            .min_by_key(|(_, number)| if towards_the_end { *number } else { -*number })
    }

    /// Takes that the part `shown` of `piece` shows now.
    pub fn show_part(&mut self, piece: usize, shown: IRect) {
        self.pieces[piece].last_showed = self.lie.range_of(shown);
    }

    /// How far the band `number` of `piece` lies from the part of the piece that last showed, in device pixels.
    pub fn distance_from_what_shows(&self, piece: usize, number: i32) -> i32 {
        let band = self.range_of_band(number);
        let showed = &self.pieces[piece].last_showed;
        (band.start.saturating_sub(showed.end))
            .max(showed.start.saturating_sub(band.end))
            .max(0)
    }

    /// Lets go of the band `number` of `piece`, which is then drawn again when it shows, and says whether it held a
    /// kept image.
    pub fn let_go(&mut self, piece: usize, number: i32) -> bool {
        (self.pieces[piece].bands.remove(&number)).is_some_and(|band| band.image.kept().is_some())
    }

    /// The kept images that draw something in the covered part of `ahead` and need not be drawn for it, those before
    /// `until` where the bands are counted `towards_the_end` or towards the start.
    pub fn held_ahead(
        &mut self,
        ahead: IRect,
        towards_the_end: bool,
        until: Option<i32>,
    ) -> impl Iterator<Item = &mut KeptImage> {
        let nearer = |number: i32| match until {
            None => true,
            Some(until) if towards_the_end => number < until,
            Some(until) => number > until,
        };
        let ahead = IRect::intersect(&ahead, &whole_device_pixels_holding(self.covered));
        let held: Vec<Vec<i32>> = (0..self.pieces.len())
            .map(|piece| {
                let mut numbers = ahead.map_or_else(Vec::new, |ahead| self.bands_in(piece, ahead));
                numbers.retain(|number| {
                    nearer(*number)
                        && ahead.is_some_and(|ahead| !self.must_be_drawn(piece, *number, ahead))
                });
                numbers
            })
            .collect();
        (self.pieces.iter_mut().zip(held)).flat_map(|(piece, held)| {
            (piece.bands.iter_mut())
                .filter(move |(number, _)| held.contains(number))
                .filter_map(|(_, band)| band.image.kept_mut())
        })
    }

    /// What the image of the band `number` of `piece` holds: the part of the piece's ink in it.
    pub fn image_bounds(&self, piece: usize, number: i32) -> Option<IRect> {
        (self.pieces[piece].ink).and_then(|ink| self.part_of_band(number, ink))
    }

    /// Keeps `image` as the band `number` of `piece`, already shown in the frame it is drawn in if the image it replaces
    /// was.
    pub fn put(&mut self, piece: usize, number: i32, mut image: PieceImage) {
        let last_shown = (self.image(piece, number))
            .and_then(PieceImage::kept)
            .and_then(|image| image.last_shown);
        if let PieceImage::Kept(kept) = &mut image {
            kept.last_shown = last_shown.filter(|shown| shown.frame == kept.last_wanted_in_frame);
        }
        let banded = &mut self.pieces[piece];
        let band = Band {
            layer_covered: self.covered,
            piece_ink: banded.ink,
            image,
        };
        banded.bands.insert(number, band);
    }

    pub fn image(&self, piece: usize, number: i32) -> Option<&PieceImage> {
        (self.pieces[piece].bands.get(&number)).map(|band| &band.image)
    }

    pub fn image_mut(&mut self, piece: usize, number: i32) -> Option<&mut PieceImage> {
        (self.pieces[piece].bands.get_mut(&number)).map(|band| &mut band.image)
    }

    /// Every kept image, each with its piece's number and its own.
    pub fn images(&self) -> impl Iterator<Item = (usize, i32, &KeptImage)> {
        (self.pieces.iter().enumerate()).flat_map(|(piece, banded)| {
            (banded.bands.iter())
                .filter_map(move |(number, band)| Some((piece, *number, band.image.kept()?)))
        })
    }

    fn part_of_band(&self, number: i32, part: IRect) -> Option<IRect> {
        let band = self.lie.part(&self.range_of_band(number), part);
        IRect::intersect(&band, &part)
    }

    fn range_of_band(&self, number: i32) -> Range<i32> {
        let length = self.band_length.in_device_pixels(self.scale);
        let start_of = |number: i32| {
            let place = pixels_from_whole(number) * length;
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

fn whole_device_pixels_inside(rect: skia_safe::Rect) -> IRect {
    IRect::new(
        whole_pixels_at_least(rect.left - LARGEST_DISTANCE_FROM_WHOLE),
        whole_pixels_at_least(rect.top - LARGEST_DISTANCE_FROM_WHOLE),
        whole_pixels_at_most(rect.right + LARGEST_DISTANCE_FROM_WHOLE),
        whole_pixels_at_most(rect.bottom + LARGEST_DISTANCE_FROM_WHOLE),
    )
}
