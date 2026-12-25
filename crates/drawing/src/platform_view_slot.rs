use geometry::{Rect, Scaling, Vector};

use crate::{Colour, DisplayItem, DisplayList, Group, Layer, ROOT_LAYER_KEY, layer_key_after};

/// Where a view of the platform's goes in a display list, which a host lays between the list's stretches.
///
/// What the list draws before the slot lies under the view, and what it draws after it over the view.
///
/// A slot sits at the top level of a display list, or inside groups that are not scaled, turned or faded, and inside
/// no layer group but one at the top level, the root's. The display list refuses any other place in debug builds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PlatformViewSlot {
    /// The platform's selection views, its highlight, caret, handles and loupe, at the slot's depth: over what the list
    /// draws before the slot, the text of the view that holds the platform's text input among it.
    SelectionViews(ClippedPlace),
    /// The platform's own paste control.
    PasteControl(PlatformPasteControl),
}

impl PlatformViewSlot {
    /// Where the view goes, and what clips it.
    #[must_use]
    pub const fn place(&self) -> ClippedPlace {
        match self {
            Self::SelectionViews(place) => *place,
            Self::PasteControl(control) => control.place,
        }
    }

    /// The slot with its view `by` further right and down.
    #[must_use]
    pub const fn moved_by(self, by: Vector) -> Self {
        match self {
            Self::SelectionViews(place) => Self::SelectionViews(place.moved_by(by)),
            Self::PasteControl(control) => Self::PasteControl(PlatformPasteControl {
                place: control.place.moved_by(by),
                scaling: Scaling::new(control.scaling.about.moved_by(by), control.scaling.factor),
                ..control
            }),
        }
    }
}

/// The platform's own paste control as a slot lays it: where, and in the colours the app draws its own words with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlatformPasteControl {
    /// Where it goes, and what clips it.
    pub place: ClippedPlace,
    /// The colour of its word.
    pub ink: Colour,
    /// The colour behind its word, opaque, since a platform may draw a see-through one as black.
    pub fill: Colour,
    /// How much of it shows, as the toolbar it lies on fades: from 0 for none of it to 255 for all of it. It carries
    /// its own, since its slot may sit in no faded group.
    pub opacity: u8,
    /// How it is drawn smaller or larger, about a point, as the toolbar it lies on grows in or shrinks away, so that
    /// it stays in its place on the toolbar: its place and its clip are where they are at its whole size, and the
    /// scaling moves them, with the control, as the app draws the toolbar. It carries its own, since its slot may sit
    /// in no scaled group.
    pub scaling: Scaling,
    /// It takes a press. Until the toolbar it lies on has come wholly, and while it goes, it takes none, and a press
    /// there goes where it would without the control.
    pub takes_presses: bool,
}

/// Where a view of the platform's goes over the app's drawing: the whole rectangle it takes, and the rounded
/// rectangle that clips it, outside which none of it shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClippedPlace {
    /// The whole rectangle the view takes, perhaps partly outside the clip.
    pub rect: Rect,
    /// The rectangle the view is clipped to.
    pub clip: Rect,
    /// The radius of the clip's corners.
    pub clip_corner_radius: f32,
}

impl ClippedPlace {
    /// The place `by` further right and down, its clip with it.
    #[must_use]
    pub const fn moved_by(self, by: Vector) -> Self {
        Self {
            rect: self.rect.moved_by(by),
            clip: self.clip.moved_by(by),
            ..self
        }
    }
}

/// A display list split at its platform view slots: the stretches between them, from back to front, one more than
/// the slots, and the slots, each in the coordinates of the list's top level.
///
/// Each stretch draws what the list draws between two slots, inside the same groups and clips as in the list, so
/// that drawing the stretches one over another with each slot's view between them draws what the list draws. A
/// stretch with nothing between its slots draws nothing.
///
/// A layer group that holds a slot, as only the root does, lies in several stretches, each drawing another part of
/// it. The first stretch's part keeps the group's key and each later one has a key worked out from that key and the
/// stretch's number, so that a key stays unique within a frame. Each part's content number is worked out from the
/// group's and from where among the list's items the slots before and after the stretch lie, so that it changes when a
/// slot comes, goes or moves to between other items, though the group's own content does not.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SplitAtSlots {
    /// What is drawn before the first slot, between each two, and after the last, from back to front.
    pub stretches: Vec<DisplayList>,
    /// The slots, from back to front.
    pub slots: Vec<PlatformViewSlot>,
}

