use drawing::{DisplayItem, DisplayList, Group, Layer};
use geometry::{Point, Rect, Size, Vector};
use reactive_values::{Readable, revision};

use reactive_values::{Derived, Reactive};

use crate::keyboard_focus::draw_focus_ring;
use crate::theme::Theme;
use crate::view_tree::layer::{FrameDrawing, GroupNumbers, LastDrawn, LayerContent, LayerKind};
use crate::view_tree::leaf::{DrawContext, Leaf};
use crate::view_tree::node::Node;
use crate::view_tree::view::Look;
use std::rc::Rc;

/// The layer a view is checked in: its name, and whether its content number is the last frame's.
pub struct CheckedLayer {
    name: &'static str,
    unchanged: bool,
}

/// What a view keeps of the layer it declares, if any, and of its group numbers and the item check.
pub struct NodeLayering {
    kind: Option<LayerKind>,
    layer_while: Option<Derived<bool>>,
    declared: bool,
    group_numbers: Option<Derived<GroupNumbers>>,
    group_numbers_now: GroupNumbers,
    laid_out_in_layer: Point,
    place_in_content: Point,
    last_place_in_layer: Option<Point>,
    moved_at: u64,
    in_shown_area: bool,
    content_number_before: Option<u64>,
    last_drawn: Option<LastDrawn>,
    checked: Option<CheckedItems>,
}

#[derive(PartialEq)]
struct CheckedItems {
    place_in_layer: Point,
    items: DisplayList,
}

impl NodeLayering {
    pub const fn new(
        kind: Option<LayerKind>,
        layer_while: Option<Derived<bool>>,
        group_numbers: Option<Derived<GroupNumbers>>,
    ) -> Self {
        Self {
            kind,
            layer_while,
            declared: false,
            group_numbers,
            group_numbers_now: GroupNumbers::NONE,
            laid_out_in_layer: Point::new(0.0, 0.0),
            place_in_content: Point::new(0.0, 0.0),
            last_place_in_layer: None,
            moved_at: 0,
            in_shown_area: false,
            content_number_before: None,
            last_drawn: None,
            checked: None,
        }
    }

    /// Whether a value the view's group numbers are worked out from has changed after the stamp `stamp`.
    pub fn group_numbers_changed_after(&self, stamp: u64) -> bool {
        self.group_numbers
            .is_some_and(|numbers| numbers.newest_read_stamp() > stamp)
    }

    /// Reads the view's group numbers for this frame's layout, and keeps them for its group.
    pub fn read_group_numbers(&mut self) -> GroupNumbers {
        self.group_numbers_now = self
            .group_numbers
            .map_or(GroupNumbers::NONE, |numbers| numbers.get());
        self.group_numbers_now
    }

    /// Keeps the view's laid-out place in the layer it is in, and gives where its children are laid out from in
    /// theirs: the view's own place, or the origin of the layer it declares. A layer declared only while a value is
    /// true starts or stops here, and one that starts or stops starts its content numbers again.
    pub fn read_laid_out_in_layer(&mut self, laid_out_in_layer: Point) -> Point {
        self.laid_out_in_layer = laid_out_in_layer;
        let declared =
            self.kind.is_some() && self.layer_while.is_none_or(|layer_while| layer_while.get());
        if declared != self.declared {
            self.declared = declared;
            self.last_drawn = None;
            self.checked = None;
        }
        if self.declared {
            Point::new(0.0, 0.0)
        } else {
            laid_out_in_layer
        }
    }

    pub const fn declares_layer(&self) -> bool {
        self.kind.is_some()
    }

    fn content_number_unchanged(&self) -> bool {
        self.content_number_before.is_some()
            && self.content_number_before == self.last_drawn.as_ref().map(LastDrawn::content_number)
    }
}

