use std::collections::BTreeSet;

use drawing::{
    DisplayItem, DisplayList, HASH_OF_NO_STEPS, Layer, hash_after_index, hash_after_row,
};
use geometry::{Edges, Point, Rect, Scaling, Size, Turn, Vector};
use host_contract::AppArea;

use crate::view_tree::leaf::LeafIdentity;

/// Which kind of part a view's layer is, by which [`LayersOff`] turns layers off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerKind {
    /// The whole tree, declared by the kit's app.
    Root,
    /// The content of a scrolled list or of a scroll view.
    ScrolledContent,
    /// The content of a leaf that draws a long surface of its own.
    LeafContent,
    /// One of the panes panned between, or a side panel or the middle part beside it.
    Pane,
    /// Whatever is inside a running animation.
    Animation,
    /// A view mounted away from the view that opened it, laid out on top of everything, such as a menu or a dialog.
    Overlay,
}

impl LayerKind {
    const fn bit(self) -> u8 {
        match self {
            Self::Root => 1,
            Self::ScrolledContent => 1 << 1,
            Self::LeafContent => 1 << 2,
            Self::Pane => 1 << 3,
            Self::Animation => 1 << 4,
            Self::Overlay => 1 << 5,
        }
    }
}

/// The kinds of layer that are off: a view of one draws its group with no key, into the layer around it, where what it
/// draws counts (`docs/design/frame-layers.md`, "The two switches").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayersOff {
    kinds: u8,
}

impl Default for LayersOff {
    fn default() -> Self {
        Self::TAKEN_OFF
    }
}

impl LayersOff {
    /// The kinds the kit has taken off its list, since a measured scenario of frame layers was slower with them
    /// (`docs/architecture.md`, "Frame layers"). An app has these off unless it is given others.
    pub const TAKEN_OFF: Self = Self::of(&[
        LayerKind::Root,
        LayerKind::ScrolledContent,
        LayerKind::LeafContent,
        LayerKind::Pane,
    ]);
    /// Every kind is on.
    pub const NONE: Self = Self { kinds: 0 };
    /// Every kind is off, so a frame holds no layer group.
    pub const EVERY_KIND: Self = Self { kinds: u8::MAX };

    /// The kinds `kinds` are off, and every other is on.
    #[must_use]
    pub const fn of(kinds: &[LayerKind]) -> Self {
        let mut off = 0;
        let mut left = kinds;
        while let [kind, rest @ ..] = left {
            off |= kind.bit();
            left = rest;
        }
        Self { kinds: off }
    }

    /// These kinds off, and `kinds` too.
    #[must_use]
    pub const fn and(self, kinds: &[LayerKind]) -> Self {
        Self {
            kinds: self.kinds | Self::of(kinds).kinds,
        }
    }

    /// These kinds off, but for `kinds`, which are on.
    #[must_use]
    pub const fn but(self, kinds: &[LayerKind]) -> Self {
        Self {
            kinds: self.kinds & !Self::of(kinds).kinds,
        }
    }

    /// Whether the kind `kind` is off.
    #[must_use]
    pub const fn holds(self, kind: LayerKind) -> bool {
        self.kinds & kind.bit() != 0
    }
}

/// How a view's group is moved, scaled, turned and faded, worked out apart from its drawing, so that a move, a fade
/// or a scroll changes the group and never the content number of the layer the view is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GroupNumbers {
    /// How far the view is moved from its laid-out place, its children and where it takes the pointer with it.
    pub offset: Vector,
    /// How far the content of the view's leaf is moved from the view's corner, with the view's rectangle left where it
    /// is, for a leaf that shows part of a content longer than its view. The leaf's drawing and what it says it covers
    /// ([`crate::Leaf::drawn_content`]) are in the content's coordinates; what it takes and answers stay in the view's.
    /// Such a view draws nothing around its leaf and holds no views.
    pub content_offset: Vector,
    /// The point its items are scaled about, and by how much.
    pub scaling: Scaling,
    /// The point its items are turned about, and how far.
    pub turn: Turn,
    /// How much of it shows: from 0 for none of it to 255 for all of it.
    pub opacity: u8,
}

