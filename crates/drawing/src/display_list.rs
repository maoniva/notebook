use std::sync::Arc;

use geometry::{Point, Rect, Scaling, Turn, Vector};

use crate::platform_view_slot::slots_held;
use crate::{Colour, FontData, PlatformViewSlot};

/// What to draw, in order from back to front, in pixels that do not depend on the screen's density.
///
/// A clone shares its items with the list it was cloned from until an item is added to either.
#[derive(Clone, Debug, Default)]
pub struct DisplayList {
    items: Option<Arc<Vec<DisplayItem>>>,
    holds_slot: bool,
    holds_layer_group_with_slot: bool,
    holds_layer_group: bool,
}

impl PartialEq for DisplayList {
    fn eq(&self, other: &Self) -> bool {
        let shares_items = (self.items.as_ref())
            .zip(other.items.as_ref())
            .is_some_and(|(own, others)| Arc::ptr_eq(own, others));
        shares_items || self.items() == other.items()
    }
}

impl DisplayList {
    /// A display list that draws nothing.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            items: None,
            holds_slot: false,
            holds_layer_group_with_slot: false,
            holds_layer_group: false,
        }
    }

    /// The same items, each drawn `by` away from where it was.
    #[must_use]
    pub fn moved_by(self, by: Vector) -> Self {
        Self {
            items: self.items.map(|items| {
                let moved = Arc::unwrap_or_clone(items)
                    .into_iter()
                    .map(|item| item.moved_by(by));
                Arc::new(moved.collect())
            }),
            ..self
        }
    }

    /// Adds an item in front of everything already in the list.
    ///
    /// # Panics
    ///
    /// In debug builds, when the item holds a platform view slot inside a group that is scaled, turned or faded, or
    /// inside a layer group that would not be at the top level of the list.
    pub fn push(&mut self, item: DisplayItem) {
        let held = slots_held(&item);
        self.holds_slot |= held.slot;
        self.holds_layer_group_with_slot |= held.layer_group_with_slot;
        self.holds_layer_group |= holds_layer_group(&item);
        Arc::make_mut(self.items.get_or_insert_default()).push(item);
    }

    /// Makes room for `more` items at once, for a list whose length to come is known.
    pub fn make_room_for(&mut self, more: usize) {
        if more == 0 {
            return;
        }
        if let Some(items) = self.items.as_mut().and_then(Arc::get_mut) {
            items.reserve(more);
        } else {
            let mut items = Vec::with_capacity(self.items().len() + more);
            items.extend_from_slice(self.items());
            self.items = Some(Arc::new(items));
        }
    }

    /// Adds `other`'s items in front of everything already in the list, sharing them when the list is empty.
    pub fn push_all_of(&mut self, other: &Self) {
        if self.items().is_empty() {
            self.clone_from(other);
            return;
        }
        for item in other.items() {
            self.push(item.clone());
        }
    }

    /// Whether a platform view slot is among the items, or inside any of them.
    #[must_use]
    pub const fn holds_slot(&self) -> bool {
        self.holds_slot
    }

    pub(crate) const fn holds_layer_group_with_slot(&self) -> bool {
        self.holds_layer_group_with_slot
    }

    /// Whether a layer group is among the items, or inside any of them.
    #[must_use]
    pub const fn holds_layer_group(&self) -> bool {
        self.holds_layer_group
    }

    /// The items, from back to front.
    #[must_use]
    pub fn items(&self) -> &[DisplayItem] {
        self.items.as_ref().map_or(&[], |items| items)
    }

    /// The items, from back to front, to be moved elsewhere.
    #[must_use]
    pub fn into_items(self) -> Vec<DisplayItem> {
        self.items.map_or_else(Vec::new, Arc::unwrap_or_clone)
    }
}