impl SplitAtSlots {
    /// The list split around the slot for the platform's selection views, if it has one: the stretches before the
    /// slot joined into the list drawn under the views, and those after it into the list drawn over them, as a host
    /// that lays only the selection views between its surfaces draws them.
    #[must_use]
    pub fn around_selection_views(&self) -> Option<(DisplayList, DisplayList)> {
        let slot = self
            .slots
            .iter()
            .position(|slot| matches!(slot, PlatformViewSlot::SelectionViews(_)))?;
        Some((
            joined(&self.stretches[..=slot]),
            joined(&self.stretches[slot + 1..]),
        ))
    }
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
    Slot {
        slot: PlatformViewSlot,
        place_among_items: u64,
    },
}

impl DisplayList {
    /// The platform view slots in the list, from back to front, each in the coordinates of the list's top level.
    #[must_use]
    pub fn slots(&self) -> Vec<PlatformViewSlot> {
        let mut slots = Vec::new();
        gather_slots(self, Vector::new(0.0, 0.0), &mut slots);
        slots
    }

    /// The slot for the platform's own paste control, if the list has one, in the coordinates of its top level.
    #[must_use]
    pub fn paste_control_slot(&self) -> Option<PlatformPasteControl> {
        self.slots().into_iter().find_map(|slot| match slot {
            PlatformViewSlot::PasteControl(control) => Some(control),
            PlatformViewSlot::SelectionViews(_) => None,
        })
    }

    /// The list split at its platform view slots.
    #[must_use]
    pub fn split_at_slots(&self) -> SplitAtSlots {
        let mut split = SplitAtSlots::default();
        if !self.holds_slot() {
            split.stretches.push(self.clone());
            return split;
        }
        let split_layer_keys = self.keys_of_layer_groups_with_slots();
        let mut stretch = Vec::new();
        let mut slot_before = NO_SLOT;
        for piece in pieces_at_slots(self, Vector::new(0.0, 0.0), ROOT_LAYER_KEY) {
            match piece {
                Piece::Items(items) => stretch.extend(items.into_items()),
                Piece::Slot {
                    slot,
                    place_among_items,
                } => {
                    let part = StretchPart {
                        number: split.slots.len(),
                        slot_before,
                        slot_after: place_among_items,
                    };
                    let items = std::mem::take(&mut stretch);
                    split.stretches.push(part.list_of(items, &split_layer_keys));
                    split.slots.push(slot);
                    slot_before = place_among_items;
                }
            }
        }
        let last = StretchPart {
            number: split.slots.len(),
            slot_before,
            slot_after: NO_SLOT,
        };
        split
            .stretches
            .push(last.list_of(stretch, &split_layer_keys));
        split
    }

    fn keys_of_layer_groups_with_slots(&self) -> Vec<u64> {
        self.items()
            .iter()
            .filter_map(|item| match item {
                DisplayItem::Group(group) if group.items.holds_slot() => {
                    group.layer.map(|layer| layer.key)
                }
                _ => None,
            })
            .collect()
    }
}

const NO_SLOT: u64 = 0;
const STRETCH_STEP: u8 = 0xfe;

struct StretchPart {
    number: usize,
    slot_before: u64,
    slot_after: u64,
}

impl StretchPart {
    fn list_of(&self, items: Vec<DisplayItem>, split_layer_keys: &[u64]) -> DisplayList {
        let mut list = DisplayList::new();
        list.make_room_for(items.len());
        for mut item in items {
            if let DisplayItem::Group(group) = &mut item
                && let Some(layer) = &mut group.layer
                && split_layer_keys.contains(&layer.key)
            {
                *layer = self.layer_of_part(*layer);
            }
            list.push(item);
        }
        list
    }

