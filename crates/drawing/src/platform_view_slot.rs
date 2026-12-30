use std::sync::Arc;

use geometry::{Point, Rect, Scaling, Size, Vector};

use crate::{Colour, DisplayItem, DisplayList, Group};

/// Where a view of the platform's goes in a display list, which a host lays between what the list draws before it and after it.
///
/// What the list draws before the slot lies under the view, and what it draws after it over the view. The view is
/// moved, clipped, scaled and faded by the groups and clips the slot lies in, as what they draw is:
/// [`DisplayList::slots`] works out what they add up to.
///
/// A slot sits in no group that is turned, and in no layer group but one at the top level, the root's. The display list
/// refuses any other place in debug builds.
#[derive(Clone, Debug, PartialEq)]
pub struct PlatformViewSlot {
    /// Which slot it is, the same from frame to frame.
    pub key: SlotKey,
    /// Which of the platform's views goes there.
    pub view: PlatformView,
    /// The whole rectangle the view takes, in the coordinates of what holds the slot.
    pub rect: Rect,
    /// The view takes a press. One that is coming, going or out of the person's reach takes none, and a press there
    /// goes where it would without the view.
    pub takes_presses: bool,
}

/// A number the same on every frame for the same platform view slot, and unique among the slots of a frame's list.
///
/// By it a host lays the same view of the platform's for a slot as before, also once another slot of the kind has gone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SlotKey(pub u64);

/// One of the platform's views that a slot may be for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlatformView {
    /// The platform's selection views, its highlight, caret, handles and loupe, at the slot's depth: over what the list
    /// draws before the slot, the text of the view that holds the platform's text input among it.
    SelectionViews,
    /// The platform's own paste control.
    PasteControl(PasteControlColours),
    /// The platform's own segmented control. Lists that are copies of one another share what it shows.
    SegmentedControl(Arc<SegmentedControlContent>),
}

impl PlatformView {
    /// Whether a host lays the view itself, at its slot. The platform places its selection views on its own.
    #[must_use]
    pub const fn is_laid_by_host(&self) -> bool {
        match self {
            Self::SelectionViews => false,
            Self::PasteControl(_) | Self::SegmentedControl(_) => true,
        }
    }
}

/// What the platform's own segmented control shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SegmentedControlContent {
    /// What the control is for, which it is described by and which stands beside it in the app's drawing.
    pub label: &'static str,
    /// The words of its segments, in order.
    pub segments: Vec<&'static str>,
    /// The place of the chosen segment among them, from 0, or `None` while none is.
    pub chosen: Option<usize>,
}

/// The colours the platform's own paste control is drawn in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PasteControlColours {
    /// The colour of its word.
    pub ink: Colour,
    /// The colour behind its word, opaque, since a platform may draw a see-through one as black.
    pub fill: Colour,
}

/// A view of the platform's as a host lays it: its slot, with what the groups and clips around that add up to, in the
/// coordinates of the list's top level.
#[derive(Clone, Debug, PartialEq)]
pub struct LaidPlatformView {
    /// Which slot it is laid at, the same from frame to frame.
    pub key: SlotKey,
    /// Which of the platform's views it is.
    pub view: PlatformView,
    /// Where it goes at its whole size, and what clips it.
    pub place: ClippedPlace,
    /// How much of it shows, from 0 for none of it to 255 for all of it.
    pub opacity: u8,
    /// How it is drawn smaller or larger, about a point: its place and its clips are where they are at its whole size,
    /// and the scaling moves them with it.
    pub scaling: Scaling,
    /// It takes a press.
    pub takes_presses: bool,
}

impl LaidPlatformView {
    /// The colours of the platform's paste control, if it is that view.
    #[must_use]
    pub const fn paste_control_colours(&self) -> Option<PasteControlColours> {
        match self.view {
            PlatformView::PasteControl(colours) => Some(colours),
            PlatformView::SelectionViews | PlatformView::SegmentedControl(_) => None,
        }
    }