const fn holds_layer_group(item: &DisplayItem) -> bool {
    match item {
        DisplayItem::Clip { items, .. } => items.holds_layer_group(),
        DisplayItem::Group(group) => group.layer.is_some() || group.items.holds_layer_group(),
        _ => false,
    }
}

/// One thing a display list draws.
#[derive(Clone, Debug, PartialEq)]
pub enum DisplayItem {
    /// A rectangle filled with one colour.
    FillRect {
        /// Where the rectangle is.
        rect: Rect,
        /// The colour it is filled with.
        colour: Colour,
    },
    /// A rectangle filled with one colour at its top edge that fades evenly to clear at its bottom edge, as the
    /// paper fades the notes out under a phone's status bar.
    FillRectFadingDown {
        /// Where the rectangle is.
        rect: Rect,
        /// The colour at its top edge.
        colour: Colour,
    },
    /// A rectangle clear at its top edge that fades evenly to one colour at its bottom edge, as the paper fades a
    /// phone's note list out over its home indicator.
    FillRectFadingUp {
        /// Where the rectangle is.
        rect: Rect,
        /// The colour at its bottom edge.
        colour: Colour,
    },
    /// A rectangle with its corners rounded to quarter circles, filled with one colour.
    FillRoundedRect {
        /// Where the rectangle is, corners and all.
        rect: Rect,
        /// The radius of each corner's quarter circle, at most half the rectangle's shorter side.
        corner_radius: f32,
        /// The colour it is filled with.
        colour: Colour,
    },
    /// The soft shadow a rectangle with its corners rounded to quarter circles casts, drawn only outside the
    /// rectangle.
    RoundedRectShadow(RoundedRectShadow),
    /// Glyphs from one font, at one size, in one colour.
    GlyphRun(GlyphRun),
    /// A path's line drawn with a pen of one width, with round ends and round corners, in one colour.
    StrokePath {
        /// The line the pen follows.
        path: Path,
        /// How wide the pen is.
        width: f32,
        /// The colour it draws in.
        colour: Colour,
    },
    /// All that a path encloses, filled with one colour. A piece of the path that ends away from its start is closed by
    /// a straight line.
    FillPath {
        /// The outline of what is filled.
        path: Path,
        /// The colour it is filled with.
        colour: Colour,
    },
    /// Items drawn only inside a rectangle whose corners are rounded to quarter circles.
    Clip {
        /// Where the rectangle is, corners and all.
        rect: Rect,
        /// The radius of each corner's quarter circle, at most half the rectangle's shorter side.
        corner_radius: f32,
        /// What is drawn inside it, from back to front.
        items: DisplayList,
    },
    /// Items in coordinates of their own, drawn moved, scaled, turned and faded together, and kept as one image
    /// by a renderer that keeps layers when the group is a layer group.
    Group(Group),
    /// Where a view of the platform's goes, which the renderer draws nothing for: a host lays the view there, over
    /// what is drawn before the slot and under what is drawn after it.
    PlatformViewSlot(PlatformViewSlot),
}

impl DisplayItem {
    /// The item drawn `by` further right and down, with every item it holds: a group's own coordinates move with its
    /// offset, so its items stay as they are.
    #[must_use]
    pub fn moved_by(self, by: Vector) -> Self {
        let rect_moved = |rect: Rect| Rect::new(rect.origin.moved_by(by), rect.size);
        match self {
            Self::FillRect { rect, colour } => Self::FillRect {
                rect: rect_moved(rect),
                colour,
            },
            Self::FillRectFadingDown { rect, colour } => Self::FillRectFadingDown {
                rect: rect_moved(rect),
                colour,
            },
            Self::FillRectFadingUp { rect, colour } => Self::FillRectFadingUp {
                rect: rect_moved(rect),
                colour,
            },
            Self::FillRoundedRect {
                rect,
                corner_radius,
                colour,
            } => Self::FillRoundedRect {
                rect: rect_moved(rect),
                corner_radius,
                colour,
            },
            Self::RoundedRectShadow(shadow) => Self::RoundedRectShadow(RoundedRectShadow {
                rect: rect_moved(shadow.rect),
                ..shadow
            }),
            Self::GlyphRun(run) => Self::GlyphRun(GlyphRun {
                origin: run.origin.moved_by(by),
                ..run
            }),
            Self::StrokePath {
                path,
                width,
                colour,
            } => Self::StrokePath {
                path: path.moved_by(by),
                width,
                colour,
            },
            Self::FillPath { path, colour } => Self::FillPath {
                path: path.moved_by(by),
                colour,
            },
            Self::Clip {
                rect,
                corner_radius,
                items,
            } => Self::Clip {
                rect: rect_moved(rect),
                corner_radius,
                items: items.moved_by(by),
            },
            Self::Group(group) => Self::Group(Group {
                offset: group.offset.plus(by),
                ..group
            }),
            Self::PlatformViewSlot(slot) => Self::PlatformViewSlot(slot.moved_by(by)),
        }
    }
}

