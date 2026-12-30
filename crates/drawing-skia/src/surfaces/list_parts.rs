use std::ops::Range;

use drawing::{DisplayItem, DisplayList};
use skia_safe::{ClipOp, IRect, Rect};

use crate::display_list_drawing::{clip_to, enter_coordinates_of};
use crate::ink_bounds::InkGathering;

/// What a display list draws after its first platform view slot, in the units that go on one surface each, and how
/// the list holds them.
#[derive(Debug, Default)]
pub struct ListParts {
    /// The units, from back to front.
    pub units: Vec<SurfaceUnit>,
    items: Vec<ItemPart>,
    fading_around_slots: Vec<FadingAroundSlots>,
}

#[derive(Debug, Default)]
struct ListReading {
    units: Vec<SurfaceUnit>,
    fading_around_slots: Vec<FadingAroundSlots>,
    slots: usize,
    fading_groups_open: usize,
    items_drawn_in_a_fade_before_every_slot: usize,
}

/// A surface that a unit is drawn on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnSurface {
    /// The main surface.
    Main,
    /// The upper surface at this place among them, counted from the back.
    Upper(usize),
}

/// Drawing that goes on one surface whole: an item that holds no others, or a group that fades and holds no slot.
#[derive(Debug)]
pub struct SurfaceUnit {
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
        let mut reading = ListReading::default();
        let items = reading.read_items(display_list, gathering);
        Self {
            units: reading.units,
            items,
            fading_around_slots: reading.fading_around_slots,
        }
    }

    /// Whether a group that fades is drawn on more than one surface.
    pub fn fades_across_surfaces(&self, surface_of_units: &[OnSurface]) -> bool {
        self.fading_around_slots.iter().any(|fading| {
            let mut surfaces = (fading.units.clone())
                .filter(|unit| self.units[*unit].ink.is_some())
                .map(|unit| surface_of_units[unit])
                .chain(fading.draws_before_every_slot.then_some(OnSurface::Main));
            let first = surfaces.next();
            surfaces.any(|surface| Some(surface) != first)
        })
    }

    /// What `display_list`, whose parts these are, draws on `surface`, inside the same groups and clips as in the list.
    pub fn drawn_on(
        &self,
        surface: OnSurface,
        display_list: &DisplayList,
        surface_of_units: &[OnSurface],
    ) -> DisplayList {
        items_drawn_on(surface, display_list, &self.items, surface_of_units)
    }
}

impl ListReading {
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
        if matches!(item, DisplayItem::PlatformViewSlot(_)) {
            self.slots += 1;
            return ItemPart::Slot;
        }
        let held = item.held_items();
        let holds_slot = held.is_some_and(DisplayList::holds_slot);
        if self.slots == 0 && !holds_slot {
            if self.fading_groups_open > 0 && gathering.ink_of_alone(item).is_some() {
                self.items_drawn_in_a_fade_before_every_slot += 1;
            }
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
        self.units.push(SurfaceUnit {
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
        let drawn_before = self.items_drawn_in_a_fade_before_every_slot;
        self.fading_groups_open += usize::from(fades(item));
        let parts = self.read_items(items, gathering);
        canvas.restore();
        let units = first_unit..self.units.len();
        if fades(item) {
            self.fading_groups_open -= 1;
            self.fading_around_slots.push(FadingAroundSlots {
                units: units.clone(),
                draws_before_every_slot: self.items_drawn_in_a_fade_before_every_slot
                    > drawn_before,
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

fn items_drawn_on(
    surface: OnSurface,
    display_list: &DisplayList,
    parts: &[ItemPart],
    surface_of_units: &[OnSurface],
) -> DisplayList {
    let mut drawn = DisplayList::new();
    for (item, part) in display_list.items().iter().zip(parts) {
        match part {
            ItemPart::BeforeEverySlot if surface == OnSurface::Main => drawn.push(item.clone()),
            ItemPart::Unit(unit) if surface_of_units[*unit] == surface => drawn.push(item.clone()),
            ItemPart::Holding {
                units,
                holds_slot,
                items,
            } => {
                let on_surface = |on: &OnSurface| *on == surface;
                let held = &surface_of_units[units.clone()];
                if !holds_slot && held.iter().all(on_surface) {
                    drawn.push(item.clone());
                } else if *holds_slot || held.iter().any(on_surface) {
                    let held = item
                        .held_items()
                        .map(|held| items_drawn_on(surface, held, items, surface_of_units));
                    if let Some(held) = held.filter(|held| !held.items().is_empty()) {
                        drawn.push(item.holding(held));
                    }
                }
            }
            ItemPart::BeforeEverySlot | ItemPart::Slot | ItemPart::Unit(_) => {}
        }
    }
    drawn
}
