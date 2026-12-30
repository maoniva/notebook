use std::ops::Range;

use drawing::{DisplayItem, DisplayList, Group};
use skia_safe::{ClipOp, IRect, Rect};

use crate::display_list_drawing::{clip_to, enter_coordinates_of};
use crate::ink_bounds::InkGathering;

/// What a display list draws after its first platform view slot, in the units that go on one surface each, and how
/// the list holds them.
#[derive(Debug, Default)]
pub struct ListParts {
    /// The units, from back to front.
    pub units: Vec<Unit>,
    items: Vec<ItemPart>,
    fading_around_slots: Vec<FadingAroundSlots>,
    slots: usize,
}

/// Drawing that goes on one surface whole: an item that holds no others, or a group that fades and holds no slot.
#[derive(Debug)]
pub struct Unit {
    /// The device pixels it may draw on, or `None` when it draws nothing in the area.
    pub ink: Option<IRect>,
    /// How many slots the list holds before it.
    pub slots_before: usize,
}

#[derive(Debug)]
enum ItemPart {
    BeforeEverySlot,
    Slot,
    Unit(usize),
    Holding {
        units: Range<usize>,
        holds_slot: bool,
        items: Vec<Self>,
    },
}

#[derive(Debug)]
struct FadingAroundSlots {
    units: Range<usize>,
    draws_before_every_slot: bool,
}

impl ListParts {
    /// The parts of `display_list`, whose items `gathering` measures from its canvas's coordinates.
    pub fn read(display_list: &DisplayList, gathering: &mut InkGathering<'_>) -> Self {
        let mut parts = Self::default();
        parts.items = parts.read_items(display_list, gathering);
        parts
    }

    /// Whether a group that fades is drawn on more than one surface.
    pub fn fades_across_surfaces(&self, surface_of_units: &[Option<usize>]) -> bool {
        self.fading_around_slots.iter().any(|fading| {
            let mut surfaces = (fading.units.clone())
                .filter(|unit| self.units[*unit].ink.is_some())
                .map(|unit| surface_of_units[unit])
                .chain(fading.draws_before_every_slot.then_some(None));
            let first = surfaces.next();
            surfaces.any(|surface| Some(surface) != first)
        })
    }

    /// What `display_list`, whose parts these are, draws on `surface`, or on the main surface for `None`, inside the
    /// same groups and clips as in the list.
    pub fn drawn_on(
        &self,
        surface: Option<usize>,
        display_list: &DisplayList,
        surface_of_units: &[Option<usize>],
    ) -> DisplayList {
        items_drawn_on(surface, display_list, &self.items, surface_of_units)
    }

    fn read_items(
        &mut self,
        display_list: &DisplayList,
        gathering: &mut InkGathering<'_>,
    ) -> Vec<ItemPart> {
        (display_list.items().iter())
            .map(|item| self.read_item(item, gathering))
            .collect()
    }

    fn read_item(&mut self, item: &DisplayItem, gathering: &mut InkGathering<'_>) -> ItemPart {
        let held = match item {
            DisplayItem::PlatformViewSlot(_) => {
                self.slots += 1;
                return ItemPart::Slot;
            }
            DisplayItem::Clip { items, .. } => Some(items),
            DisplayItem::Group(group) => Some(&group.items),
            _ => None,
        };
        let holds_slot = held.is_some_and(DisplayList::holds_slot);
        if self.slots == 0 && !holds_slot {
            return ItemPart::BeforeEverySlot;
        }
        match held {
            Some(items) if holds_slot || !fades(item) => {
                self.read_holding(item, items, holds_slot, gathering)
            }
            _ => self.read_unit(item, gathering),
        }
    }

    fn read_unit(&mut self, item: &DisplayItem, gathering: &mut InkGathering<'_>) -> ItemPart {
        self.units.push(Unit {
            ink: gathering.ink_of_alone(item),
            slots_before: self.slots,
        });
        ItemPart::Unit(self.units.len() - 1)
    }

    fn read_holding(
        &mut self,
        item: &DisplayItem,
        items: &DisplayList,
        holds_slot: bool,
        gathering: &mut InkGathering<'_>,
    ) -> ItemPart {
        let canvas = gathering.canvas();
        canvas.save();
        match item {
            DisplayItem::Clip {
                rect,
                corner_radius,
                ..
            } => clip_to(canvas, *rect, *corner_radius),
            DisplayItem::Group(group) if group.opacity == 0 => {
                canvas.clip_rect(Rect::new_empty(), ClipOp::Intersect, false);
            }
            DisplayItem::Group(group) => enter_coordinates_of(canvas, group),
            _ => {}
        }
        let first_unit = self.units.len();
        let parts = self.read_items(items, gathering);
        canvas.restore();
        let units = first_unit..self.units.len();
        if fades(item) {
            self.fading_around_slots.push(FadingAroundSlots {
                units: units.clone(),
                draws_before_every_slot: draws_before_every_slot(&parts),
            });
        }
        ItemPart::Holding {
            units,
            holds_slot,
            items: parts,
        }
    }
}

const fn fades(item: &DisplayItem) -> bool {
    matches!(item, DisplayItem::Group(group) if group.opacity < u8::MAX)
}

fn draws_before_every_slot(parts: &[ItemPart]) -> bool {
    parts.iter().any(|part| match part {
        ItemPart::BeforeEverySlot => true,
        ItemPart::Slot | ItemPart::Unit(_) => false,
        ItemPart::Holding { items, .. } => draws_before_every_slot(items),
    })
}

fn items_drawn_on(
    surface: Option<usize>,
    display_list: &DisplayList,
    parts: &[ItemPart],
    surface_of_units: &[Option<usize>],
) -> DisplayList {
    let mut drawn = DisplayList::new();
    for (item, part) in display_list.items().iter().zip(parts) {
        match part {
            ItemPart::BeforeEverySlot if surface.is_none() => drawn.push(item.clone()),
            ItemPart::Unit(unit) if surface_of_units[*unit] == surface => drawn.push(item.clone()),
            ItemPart::Holding {
                units,
                holds_slot,
                items,
            } => {
                let on_surface = |on: &Option<usize>| *on == surface;
                let held = &surface_of_units[units.clone()];
                if !holds_slot && held.iter().all(on_surface) {
                    drawn.push(item.clone());
                } else if *holds_slot || held.iter().any(on_surface) {
                    push_holding(&mut drawn, item, |held| {
                        items_drawn_on(surface, held, items, surface_of_units)
                    });
                }
            }
            ItemPart::BeforeEverySlot | ItemPart::Slot | ItemPart::Unit(_) => {}
        }
    }
    drawn
}

fn push_holding(
    drawn: &mut DisplayList,
    item: &DisplayItem,
    drawn_of: impl FnOnce(&DisplayList) -> DisplayList,
) {
    let holding = match item {
        DisplayItem::Clip {
            rect,
            corner_radius,
            items,
        } => DisplayItem::Clip {
            rect: *rect,
            corner_radius: *corner_radius,
            items: drawn_of(items),
        },
        DisplayItem::Group(group) => DisplayItem::Group(Group {
            items: drawn_of(&group.items),
            ..group.clone()
        }),
        _ => return,
    };
    let holds_drawing = match &holding {
        DisplayItem::Clip { items, .. } => !items.items().is_empty(),
        DisplayItem::Group(group) => !group.items.items().is_empty(),
        _ => false,
    };
    if holds_drawing {
        drawn.push(holding);
    }
}
