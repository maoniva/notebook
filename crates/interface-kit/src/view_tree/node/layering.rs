use drawing::{DisplayItem, DisplayList, Group, Layer};
use geometry::{Point, Rect, Vector};
use reactive_values::Readable;

use reactive_values::Derived;

use crate::view_tree::layer::{GroupNumbers, LayerContent, LayerKind};
use crate::view_tree::leaf::DrawContext;
use crate::view_tree::node::{Node, draw_sized, rounded_to_device_pixels};

/// The layer a view is checked in: its name, its place in the app area, and whether its content number is the last
/// frame's.
pub struct CheckedLayer {
    name: &'static str,
    place: Point,
    unchanged: bool,
}

/// What a view keeps of the layer it declares, if any, and of its group numbers and the item check.
pub struct NodeLayering {
    kind: Option<LayerKind>,
    group_numbers: Option<Derived<GroupNumbers>>,
    group_numbers_now: GroupNumbers,
    in_shown_area: bool,
    content_number_before: Option<u64>,
    content_number: Option<u64>,
    checked: Option<CheckedItems>,
}

/// What a view drew in the last frame that the item check compares.
#[derive(PartialEq)]
struct CheckedItems {
    place_in_layer: Point,
    items: DisplayList,
}

impl NodeLayering {
    pub const fn new(
        kind: Option<LayerKind>,
        group_numbers: Option<Derived<GroupNumbers>>,
    ) -> Self {
        Self {
            kind,
            group_numbers,
            group_numbers_now: GroupNumbers::NONE,
            in_shown_area: false,
            content_number_before: None,
            content_number: None,
            checked: None,
        }
    }

    /// Reads the view's group numbers for this frame's layout, and keeps them for its group.
    pub fn read_group_numbers(&mut self) -> GroupNumbers {
        self.group_numbers_now = self
            .group_numbers
            .map_or(GroupNumbers::NONE, |numbers| numbers.get());
        self.group_numbers_now
    }
}

impl<A: Clone + 'static> Node<A> {
    /// The view's group, with its own drawing if it shows in `shown_area` and its children's groups, adding to the
    /// content of the layer it is in, or of its own if it declares one. Its place in the app area is rounded to whole
    /// device pixels, and the group's offset is what moves it there from its parent's rounded place.
    pub fn group(
        &mut self,
        scale: f32,
        parent_place: Point,
        shown_area: Rect,
        content: &mut LayerContent,
    ) -> Group {
        if self.layering.kind.is_none() {
            self.drawn_place = content.rounded_place(self.rect.origin, scale);
            if let Some(numbers) = self.layering.group_numbers {
                content.note_stamp(numbers.changed_at());
            }
            return self.group_in_layer(scale, parent_place, shown_area, content);
        }
        let place = rounded_to_device_pixels(self.rect.origin, scale);
        self.drawn_place = place;
        let mut own = LayerContent::new(place, self.rect.origin);
        let group = self.group_in_layer(scale, parent_place, shown_area, &mut own);
        let content_number = own.content_number(self.layering.content_number);
        self.layering.content_number_before = self.layering.content_number;
        self.layering.content_number = Some(content_number);
        group.layered(Layer {
            key: self.path,
            content_number,
            covered: own.covered_rect(),
        })
    }

    fn group_in_layer(
        &mut self,
        scale: f32,
        parent_place: Point,
        shown_area: Rect,
        content: &mut LayerContent,
    ) -> Group {
        let place = self.drawn_place;
        content.note_stamp(self.size.changed_at());
        if let Some(shown_when) = &self.shown_when {
            content.note_stamp(shown_when.shown.changed_at());
        }
        self.layering.in_shown_area =
            self.rect.overlap(shown_area).is_some() || shown_area.contains(self.rect.origin);
        let mut items = if !self.layering.in_shown_area {
            DisplayList::new()
        } else if let Some(drawing) = self.drawing {
            let items = drawing.get();
            content.note_stamp(drawing.newest_read_stamp());
            items
        } else if let Some(wrapped) = &mut self.wrapped {
            content.holds_wrapped = true;
            let mut display_list = DisplayList::new();
            wrapped.draw(&mut display_list);
            display_list
        } else {
            DisplayList::new()
        };
        if !items.items().is_empty() {
            content.cover(place, self.rect.size);
        }
        for child in &mut self.children {
            items.push(DisplayItem::Group(
                child.group(scale, place, shown_area, content),
            ));
        }
        Group::new(items)
            .moved(Vector::new(
                place.x - parent_place.x,
                place.y - parent_place.y,
            ))
            .scaled(self.layering.group_numbers_now.scaling)
            .turned(self.layering.group_numbers_now.turn)
            .faded(self.layering.group_numbers_now.opacity)
    }

    /// The item check: for each view that shows inside a layer whose content number is the last frame's, its items,
    /// drawn again, and its place in the layer must equal the last frame's. A view that came into sight or left it is
    /// not compared, and a wrapped control's layer takes a new number in every frame.
    ///
    /// # Errors
    ///
    /// The first view, in tree order, whose items or place differ, named with its layer.
    pub fn check_layer_items(&mut self, layer: Option<&CheckedLayer>) -> Result<(), String> {
        let own;
        let layer = if self.layering.kind.is_some() {
            own = CheckedLayer {
                name: self.name,
                place: self.drawn_place,
                unchanged: self.layering.content_number_before.is_some()
                    && self.layering.content_number_before == self.layering.content_number,
            };
            Some(&own)
        } else {
            layer
        };
        match layer {
            Some(layer) if self.layering.in_shown_area && self.drawing.is_some() => {
                let context = DrawContext {
                    size: self.size.get(),
                    hovered: self.hovered,
                    frame_time: self.frame_time,
                };
                let drawn = CheckedItems {
                    place_in_layer: Point::new(
                        self.drawn_place.x - layer.place.x,
                        self.drawn_place.y - layer.place.y,
                    ),
                    items: draw_sized(&self.looks, self.leaf.as_ref(), context.size, context),
                };
                if layer.unchanged
                    && let Some(last) = &self.layering.checked
                    && *last != drawn
                {
                    return Err(format!(
                        "the view `{}` drew other items, or moved, in the layer `{}`, whose content number did not \
                         change: a read went untracked",
                        self.name, layer.name
                    ));
                }
                self.layering.checked = Some(drawn);
            }
            _ => self.layering.checked = None,
        }
        for child in &mut self.children {
            child.check_layer_items(layer)?;
        }
        Ok(())
    }
}