    /// What the platform's segmented control shows, if it is that view.
    #[must_use]
    pub fn segmented_control_content(&self) -> Option<&SegmentedControlContent> {
        match &self.view {
            PlatformView::SegmentedControl(content) => Some(content),
            PlatformView::SelectionViews | PlatformView::PasteControl(_) => None,
        }
    }
}

/// Where a view of the platform's goes over the app's drawing: the whole rectangle it takes, and the rounded
/// rectangles that clip it, outside any of which none of it shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClippedPlace {
    /// The whole rectangle the view takes, perhaps partly outside the clips.
    pub rect: Rect,
    /// What clips the view, the outermost first. One that another one keeps the view inside of is left out.
    pub clips: Vec<RoundedClip>,
}

impl ClippedPlace {
    /// The part of the rectangle inside the rectangle of every clip, or `None` when there is none.
    #[must_use]
    pub fn shown(&self) -> Option<Rect> {
        (self.clips.iter()).try_fold(self.rect, |shown, clip| shown.overlap(clip.rect))
    }
}

/// A rectangle, its corners rounded to quarter circles, that a view is clipped to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoundedClip {
    /// The rectangle, corners and all.
    pub rect: Rect,
    /// The radius of its corners, at most half its shorter side.
    pub corner_radius: f32,
}

impl RoundedClip {
    fn lies_within(self, outer: Self) -> bool {
        let Rect { origin, size } = self.rect;
        let (right, foot) = (origin.x + size.width, origin.y + size.height);
        let corners = [
            origin,
            Point::new(right, origin.y),
            Point::new(origin.x, foot),
            Point::new(right, foot),
        ];
        outer.rect.holds(self.rect)
            && (self.corner_radius >= outer.corner_radius
                || corners.into_iter().all(|corner| outer.holds_corner(corner)))
    }

    fn holds_corner(self, point: Point) -> bool {
        let Rect { origin, size } = self.rect;
        let radius = self.corner_radius;
        let into_rounding = |place: f32, start: f32, length: f32| {
            (start + radius - place)
                .max(place - (start + length - radius))
                .max(0.0)
        };
        let across = into_rounding(point.x, origin.x, size.width);
        let down = into_rounding(point.y, origin.y, size.height);
        across.hypot(down) <= radius
    }

    const fn is_square(self) -> bool {
        self.corner_radius <= 0.0
    }
}

#[derive(Clone)]
struct AroundSlot {
    offset: Vector,
    clips: Vec<RoundedClip>,
    scaling: Option<Scaling>,
    opacity: u8,
}

impl AroundSlot {
    const OUTSIDE_ALL: Self = Self {
        offset: Vector::new(0.0, 0.0),
        clips: Vec::new(),
        scaling: None,
        opacity: u8::MAX,
    };

    fn inside_group(&self, group: &Group) -> Self {
        let mut inside = self.clone();
        inside.offset = self.offset.plus(group.offset);
        inside.opacity = faded_twice(self.opacity, group.opacity);
        if !group.scaling.is_none() {
            inside.scale(Scaling::new(
                group.scaling.about.moved_by(inside.offset),
                group.scaling.factor,
            ));
        }
        inside
    }

    fn inside_clip(&self, rect: Rect, corner_radius: f32) -> Self {
        let mut inside = self.clone();
        inside.clip(RoundedClip {
            rect: rect.moved_by(self.offset),
            corner_radius: corner_radius.min(rect.size.width.min(rect.size.height) / 2.0),
        });
        inside
    }

    fn clip(&mut self, clip: RoundedClip) {
        if self.clips.iter().any(|outer| outer.lies_within(clip)) {
            return;
        }
        self.clips.retain(|outer| !clip.lies_within(*outer));
        let square = (self.clips.iter_mut()).find(|outer| outer.is_square() && clip.is_square());
        match square {
            Some(square) => {
                let nothing = Rect::new(clip.rect.origin, Size::new(0.0, 0.0));
                square.rect = square.rect.overlap(clip.rect).unwrap_or(nothing);
            }
            None => self.clips.push(clip),
        }
    }

