use drawing::{ClippedPlace, DisplayItem, DisplayList, Group, Layer, PlatformViewSlot};
use geometry::{Point, Rect, Size, Vector};
use reactive_values::{Derived, GatheredReads, Reactive, Readable, revision};

use crate::keyboard_focus::draw_focus_ring;
use crate::view_tree::layer::{
    FrameDrawing, GroupNumbers, LayerContent, LayerKind, LayersOff, MovingGroupNumbers,
};
use crate::view_tree::leaf::{DrawContext, Leaf, leaf_identity};
use crate::view_tree::node::Node;
use crate::view_tree::node::ShownFocusRing;
use crate::view_tree::view::Look;
use std::rc::Rc;

/// The layer a view is checked in: its name, whether its content number is the last frame's, and whether the view is in
/// a branch the frame left out.
#[derive(Clone, Copy)]
pub struct CheckedLayer {
    name: &'static str,
    unchanged: bool,
    left_out_of_frame: bool,
}

/// What a view keeps of the layer it declares, if any, and of its group numbers and the item check.
pub struct NodeLayering {
    kind: Option<LayerKind>,
    layer_while: Option<Derived<bool>>,
    declared: bool,
    group_numbers: Option<Derived<MovingGroupNumbers>>,
    group_numbers_now: GroupNumbers,
    laid_out_in_layer: Point,
    place_in_content: Point,
    last_place_in_layer: Option<Point>,
    moved_at: u64,
    in_shown_area: bool,
    drew: bool,
    last_drawn: Option<Box<LastDrawnLayer>>,
    checked: Option<CheckedItems>,
}

struct LastDrawnLayer {
    covered: Option<Rect>,
    views_came_or_went_at: u64,
    content_number: u64,
    content_number_unchanged: bool,
}