impl GroupNumbers {
    /// A group drawn at its laid-out place, at its size, unturned and unfaded.
    pub const NONE: Self = Self {
        offset: Vector::new(0.0, 0.0),
        content_offset: Vector::new(0.0, 0.0),
        scaling: Scaling::NONE,
        turn: Turn::NONE,
        opacity: u8::MAX,
    };

    pub(crate) fn moves_content(&self) -> bool {
        self.content_offset != Self::NONE.content_offset
    }
}

/// A view's group numbers now, and how far its motion or a drag has it from where it comes to rest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MovingGroupNumbers {
    pub now: GroupNumbers,
    pub offset_from_rest: Vector,
}

impl MovingGroupNumbers {
    /// The numbers of a group drawn at its laid-out place, at rest.
    pub const NONE: Self = Self::at_rest(GroupNumbers::NONE);

    /// Numbers that no motion takes anywhere.
    pub const fn at_rest(now: GroupNumbers) -> Self {
        Self {
            now,
            offset_from_rest: Vector::new(0.0, 0.0),
        }
    }

    /// The numbers `now` of a group on its way to `rest`.
    pub const fn on_the_way_to(rest: GroupNumbers, now: GroupNumbers) -> Self {
        Self {
            now,
            offset_from_rest: now.offset.plus(rest.offset.reversed()),
        }
    }

    /// The numbers with the group moved by `offset` too, by a motion that comes to rest at no offset.
    pub const fn moved_by_a_motion(mut self, offset: Vector) -> Self {
        self.now.offset = self.now.offset.plus(offset);
        self.offset_from_rest = self.offset_from_rest.plus(offset);
        self
    }
}

/// The path of the child at `child_index` among the children of the view at `parent_path`, as an FNV-1a hash of every
/// step from the root, so that a view made again in the same place has the same path.
pub fn child_path(parent_path: u64, child_index: usize) -> u64 {
    hash_after_index(parent_path, child_index)
}

pub const ROOT_PATH: u64 = HASH_OF_NO_STEPS;

/// The path of the list's row of `key` among the rows of the view at `parent_path`: a step of the row's key, marked
/// apart from a child's place.
pub fn row_path(parent_path: u64, key: u64) -> u64 {
    hash_after_row(parent_path, key)
}

/// What every view's group is drawn with in one frame: the device pixels' scale, the stamp of its last change, the
/// part of the app area that shows, which a scroll view narrows to its own rectangle for its content, the area whose
/// views draw, which is that part widened to the whole of each pane around them that shows in it, and the address of
/// the leaf whose view the slot of the platform's selection views follows, on a host that draws the selection. A pane
/// that holds that slot can be no layer group, so its layer is handed on to the views inside it that do not hold the
/// slot.
///
/// `draws_past_viewport` says whether the nearest scroll view around draws past its viewport, whatever clips lie between:
/// `drawn_area` is cut to those as it is anywhere.
#[derive(Clone, Copy, PartialEq)]
pub struct FrameDrawing {
    pub scale: f32,
    pub scale_stamp: u64,
    pub shown_area: Rect,
    pub drawn_area: Rect,
    pub draws_past_viewport: bool,
    pub selection_views_leaf: Option<LeafIdentity>,
    pub hands_layer_on: bool,
}

impl FrameDrawing {
    /// What the root's group is drawn with in the app area `area`, whose scale last changed at `scale_stamp`, with no
    /// slot for the platform's selection views. On a host that draws the selection the caller names the leaf they
    /// follow.
    pub const fn over_app_area(area: AppArea, scale_stamp: u64) -> Self {
        let whole = Rect::new(Point::new(0.0, 0.0), area.size);
        Self {
            scale: area.scale.0,
            scale_stamp,
            shown_area: whole,
            drawn_area: whole,
            draws_past_viewport: false,
            selection_views_leaf: None,
            hands_layer_on: false,
        }
    }