    fn scale(&mut self, inner: Scaling) {
        if inner.factor > 0.0 {
            let unscaled = Scaling::new(inner.about, inner.factor.recip());
            for clip in &mut self.clips {
                clip.rect = clip.rect.scaled(unscaled);
                clip.corner_radius *= unscaled.factor;
            }
        }
        let Some(outer) = self.scaling else {
            self.scaling = Some(inner);
            return;
        };
        let factor = outer.factor * inner.factor;
        let moved = |outer_about: f32, inner_about: f32| {
            outer_about.mul_add(
                1.0 - outer.factor,
                outer.factor * inner_about * (1.0 - inner.factor),
            )
        };
        let by = Vector::new(
            moved(outer.about.x, inner.about.x),
            moved(outer.about.y, inner.about.y),
        );
        let left_after_whole = 1.0 - factor;
        if left_after_whole.abs() < SCALINGS_THAT_UNDO_ONE_ANOTHER {
            self.offset = self.offset.plus(by);
            for clip in &mut self.clips {
                clip.rect = clip.rect.moved_by(by);
            }
            self.scaling = None;
        } else {
            let about = Point::new(by.x / left_after_whole, by.y / left_after_whole);
            self.scaling = Some(Scaling::new(about, factor));
        }
    }

    fn lay(&self, slot: &PlatformViewSlot) -> LaidPlatformView {
        LaidPlatformView {
            key: slot.key,
            view: slot.view.clone(),
            place: ClippedPlace {
                rect: slot.rect.moved_by(self.offset),
                clips: self.clips.clone(),
            },
            opacity: self.opacity,
            scaling: self.scaling.unwrap_or(Scaling::NONE),
            takes_presses: slot.takes_presses,
        }
    }
}

const SCALINGS_THAT_UNDO_ONE_ANOTHER: f32 = 0.000_1;

fn faded_twice(outer: u8, inner: u8) -> u8 {
    let whole = u16::from(u8::MAX);
    let faded = (u16::from(outer) * u16::from(inner) + whole / 2) / whole;
    u8::try_from(faded).unwrap_or(u8::MAX)
}

/// A display list split at its platform view slots: the stretches between them, from back to front, one more than
/// the slots, and the platform's views at the slots, as a host lays them.
///
/// Each stretch draws what the list draws between two slots, inside the same groups and clips as in the list, so
/// that drawing the stretches one over another with each slot's view between them draws what the list draws. A
/// stretch with nothing between its slots draws nothing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SplitAtSlots {
    /// What is drawn before the first slot, between each two, and after the last, from back to front.
    pub stretches: Vec<DisplayList>,
    /// The platform's views at the slots, from back to front.
    pub slots: Vec<LaidPlatformView>,
}

fn joined(stretches: &[DisplayList]) -> DisplayList {
    let mut joined = DisplayList::new();
    for stretch in stretches {
        for item in stretch.items() {
            joined.push(item.clone());
        }
    }
    joined
}

enum Piece {
    Items(DisplayList),
    Split,
}

type SplitsAt = fn(&PlatformView) -> bool;

impl DisplayList {
    /// The platform's views at the slots in the list, from back to front, each with what the groups and clips around its
    /// slot add up to, in the coordinates of the list's top level.
    #[must_use]
    pub fn slots(&self) -> Vec<LaidPlatformView> {
        let mut laid = Vec::new();
        lay_slots(self, &AroundSlot::OUTSIDE_ALL, &mut laid);
        laid
    }

    /// The list split at its platform view slots.
    #[must_use]
    pub fn split_at_slots(&self) -> SplitAtSlots {
        SplitAtSlots {
            stretches: self.stretches_split_at(|_| true),
            slots: self.slots(),
        }
    }