#[derive(Clone, Copy)]
struct GroupParent {
    in_layer: Point,
    drawn: Point,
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
        group_numbers: Option<Derived<MovingGroupNumbers>>,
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
            drew: false,
            last_drawn: None,
            checked: None,
        }
    }

    /// Whether a value the view's group numbers are worked out from has changed after the stamp `stamp`.
    pub fn group_numbers_changed_after(&self, stamp: u64) -> bool {
        self.group_numbers
            .is_some_and(|numbers| numbers.newest_read_stamp() > stamp)
    }

    pub fn gather_reads(&self, reads: &mut GatheredReads) {
        if let Some(numbers) = self.group_numbers {
            reads.gather(numbers);
        }
        if let Some(layer_while) = self.layer_while {
            reads.gather(layer_while);
        }
    }

    pub fn bring_group_numbers_up_to_date(&self) {
        let _numbers = self.group_numbers.map(|numbers| numbers.get());
    }

    /// Reads the view's group numbers for this frame's layout, and keeps them for its group.
    pub fn read_group_numbers(&mut self) -> MovingGroupNumbers {
        let numbers =
            (self.group_numbers).map_or(MovingGroupNumbers::NONE, |numbers| numbers.get());
        self.group_numbers_now = numbers.now;
        numbers
    }

    /// Keeps the view's laid-out place in the layer it is in, and gives where its children are laid out from in
    /// theirs: the view's own place, or the origin of the layer it declares. A layer declared only while a value is
    /// true starts or stops here, and then forgets what it last drew. One of a kind in `layers_off` never starts.
    pub fn read_laid_out_in_layer(
        &mut self,
        laid_out_in_layer: Point,
        layers_off: LayersOff,
    ) -> Point {
        self.laid_out_in_layer = laid_out_in_layer;
        let declared = self.kind.is_some_and(|kind| !layers_off.holds(kind))
            && self.layer_while.is_none_or(|layer_while| layer_while.get());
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

    /// Declares no layer from now on.
    pub const fn declare_none(&mut self) {
        self.kind = None;
    }

    pub const fn is_in_shown_area(&self) -> bool {
        self.in_shown_area
    }

    /// Whether the view's children lie in a layer of its own as [`Self::read_laid_out_in_layer`] last read it, which one
    /// that declares a layer only while a value is true does not always.
    pub const fn declares_layer(&self) -> bool {
        self.declared
    }

    fn note_layer_drawn(&mut self, own: &mut LayerContent) {
        let Some(last) = &mut self.last_drawn else {
            self.last_drawn = Some(Box::new(LastDrawnLayer {
                covered: own.totals.covered,
                views_came_or_went_at: 0,
                content_number: own.totals.newest_stamp,
                content_number_unchanged: false,
            }));
            return;
        };
        if own.differs_inside(last.covered) {
            last.views_came_or_went_at = revision();
        }
        own.note_stamp(last.views_came_or_went_at);
        last.covered = own.totals.covered;
        last.content_number_unchanged = last.content_number == own.totals.newest_stamp;
        last.content_number = own.totals.newest_stamp;
    }

    fn content_number_unchanged(&self) -> bool {
        (self.last_drawn.as_ref()).is_some_and(|last| last.content_number_unchanged)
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
        self.group_of_branch(frame, parent_in_layer, content, |node, content| {
            node.timed_visit(|node| node.untimed_group(frame, parent_in_layer, content))
        })
    }

    fn untimed_group(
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
        let sized_at = self.size.changed_at();
        content.note_stamp(sized_at);
        self.note_when_shown_and_declared(content);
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
        own.note_stamp(sized_at);
        self.note_when_shown_and_declared(&mut own);
        let group = self.group_in_content(frame, &mut own).moved(offset);
        self.layering.note_layer_drawn(&mut own);
        let covered = own.covered_rect();
        if group.items.holds_slot() && self.layering.kind != Some(LayerKind::Root) {
            content.take_in_layer(&own, place_in_layer);
            return group;
        }
        group.layered(Layer {
            key: self.path,
            content_number: own.totals.newest_stamp,
            covered,
        })
    }

    fn push_group_and_selection_views_slot(
        &mut self,
        frame: &FrameDrawing,
        parent: GroupParent,
        content: &mut LayerContent,
        items: &mut DisplayList,
    ) {
        items.push(DisplayItem::Group(self.group(
            frame,
            parent.in_layer,
            content,
        )));
        let holds_selection = frame.selection_views_leaf.is_some_and(|holder| {
            self.leaf
                .as_ref()
                .is_some_and(|leaf| leaf_identity(leaf) == holder)
        });
        if !holds_selection {
            return;
        }
        let offset = self.layering.group_numbers_now.offset;
        let laid_out = self.rect.moved_by(Vector::new(-offset.x, -offset.y));
        let shown = laid_out
            .overlap(frame.shown_area)
            .unwrap_or_else(|| Rect::new(laid_out.origin, Size::new(0.0, 0.0)));
        let from_parent = Vector::new(-parent.drawn.x, -parent.drawn.y);
        items.push(DisplayItem::PlatformViewSlot(
            PlatformViewSlot::SelectionViews(ClippedPlace {
                rect: laid_out.moved_by(from_parent),
                clip: shown.moved_by(from_parent),
                clip_corner_radius: 0.0,
            }),
        ));
    }

    fn note_when_shown_and_declared(&self, content: &mut LayerContent) {
        if let Some(shown_when) = &self.shown_when {
            content.note_stamp(shown_when.shown.changed_at());
        }
        if let Some(layer_while) = self.layering.layer_while {
            content.note_stamp(layer_while.changed_at());
        }
    }

    /// The root's group.
    pub fn root_group(&mut self, frame: &FrameDrawing) -> Group {
        let origin = Point::new(0.0, 0.0);
        self.group(frame, origin, &mut LayerContent::new(origin))
    }

    fn group_in_content(&mut self, frame: &FrameDrawing, content: &mut LayerContent) -> Group {
        let place_in_content = self.layering.place_in_content;
        let shown_area = frame.shown_area;
        self.layering.in_shown_area =
            self.rect.overlap(shown_area).is_some() || shown_area.contains(self.rect.origin);
        let mut items = if self.layering.in_shown_area {
            self.drawing.get()
        } else {
            DisplayList::new()
        };
        content.note_stamp(self.drawing.newest_read_stamp());
        if let Some(keyed) = &self.keyed {
            content.note_stamp(keyed.keys.changed_at());
        }
        let own_rect = Rect::new(place_in_content, self.rect.size);
        let draws = !items.items().is_empty();
        if draws {
            content.cover(own_rect);
        }
        if self.layering.drew != draws {
            self.layering.drew = draws;
            content.came_or_went.push(own_rect);
        }
        self.push_children_groups(frame, content, &mut items);
        Group::new(items)
            .scaled(self.layering.group_numbers_now.scaling)
            .turned(self.layering.group_numbers_now.turn)
            .faded(self.layering.group_numbers_now.opacity)
    }

    fn push_children_groups(
        &mut self,
        frame: &FrameDrawing,
        content: &mut LayerContent,
        items: &mut DisplayList,
    ) {
        let parent = GroupParent {
            in_layer: self.layering.place_in_content,
            drawn: self.drawn_place,
        };
        if !self.clips_children() {
            items.make_room_for(self.children.len());
            for child in &mut self.children {
                child.push_group_and_selection_views_slot(frame, parent, content, items);
            }
            return;
        }
        let clipped = FrameDrawing {
            shown_area: frame
                .shown_area
                .overlap(self.rect)
                .unwrap_or_else(|| Rect::new(self.rect.origin, Size::new(0.0, 0.0))),
            ..*frame
        };
        let mut clipped_items = DisplayList::new();
        clipped_items.make_room_for(self.children.len());
        for child in &mut self.children {
            child.push_group_and_selection_views_slot(
                &clipped,
                parent,
                content,
                &mut clipped_items,
            );
        }
        items.push(DisplayItem::Clip {
            rect: Rect::new(Point::new(0.0, 0.0), self.rect.size),
            corner_radius: self.clip_corner_radius(),
            items: clipped_items,
        });
    }

    /// The item check: for each view that shows inside a layer whose content number is the last frame's, its items,
    /// drawn again, and its place in the layer, as rounded for its group, must equal the last frame's. So must those of
    /// each view of a branch the frame left out, whatever its layer's content number. A view that
    /// came into sight or left it is not compared.
    ///
    /// # Errors
    ///
    /// The first view, in tree order, whose items or place differ, named with its layer.
    pub fn check_layer_items(&mut self, layer: Option<CheckedLayer>) -> Result<(), String> {
        let left_out_of_frame =
            self.last_frame_left_branch_out() || layer.is_some_and(|layer| layer.left_out_of_frame);
        if left_out_of_frame {
            self.bring_layout_values_up_to_date();
        }
        let layer = if self.layering.declared {
            Some(CheckedLayer {
                name: self.name,
                unchanged: left_out_of_frame || self.layering.content_number_unchanged(),
                left_out_of_frame,
            })
        } else {
            layer.map(|layer| CheckedLayer {
                left_out_of_frame,
                ..layer
            })
        };
        match layer {
            Some(layer) if self.layering.in_shown_area => {
                let context = DrawContext {
                    size: self.size.get(),
                    held: self.held,
                    focused: self.focused,
                    frame: self.frame,
                };
                let drawn = CheckedItems {
                    place_in_layer: self.layering.place_in_content,
                    items: draw_view(
                        &self.looks,
                        self.leaf.as_ref(),
                        &context,
                        self.shown_focus_ring,
                    ),
                };
                if (layer.unchanged || layer.left_out_of_frame)
                    && let Some(last) = &self.layering.checked
                    && *last != drawn
                {
                    let drew_other_items = format!(
                        "the view `{}` drew other items, or moved, in the layer `{}`",
                        self.name, layer.name
                    );
                    let why_it_should_not = if layer.unchanged {
                        "whose content number did not change"
                    } else {
                        "in a branch of the view tree the frame left out"
                    };
                    return Err(format!(
                        "{drew_other_items}, {why_it_should_not}: a read went untracked"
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
    shown_focus_ring: Reactive<Option<ShownFocusRing>>,
) -> DisplayList {
    let mut display_list = DisplayList::new();
    for look in looks {
        look(context, &mut display_list);
    }
    if let Some(leaf) = leaf {
        leaf.draw(context, &mut display_list);
    }
    if let Some(ring) = shown_focus_ring.get() {
        draw_focus_ring(
            ring.around
                .unwrap_or_else(|| Rect::new(Point::new(0.0, 0.0), context.size())),
            &ring.theme,
            &mut display_list,
        );
    }
    display_list
}