    /// What the views inside a pane at `pane` are drawn with, but for whether its layer is handed on to them.
    pub fn inside_pane(&self, pane: Rect) -> Self {
        Self {
            drawn_area: drawn_area_inside_pane(self.drawn_area, pane),
            ..*self
        }
    }

    /// What the views inside a layer group are drawn with: no layer goes to them.
    pub const fn inside_layer_group(&self) -> Self {
        self.with_layer_handed_on(false)
    }

    /// This drawing, with the layer of the pane around handed on to the views inside, or kept from them.
    pub const fn with_layer_handed_on(&self, hands_layer_on: bool) -> Self {
        Self {
            hands_layer_on,
            ..*self
        }
    }

    /// What the content of a scroll view at `viewport` is drawn with, where its views draw in `drawn_past_viewport`, or
    /// only in what shows.
    pub fn inside_scroll_view(&self, viewport: Rect, drawn_past_viewport: Option<Rect>) -> Self {
        let clipped = self.inside_clip(viewport);
        Self {
            drawn_area: drawn_past_viewport.unwrap_or(clipped.drawn_area),
            draws_past_viewport: drawn_past_viewport.is_some(),
            ..clipped
        }
    }

    /// What a list's row at `row` is drawn with. Where its list draws past its viewport, all the row's views draw while
    /// any part of it does: one that left in part would otherwise seem to have changed when it comes back whole.
    pub fn for_row(&self, row: Rect) -> Self {
        if !self.draws_past_viewport {
            return *self;
        }
        Self {
            drawn_area: self.drawn_area.union(row),
            ..*self
        }
    }

    /// What the views inside a view at `clip` that clips them are drawn with.
    pub fn inside_clip(&self, clip: Rect) -> Self {
        Self {
            shown_area: self.shown_area.part_inside(clip),
            drawn_area: self.drawn_area.part_inside(clip),
            ..*self
        }
    }
}

/// The area whose views draw inside a pane at `pane`, where `drawn_area` is the one around it: while any of the pane is
/// in that area, the smallest rectangle that holds both, so that a pane that slides draws nothing again as more of it
/// shows.
pub fn drawn_area_inside_pane(drawn_area: Rect, pane: Rect) -> Rect {
    if pane.overlap(drawn_area).is_some() {
        drawn_area.union(pane)
    } else {
        drawn_area
    }
}

/// What some views drawn as part of one layer add up to: the newest stamp they read, and what their items cover, in the
/// layer's own coordinates.
#[derive(Clone, Copy, Default)]
pub struct LayerTotals {
    pub newest_stamp: u64,
    pub covered: Option<Rect>,
}

/// What a view covers otherwise than in the last frame, in its layer's own coordinates.
#[derive(Clone, Copy)]
pub struct CoverChange {
    pub before: Option<Rect>,
    pub now: Option<Rect>,
}

impl CoverChange {
    /// The change of a view at `rect` that draws now and drew nothing in the last frame.
    pub const fn came(rect: Rect) -> Self {
        Self {
            before: None,
            now: Some(rect),
        }
    }

    /// The change of a view at `rect` that drew in the last frame and draws nothing now.
    pub const fn went(rect: Rect) -> Self {
        Self {
            before: Some(rect),
            now: None,
        }
    }

    fn moved_by(self, by: Vector) -> Self {
        let moved = |rect: Option<Rect>| rect.map(|rect| rect.moved_by(by));
        Self {
            before: moved(self.before),
            now: moved(self.now),
        }
    }

    fn differs_inside(self, area: Edges) -> bool {
        let inside = |rect: Option<Rect>| rect.and_then(|rect| rect.edges().overlap(area));
        inside(self.before) != inside(self.now)
    }
}

/// What one layer's views add up to while the frame is drawn: their totals, whose newest stamp is the layer's content
/// number, and what its views cover otherwise than in the last frame.
pub struct LayerContent {
    pub place: Point,
    pub totals: LayerTotals,
    pub cover_changes: Vec<CoverChange>,
}