    fn layer_of_part(&self, whole: Layer) -> Layer {
        let key = if self.number == 0 {
            whole.key
        } else {
            let step = std::iter::once(STRETCH_STEP).chain(bytes_of(self.number));
            layer_key_after(whole.key, step)
        };
        let slots_around = [self.slot_before, self.slot_after];
        Layer {
            key,
            content_number: layer_key_after(
                whole.content_number,
                slots_around.into_iter().flat_map(u64::to_le_bytes),
            ),
            ..whole
        }
    }
}

fn bytes_of(count: usize) -> [u8; 8] {
    u64::try_from(count).unwrap_or(u64::MAX).to_le_bytes()
}

fn gather_slots(list: &DisplayList, offset: Vector, slots: &mut Vec<PlatformViewSlot>) {
    for item in list.items() {
        match item {
            DisplayItem::PlatformViewSlot(slot) => slots.push(slot.moved_by(offset)),
            DisplayItem::Group(group) if group.items.holds_slot() => {
                gather_slots(&group.items, offset.plus(group.offset), slots);
            }
            DisplayItem::Clip { items, .. } if items.holds_slot() => {
                gather_slots(items, offset, slots);
            }
            _ => {}
        }
    }
}

fn pieces_at_slots(list: &DisplayList, offset: Vector, list_place: u64) -> Vec<Piece> {
    let mut pieces = Vec::new();
    let mut current = DisplayList::new();
    let mut items_before = 0;
    for item in list.items() {
        let place = layer_key_after(list_place, bytes_of(items_before));
        if let DisplayItem::PlatformViewSlot(slot) = item {
            take_slot(slot.moved_by(offset), place, &mut current, &mut pieces);
            continue;
        }
        items_before += 1;
        match item {
            DisplayItem::Group(group) if group.items.holds_slot() => {
                for piece in pieces_at_slots(&group.items, offset.plus(group.offset), place) {
                    match piece {
                        Piece::Items(items) => {
                            current.push(DisplayItem::Group(group_holding(group, items)));
                        }
                        Piece::Slot {
                            slot,
                            place_among_items,
                        } => take_slot(slot, place_among_items, &mut current, &mut pieces),
                    }
                }
            }
            DisplayItem::Clip {
                rect,
                corner_radius,
                items,
            } if items.holds_slot() => {
                for piece in pieces_at_slots(items, offset, place) {
                    match piece {
                        Piece::Items(items) => current.push(DisplayItem::Clip {
                            rect: *rect,
                            corner_radius: *corner_radius,
                            items,
                        }),
                        Piece::Slot {
                            slot,
                            place_among_items,
                        } => take_slot(slot, place_among_items, &mut current, &mut pieces),
                    }
                }
            }
            item => current.push(item.clone()),
        }
    }
    if !current.items().is_empty() {
        pieces.push(Piece::Items(current));
    }
    pieces
}

fn take_slot(
    slot: PlatformViewSlot,
    place_among_items: u64,
    current: &mut DisplayList,
    pieces: &mut Vec<Piece>,
) {
    if !current.items().is_empty() {
        pieces.push(Piece::Items(std::mem::take(current)));
    }
    pieces.push(Piece::Slot {
        slot,
        place_among_items,
    });
}

const fn group_holding(group: &Group, items: DisplayList) -> Group {
    Group {
        offset: group.offset,
        scaling: group.scaling,
        turn: group.turn,
        opacity: group.opacity,
        layer: group.layer,
        items,
    }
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
                !slot
                    || (group.scaling.is_none()
                        && group.turn.is_none()
                        && group.opacity == u8::MAX),
                "a platform view slot inside a group that is scaled, turned or faded: a host lays its view unscaled, \
                 unturned and unfaded"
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