    /// The list split around the slot for the platform's selection views, if it has one: the list drawn under the views
    /// and the list drawn after them, for a test to look at each alone. A
    /// slot for another view stays in the list it is in, so that what fades around it fades as one picture.
    #[must_use]
    pub fn around_selection_views(&self) -> Option<(Self, Self)> {
        let stretches = self.stretches_split_at(|view| *view == PlatformView::SelectionViews);
        match stretches.as_slice() {
            [] | [_] => None,
            [under, over @ ..] => Some((under.clone(), joined(over))),
        }
    }

    fn stretches_split_at(&self, splits_at: SplitsAt) -> Vec<Self> {
        if !self.holds_slot() {
            return vec![self.clone()];
        }
        let mut stretches = Vec::new();
        let mut stretch = Self::new();
        for piece in pieces_split_at(self, splits_at) {
            match piece {
                Piece::Items(items) => {
                    for item in items.into_items() {
                        stretch.push(item);
                    }
                }
                Piece::Split => stretches.push(std::mem::take(&mut stretch)),
            }
        }
        stretches.push(stretch);
        stretches
    }
}

fn lay_slots(list: &DisplayList, around: &AroundSlot, laid: &mut Vec<LaidPlatformView>) {
    for item in list.items() {
        match item {
            DisplayItem::PlatformViewSlot(slot) => laid.push(around.lay(slot)),
            DisplayItem::Group(group) if group.items.holds_slot() => {
                lay_slots(&group.items, &around.inside_group(group), laid);
            }
            DisplayItem::Clip {
                rect,
                corner_radius,
                items,
            } if items.holds_slot() => {
                lay_slots(items, &around.inside_clip(*rect, *corner_radius), laid);
            }
            _ => {}
        }
    }
}

fn pieces_split_at(list: &DisplayList, splits_at: SplitsAt) -> Vec<Piece> {
    let mut pieces = Vec::new();
    let mut current = DisplayList::new();
    for item in list.items() {
        if let DisplayItem::PlatformViewSlot(slot) = item
            && splits_at(&slot.view)
        {
            split(&mut current, &mut pieces);
            continue;
        }
        let Some(items) = item.held_items().filter(|items| items.holds_slot()) else {
            current.push(item.clone());
            continue;
        };
        for piece in pieces_split_at(items, splits_at) {
            match piece {
                Piece::Items(items) => current.push(item.holding(items)),
                Piece::Split => split(&mut current, &mut pieces),
            }
        }
    }
    if !current.items().is_empty() {
        pieces.push(Piece::Items(current));
    }
    pieces
}

fn split(current: &mut DisplayList, pieces: &mut Vec<Piece>) {
    if !current.items().is_empty() {
        pieces.push(Piece::Items(std::mem::take(current)));
    }
    pieces.push(Piece::Split);
}

pub struct SlotsHeld {
    pub slot: bool,
    pub layer_group_with_slot: bool,
}

pub fn slots_held(item: &DisplayItem) -> SlotsHeld {
    match item {
        DisplayItem::PlatformViewSlot(_) => SlotsHeld {
            slot: true,
            layer_group_with_slot: false,
        },
        DisplayItem::Clip { items, .. } => {
            debug_assert!(
                !items.holds_layer_group_with_slot(),
                "a platform view slot inside a layer group other than the root: only a layer group at the top level \
                 of the list may hold a slot"
            );
            SlotsHeld {
                slot: items.holds_slot(),
                layer_group_with_slot: false,
            }
        }
        DisplayItem::Group(group) => {
            let slot = group.items.holds_slot();
            debug_assert!(
                !slot || group.turn.is_none(),
                "a platform view slot inside a group that is turned: a host lays its view unturned"
            );
            debug_assert!(
                !group.items.holds_layer_group_with_slot(),
                "a platform view slot inside a layer group other than the root: only a layer group at the top level \
                 of the list may hold a slot"
            );
            SlotsHeld {
                slot,
                layer_group_with_slot: slot && group.layer.is_some(),
            }
        }
        _ => SlotsHeld {
            slot: false,
            layer_group_with_slot: false,
        },
    }
}