/// Items in coordinates of their own, drawn moved, scaled, turned and faded together. Groups nest.
///
/// A point of the group's own coordinates is turned about the turn's point, then scaled about the scaling's point,
/// both points in the group's own coordinates, then moved by the offset into the coordinates of what holds the group.
/// The items are drawn together as one picture, which is laid over what is behind it at the group's opacity: where
/// they overlap, they cover one another as they do unfaded. Every shape, glyph, clip and shadow among them, its blur
/// included, is drawn as it would be at the scaled size.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    /// Where the group's own origin sits in the coordinates of what holds it.
    pub offset: Vector,
    /// The point the items are scaled about, and by how much.
    pub scaling: Scaling,
    /// The point the items are turned about, and how far.
    pub turn: Turn,
    /// How much of the picture shows: from 0 for none of it to 255 for all of it.
    pub opacity: u8,
    /// What makes the group a layer group, which a renderer may keep as one image: `None` for a group that is only
    /// drawn moved, scaled, turned or faded.
    pub layer: Option<Layer>,
    /// What is drawn, from back to front, in the group's own coordinates.
    pub items: DisplayList,
}

impl Group {
    /// A group that draws `items` where they are, at their size, unturned and unfaded, and is no layer group.
    #[must_use]
    pub const fn new(items: DisplayList) -> Self {
        Self {
            offset: Vector::new(0.0, 0.0),
            scaling: Scaling::NONE,
            turn: Turn::NONE,
            opacity: u8::MAX,
            layer: None,
            items,
        }
    }

    /// The group with its own origin at `offset` in the coordinates of what holds it.
    #[must_use]
    pub const fn moved(mut self, offset: Vector) -> Self {
        self.offset = offset;
        self
    }

    /// The group with its items scaled by `scaling`.
    #[must_use]
    pub const fn scaled(mut self, scaling: Scaling) -> Self {
        self.scaling = scaling;
        self
    }

    /// The group with its items turned by `turn`.
    #[must_use]
    pub const fn turned(mut self, turn: Turn) -> Self {
        self.turn = turn;
        self
    }

    /// The group laid over what is behind it at `opacity`, from 0 for none of it to 255 for all of it.
    #[must_use]
    pub const fn faded(mut self, opacity: u8) -> Self {
        self.opacity = opacity;
        self
    }

    /// The group as a layer group, with `layer`'s key, content number and covered rectangle.
    #[must_use]
    pub const fn layered(mut self, layer: Layer) -> Self {
        self.layer = Some(layer);
        self
    }
}