impl<A: Clone + 'static> Node<A> {
    /// The view's group, with its own drawing if it shows and its children's groups, adding to the content of the
    /// layer it is in, or of its own if it declares one. Its place in that layer is its laid-out place there rounded
    /// to whole device pixels, and the group's offset moves it there from its parent's, `parent_in_layer`.
    pub fn group(
        &mut self,
        frame: &FrameDrawing,
        parent_in_layer: Point,
        content: &mut LayerContent,
    ) -> Group {
        let place_in_layer = self
            .layering
            .laid_out_in_layer
            .rounded_to_device_pixels(frame.scale);
        self.drawn_place = Point::new(
            content.place.x + place_in_layer.x,
            content.place.y + place_in_layer.y,
        );
        let offset = Vector::new(
            place_in_layer.x - parent_in_layer.x,
            place_in_layer.y - parent_in_layer.y,
        );
        if self
            .layering
            .last_place_in_layer
            .is_some_and(|last| last != place_in_layer)
        {
            self.layering.moved_at = revision();
        }
        self.layering.last_place_in_layer = Some(place_in_layer);
        content.note_stamp(self.layering.moved_at);
        content.note_stamp(self.size.changed_at());
        if let Some(shown_when) = &self.shown_when {
            content.note_stamp(shown_when.shown.changed_at());
        }
        if let Some(layer_while) = self.layering.layer_while {
            content.note_stamp(layer_while.changed_at());
        }
        if !self.layering.declared {
            if let Some(numbers) = self.layering.group_numbers {
                content.note_stamp(numbers.changed_at());
            }
            self.layering.place_in_content = place_in_layer;
            return self.group_in_content(frame, content).moved(offset);
        }
        self.layering.place_in_content = Point::new(0.0, 0.0);
        let mut own = LayerContent::new(self.drawn_place);
        own.note_stamp(frame.scale_stamp);
        let group = self.group_in_content(frame, &mut own).moved(offset);
        let content_number = own.content_number(self.layering.last_drawn.as_ref());
        self.layering.content_number_before = self
            .layering
            .last_drawn
            .as_ref()
            .map(LastDrawn::content_number);
        let covered = own.covered_rect();
        self.layering.last_drawn = Some(own.into_last_drawn(content_number));
        group.layered(Layer {
            key: self.path,
            content_number,
            covered,
        })
    }

    /// The root's group, and the frame's `over_selection` with the groups of the children from `over_selection_from`
    /// on, drawn as if they were in the root's group, which they are left out of.
    pub fn root_groups(
        &mut self,
        frame: &FrameDrawing,
        over_selection_from: Option<usize>,
    ) -> (Group, DisplayList) {
        let origin = Point::new(0.0, 0.0);
        self.with_children_over_selection_aside(over_selection_from, |root, over_children| {
            let root_group = root.group(frame, origin, &mut LayerContent::new(origin));
            let mut over_selection = DisplayList::new();
            let mut over_content = LayerContent::new(origin);
            for child in over_children {
                over_selection.push(DisplayItem::Group(child.group(
                    frame,
                    origin,
                    &mut over_content,
                )));
            }
            (root_group, over_selection)
        })
    }

    fn with_children_over_selection_aside<R>(
        &mut self,
        over_selection_from: Option<usize>,
        run: impl FnOnce(&mut Self, &mut Vec<Self>) -> R,
    ) -> R {
        let mut over_children = over_selection_from
            .map(|from| self.children.split_off(from))
            .unwrap_or_default();
        let result = run(self, &mut over_children);
        self.children.append(&mut over_children);
        result
    }

    fn group_in_content(&mut self, frame: &FrameDrawing, content: &mut LayerContent) -> Group {
        let place_in_content = self.layering.place_in_content;
        let shown_area = frame.shown_area;
        content.note_stamp(self.size.changed_at());
        self.layering.in_shown_area =
            self.rect.overlap(shown_area).is_some() || shown_area.contains(self.rect.origin);
        if let Some(drawing) = self.drawing
            && !self.layering.in_shown_area
        {
            content.note_stamp(drawing.newest_read_stamp());
        }
        let mut items = if !self.layering.in_shown_area {
            DisplayList::new()
        } else if let Some(drawing) = self.drawing {
            let items = drawing.get();
            content.note_stamp(drawing.newest_read_stamp());
            items
        } else if let Some(wrapped) = &mut self.wrapped {
            let mut display_list = DisplayList::new();
            wrapped.draw(&mut display_list);
            content.note_wrapped_drawn(&display_list);
            display_list
        } else {
            DisplayList::new()
        };
        if !items.items().is_empty() {
            content.cover(Rect::new(place_in_content, self.rect.size));
        }
        if self.clips_children() {
            let clipped = FrameDrawing {
                shown_area: shown_area
                    .overlap(self.rect)
                    .unwrap_or_else(|| Rect::new(self.rect.origin, Size::new(0.0, 0.0))),
                ..*frame
            };
            let mut clipped_items = DisplayList::new();
            for child in &mut self.children {
                clipped_items.push(DisplayItem::Group(child.group(
                    &clipped,
                    place_in_content,
                    content,
                )));
            }
            items.push(DisplayItem::Clip {
                rect: Rect::new(Point::new(0.0, 0.0), self.rect.size),
                corner_radius: 0.0,
                items: clipped_items,
            });
        } else {
            for child in &mut self.children {
                items.push(DisplayItem::Group(child.group(
                    frame,
                    place_in_content,
                    content,
                )));
            }
        }
        Group::new(items)
            .scaled(self.layering.group_numbers_now.scaling)
            .turned(self.layering.group_numbers_now.turn)
            .faded(self.layering.group_numbers_now.opacity)
    }

    /// The item check from the root, whose children from `over_selection_from` on are drawn over the selection, in
    /// no layer of the root's, and checked only in the layers they declare.
    ///
    /// # Errors
    ///
    /// The first view, in tree order, whose items or place differ, named with its layer.
    pub fn check_root_layer_items(
        &mut self,
        over_selection_from: Option<usize>,
    ) -> Result<(), String> {
        self.with_children_over_selection_aside(over_selection_from, |root, over_children| {
            root.check_layer_items(None).and_then(|()| {
                over_children
                    .iter_mut()
                    .try_for_each(|child| child.check_layer_items(None))
            })
        })
    }

    /// The item check: for each view that shows inside a layer whose content number is the last frame's, its items,
    /// drawn again, and its place in the layer, as rounded for its group, must equal the last frame's. A view that
    /// came into sight or left it is not compared.
    ///
    /// # Errors
    ///
    /// The first view, in tree order, whose items or place differ, named with its layer.
    pub fn check_layer_items(&mut self, layer: Option<&CheckedLayer>) -> Result<(), String> {
        let own;
        let layer = if self.layering.declared {
            own = CheckedLayer {
                name: self.name,
                unchanged: self.layering.content_number_unchanged(),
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
                    focused: self.focused,
                    frame_time: self.frame_time,
                };
                let drawn = CheckedItems {
                    place_in_layer: self.layering.place_in_content,
                    items: draw_view(
                        &self.looks,
                        self.leaf.as_ref(),
                        &context,
                        self.focus_ring_shown,
                    ),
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

pub(super) fn draw_view<A: 'static>(
    looks: &[Look],
    leaf: Option<&Rc<dyn Leaf<A>>>,
    context: &DrawContext,
    focus_ring_shown: Reactive<bool>,
) -> DisplayList {
    let mut display_list = DisplayList::new();
    for look in looks {
        look(context, &mut display_list);
    }
    if let Some(leaf) = leaf {
        leaf.draw(context, &mut display_list);
    }
    if focus_ring_shown.get() {
        draw_focus_ring(
            Rect::new(Point::new(0.0, 0.0), context.size()),
            &Theme::LIGHT,
            &mut display_list,
        );
    }
    display_list
}