impl LayerContent {
    pub fn new(place: Point) -> Self {
        Self {
            place,
            totals: LayerTotals::default(),
            cover_changes: Vec::new(),
        }
    }

    pub fn note_stamp(&mut self, stamp: u64) {
        self.totals.newest_stamp = self.totals.newest_stamp.max(stamp);
    }

    pub fn cover(&mut self, rect: Rect) {
        self.totals.covered = Some(
            self.totals
                .covered
                .map_or(rect, |covered| covered.union(rect)),
        );
    }

    /// Adds the totals of a branch of the view tree drawn as part of this layer.
    pub fn take_in_totals(&mut self, totals: LayerTotals) {
        self.note_stamp(totals.newest_stamp);
        if let Some(covered) = totals.covered {
            self.cover(covered);
        }
    }

    /// Adds what is drawn as part of this layer, its corner at `place`, but was added up on its own as `inner`: a layer
    /// declared inside this one that holds a platform view slot, what the root draws, or an overlay drawn in the root's
    /// layer.
    pub fn take_in_layer(&mut self, inner: &Self, place: Point) {
        let from_place = Vector::new(place.x, place.y);
        self.take_in_totals(LayerTotals {
            covered: (inner.totals.covered).map(|covered| covered.moved_by(from_place)),
            ..inner.totals
        });
        (self.cover_changes)
            .extend((inner.cover_changes.iter()).map(|change| change.moved_by(from_place)));
    }

    /// Whether a view came or went, or a leaf drew another part of its content, inside what the layer covers and
    /// covered in the last frame, `covered_before`, where an image kept of the layer would show the difference.
    pub fn differs_inside(&self, covered_before: Option<Rect>) -> bool {
        if self.cover_changes.is_empty() {
            return false;
        }
        let covered_in_both = (self.totals.covered)
            .zip(covered_before)
            .and_then(|(now, before)| now.edges().overlap(before.edges()));
        covered_in_both.is_some_and(|covered| {
            (self.cover_changes.iter()).any(|change| change.differs_inside(covered))
        })
    }

    pub fn covered_rect(&self) -> Rect {
        self.totals
            .covered
            .unwrap_or_else(|| Rect::new(Point::new(0.0, 0.0), Size::new(0.0, 0.0)))
    }
}

/// The root's layer with the overlay at `overlay_path` drawn in it, which holds a platform view slot, or whose kind is
/// off, and so is no layer of its own. `drawn` is all that is drawn in the layer so far: what the root draws, the
/// overlays below and this one. The content number is another for each overlay and for each stamp of that content, so
/// that an overlay that comes, goes or draws other items changes it.
pub fn root_layer_with_overlay(root: Layer, overlay_path: u64, drawn: &LayerContent) -> Layer {
    Layer {
        content_number: hash_after_row(
            hash_after_row(root.content_number, overlay_path),
            drawn.totals.newest_stamp,
        ),
        covered: drawn.covered_rect(),
        ..root
    }
}

fn gather_keys(items: &DisplayList, keys: &mut BTreeSet<u64>) -> Result<(), u64> {
    for item in items.items() {
        match item {
            DisplayItem::Group(group) => {
                if let Some(layer) = group.layer
                    && !keys.insert(layer.key)
                {
                    return Err(layer.key);
                }
                gather_keys(&group.items, keys)?;
            }
            DisplayItem::Clip { items, .. } => {
                gather_keys(items, keys)?;
            }
            _ => {}
        }
    }
    Ok(())
}

/// Checks that no two layer groups of `display_list` have one key.
///
/// # Errors
///
/// The first key a second layer group has, as the failure's message.
pub fn check_layer_keys(display_list: &DisplayList) -> Result<(), String> {
    gather_keys(display_list, &mut BTreeSet::new())
        .map_err(|key| format!("two layer groups of the frame have the key {key}"))
}