/// What makes a group a layer group, which a renderer may keep as one image and draw again from it.
///
/// A renderer that keeps no layers draws a layer group exactly as the plain group with the same items.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layer {
    /// A number the same on every frame for the same layer group, and unique within a frame. The part of a layer group
    /// that lies in a later stretch of a list split at its slots has a key of its own
    /// ([`SplitAtSlots`](crate::SplitAtSlots)).
    pub key: u64,
    /// A number that changes only when the layer group's content changes: the same key with the same content number
    /// promises the same content, of which the items may draw another part as the covered rectangle moves. Inside both
    /// covered rectangles every pixel is then the same, so an item that comes or goes outside one of them and whose
    /// ink reaches inside both, such as a shadow, changes the number. That of a part of a group split at its slots also changes when the slots around it come to lie between other items.
    pub content_number: u64,
    /// The rectangle the group's items cover, in the group's own coordinates, which may be larger than what shows.
    pub covered: Rect,
}

/// A line made of straight and curved pieces, each starting where the one before ends.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Path {
    steps: Vec<PathStep>,
}

impl Path {
    /// The path these steps make, in order.
    #[must_use]
    pub const fn new(steps: Vec<PathStep>) -> Self {
        Self { steps }
    }

    /// Its steps, in order.
    #[must_use]
    pub fn steps(&self) -> &[PathStep] {
        &self.steps
    }

    fn moved_by(self, by: Vector) -> Self {
        let steps = self
            .steps
            .into_iter()
            .map(|step| match step {
                PathStep::MoveTo(to) => PathStep::MoveTo(to.moved_by(by)),
                PathStep::LineTo(to) => PathStep::LineTo(to.moved_by(by)),
                PathStep::CubicTo(first, second, to) => {
                    PathStep::CubicTo(first.moved_by(by), second.moved_by(by), to.moved_by(by))
                }
            })
            .collect();
        Self { steps }
    }
}

/// One step of a path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PathStep {
    /// Lifts the pen and puts it down at a point, starting a new piece of line.
    MoveTo(Point),
    /// A straight line to a point.
    LineTo(Point),
    /// A cubic Bézier curve to the last point, pulled towards the first two.
    CubicTo(Point, Point, Point),
}

/// The soft shadow a rectangle with its corners rounded to quarter circles casts, as a floating control's.
///
/// It is the rectangle moved down by `drop`, blurred with a Gaussian of `blur_deviation`, in one colour, and drawn
/// only outside the rectangle itself, so that a see-through fill drawn over the rectangle shows what is behind it
/// with no shadow mixed in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoundedRectShadow {
    /// Where the rectangle casting the shadow is, corners and all.
    pub rect: Rect,
    /// The radius of each corner's quarter circle, at most half the rectangle's shorter side.
    pub corner_radius: f32,
    /// How far below the rectangle its shadow falls.
    pub drop: f32,
    /// The standard deviation of the blur, how far the shadow's edge spreads as it fades: it is all but clear three
    /// times this far out.
    pub blur_deviation: f32,
    /// The colour where the shadow is deepest.
    pub colour: Colour,
}

/// Glyphs from one font, at one size, in one colour.
#[derive(Clone, Debug, PartialEq)]
pub struct GlyphRun {
    /// The font the glyphs come from.
    pub font: FontData,
    /// The font size, in pixels per em.
    pub font_size: f32,
    /// Where the font's variation axes are set, such as its weight, normalized as OpenType defines it in units of
    /// 1/16384. Empty means every axis at its default.
    pub normalized_coords: Vec<i16>,
    /// The colour the glyphs are filled with.
    pub colour: Colour,
    /// The point the glyphs' places are measured from.
    pub origin: Point,
    /// The glyphs, which a clone shares.
    pub glyphs: Arc<[Glyph]>,
    /// What the run belongs to, as a number the code that drew it chose, such as a block's id, so that a reader of
    /// the display list can tie the run to it where its place alone cannot: `None` for a run that names nothing. A
    /// renderer ignores it.
    pub label: Option<u128>,
}

/// One glyph of a glyph run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glyph {
    /// The glyph's number in its font. It is not a character.
    pub id: u32,
    /// Where the glyph's origin sits on its baseline, measured from the run's origin.
    pub place: Point,
}
