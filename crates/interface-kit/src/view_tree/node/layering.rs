mod item_check;
mod last_drawn;
mod leaf_content;

use drawing::{ClippedPlace, DisplayItem, DisplayList, Group, Layer, PlatformViewSlot};
use geometry::{Point, Rect, Vector};
use reactive_values::{Derived, GatheredReads, Readable, revision};

use crate::view_tree::layer::{
    CoverChange, FrameDrawing, GroupNumbers, LayerContent, LayerKind, LayersOff, MovingGroupNumbers,
};
use crate::view_tree::leaf::leaf_identity;
use crate::view_tree::node::Node;
use crate::view_tree::node::view_drawing::ViewDrawing;

use item_check::CheckedItems;
use last_drawn::LastDrawnLayer;
use leaf_content::LastLeafContent;

#[derive(Clone, Copy, PartialEq, Eq)]
enum LayerOfView {
    NoLayer,
    Declared,
    HandedOnByPane,
}

/// What a view keeps of the layer it declares, if any, and of its group numbers and the item check.
pub struct NodeLayering {
    kind: Option<LayerKind>,
    layer_while: Option<Derived<bool>>,
    layer: LayerOfView,
    group_numbers: Option<Derived<MovingGroupNumbers>>,
    group_numbers_now: GroupNumbers,
    laid_out_in_layer: Point,
    place_in_content: Point,
    last_place_in_layer: Option<Point>,
    moved_at: u64,
    in_drawn_area: bool,
    drew_in_own_rect: bool,
    leaf_content: Option<Box<LastLeafContent>>,
    last_drawn: Option<Box<LastDrawnLayer>>,
    last_drawn_in_root_s_layer: Option<Box<LastDrawnLayer>>,
    checked: Option<CheckedItems>,
}

#[derive(Clone, Copy)]
struct GroupParent {
    in_layer: Point,
    drawn: Point,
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
            layer: LayerOfView::NoLayer,
            group_numbers,
            group_numbers_now: GroupNumbers::NONE,
            laid_out_in_layer: Point::new(0.0, 0.0),
            place_in_content: Point::new(0.0, 0.0),
            last_place_in_layer: None,
            moved_at: 0,
            in_drawn_area: false,
            drew_in_own_rect: false,
            leaf_content: None,
            last_drawn: None,
            last_drawn_in_root_s_layer: None,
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
        if declared {
            self.set_layer(LayerOfView::Declared);
        } else if self.declares_layer() {
            self.set_layer(LayerOfView::NoLayer);
        }
        if declared {
            Point::new(0.0, 0.0)
        } else {
            laid_out_in_layer
        }
    }

    /// Declares no layer from now on.
    pub const fn declare_none(&mut self) {
        self.kind = None;
    }

    pub const fn is_in_drawn_area(&self) -> bool {
        self.in_drawn_area
    }

    /// Whether the view's children lie in a layer of its own as [`Self::read_laid_out_in_layer`] last read it, which
    /// one that declares a layer only while a value is true does not always.
    pub fn declares_layer(&self) -> bool {
        self.layer == LayerOfView::Declared
    }

    /// Whether the view declares the layer of a pane as [`Self::read_laid_out_in_layer`] last read it.
    pub fn declares_pane(&self) -> bool {
        self.declares_layer() && self.kind == Some(LayerKind::Pane)
    }

    fn has_layer(&self) -> bool {
        self.layer != LayerOfView::NoLayer
    }

    fn set_layer(&mut self, layer: LayerOfView) {
        if layer != self.layer {
            self.layer = layer;
            self.last_drawn = None;
            self.checked = None;
        }
    }

    fn note_layer_drawn(&mut self, own: &mut LayerContent) {
        LastDrawnLayer::note(&mut self.last_drawn, own);
    }

    /// Notes that the root's layer holds `drawn` once this overlay is drawn in it: what the root draws, the overlays
    /// below and this one.
    pub fn note_drawn_in_root_s_layer(&mut self, drawn: &mut LayerContent) {
        LastDrawnLayer::note(&mut self.last_drawn_in_root_s_layer, drawn);
    }

    fn drew(&self) -> bool {
        self.drew_in_own_rect || (self.leaf_content.as_ref()).is_some_and(|leaf| leaf.covers())
    }

    #[inline]
    fn count_drawing(
        &mut self,
        drawing: &mut ViewDrawing,
        newest_read_stamp: u64,
        own_rect: Rect,
        content: &mut LayerContent,
    ) {
        if self.leaf_content.is_some() || drawing.leaf_content.is_some() {
            self.count_leaf_content(drawing, newest_read_stamp, own_rect, content);
            return;
        }
        content.note_stamp(newest_read_stamp);
        self.count_own_rect(!drawing.items.items().is_empty(), own_rect, content);
    }

    fn count_leaf_content(
        &mut self,
        drawing: &mut ViewDrawing,
        newest_read_stamp: u64,
        own_rect: Rect,
        content: &mut LayerContent,
    ) {
        let said = drawing.leaf_content.take();
        let draws_in_own_rect = !(said.as_ref())
            .map_or(&drawing.items, |said| &said.around_the_leaf)
            .items()
            .is_empty();
        let leaf = self.leaf_content.get_or_insert_default();
        if self.in_drawn_area {
            leaf.take(said);
        }
        let from_layer_s_corner = Vector::new(self.place_in_content.x, self.place_in_content.y);
        leaf.count_in(content, self.in_drawn_area, from_layer_s_corner);
        if !leaf.is_said() {
            content.note_stamp(newest_read_stamp);
        }
        self.count_own_rect(draws_in_own_rect, own_rect, content);
    }

    #[inline]
    fn count_own_rect(&mut self, draws: bool, own_rect: Rect, content: &mut LayerContent) {
        if draws {
            content.cover(own_rect);
        }
        if self.drew_in_own_rect != draws {
            self.drew_in_own_rect = draws;
            content.cover_changes.push(if draws {
                CoverChange::came(own_rect)
            } else {
                CoverChange::went(own_rect)
            });
        }
    }

    fn last_covered(&self) -> Option<Rect> {
        self.last_drawn.as_ref().and_then(|last| last.covered)
    }

    fn content_number_unchanged(&self) -> bool {
        (self.last_drawn.as_ref()).is_some_and(|last| last.content_number_unchanged)
    }
}

impl<A: Clone + 'static> Node<A> {
    /// The view's group, with its own drawing if it shows and its children's groups, adding to the content of the
    /// layer it is in, or of its own if it declares one. Its place in that layer is its laid-out place there rounded
    /// to whole device pixels, and the group's offset moves it there from its parent's, `parent_in_layer`. The group of a
    /// leaf whose content is moved is that content's, and its place the content's.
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
        let laid_out = self.layering.laid_out_in_layer;
        let view_s_place = laid_out.rounded_to_device_pixels(frame.scale);
        self.drawn_place = Point::new(
            content.place.x + view_s_place.x,
            content.place.y + view_s_place.y,
        );
        let group_numbers = self.layering.group_numbers_now;
        let place_in_layer = if group_numbers.moves_content() {
            (laid_out.moved_by(group_numbers.content_offset)).rounded_to_device_pixels(frame.scale)
        } else {
            view_s_place
        };
        let offset = Vector::new(
            place_in_layer.x - parent_in_layer.x,
            place_in_layer.y - parent_in_layer.y,
        );
        let moved = (self.layering.last_place_in_layer).is_some_and(|last| last != place_in_layer);
        self.layering.last_place_in_layer = Some(place_in_layer);
        if self.layering.declares_layer() {
            return self
                .declared_layer_s_group(frame, place_in_layer, moved, content)
                .moved(offset);
        }
        self.layering.place_in_content = place_in_layer;
        let takes_layer = frame.hands_layer_on && !self.hands_layer_on_to_views_inside(frame);
        self.layering.set_layer(if takes_layer {
            LayerOfView::HandedOnByPane
        } else {
            LayerOfView::NoLayer
        });
        if !takes_layer {
            return self.group_counted_in(content, frame, moved).moved(offset);
        }
        let mut own = LayerContent::new(content.place);
        own.note_stamp(frame.scale_stamp);
        let group = self
            .group_counted_in(&mut own, &frame.inside_layer_group(), moved)
            .moved(Vector::new(place_in_layer.x, place_in_layer.y));
        self.layering.note_layer_drawn(&mut own);
        let mut items = DisplayList::new();
        items.push(DisplayItem::Group(group));
        let back_to_the_layer_s_corner = Vector::new(-parent_in_layer.x, -parent_in_layer.y);
        Group::new(items)
            .layered(self.layer_of(&own))
            .moved(back_to_the_layer_s_corner)
    }

    fn declared_layer_s_group(
        &mut self,
        frame: &FrameDrawing,
        place_in_layer: Point,
        moved: bool,
        content: &mut LayerContent,
    ) -> Group {
        let sized_at = self.size.changed_at();
        content.note_stamp(sized_at);
        self.note_when_shown_and_declared(content);
        self.layering.place_in_content = Point::new(0.0, 0.0);
        let mut own = LayerContent::new(self.drawn_place);
        own.note_stamp(frame.scale_stamp);
        own.note_stamp(sized_at);
        self.note_when_shown_and_declared(&mut own);
        let around_views_inside = if self.layering.declares_pane() {
            frame.inside_pane(self.rect)
        } else {
            *frame
        };
        let inside =
            around_views_inside.with_layer_handed_on(self.hands_layer_on_to_views_inside(frame));
        let group = self.group_in_content(&inside, &mut own);
        let covered_before = self.layering.last_covered();
        self.layering.note_layer_drawn(&mut own);
        let drawn_in_layer_around =
            group.items.holds_slot() && self.layering.kind != Some(LayerKind::Root);
        let covered_now_or_before = own.totals.covered.or(covered_before).is_some();
        if moved && (covered_now_or_before || !drawn_in_layer_around) {
            self.layering.moved_at = revision();
        }
        if drawn_in_layer_around {
            content.note_stamp(self.layering.moved_at);
            content.take_in_layer(&own, place_in_layer);
            return group;
        }
        if self.layering.kind == Some(LayerKind::Root) {
            content.take_in_layer(&own, place_in_layer);
        }
        group.layered(self.layer_of(&own))
    }

    fn group_counted_in(
        &mut self,
        content: &mut LayerContent,
        frame: &FrameDrawing,
        moved: bool,
    ) -> Group {
        content.note_stamp(self.size.changed_at());
        self.note_when_shown_and_declared(content);
        if let Some(numbers) = self.layering.group_numbers {
            content.note_stamp(numbers.changed_at());
        }
        let drew = self.layering.drew();
        let group = self.group_in_content(frame, content);
        if moved && (drew || self.layering.drew() || self.clips_children()) {
            self.layering.moved_at = revision();
        }
        content.note_stamp(self.layering.moved_at);
        group
    }

    fn layer_of(&self, own: &LayerContent) -> Layer {
        Layer {
            key: self.path,
            content_number: own.totals.newest_stamp,
            covered: own.covered_rect(),
        }
    }

    fn hands_layer_on_to_views_inside(&self, frame: &FrameDrawing) -> bool {
        (frame.hands_layer_on || self.layering.declares_pane())
            && self.holds_selection_views_inside(frame)
    }

    fn holds_selection_views_inside(&self, frame: &FrameDrawing) -> bool {
        frame.selection_views_leaf.is_some()
            && (self.children.iter()).any(|child| {
                child.is_followed_by_selection_views(frame)
                    || child.holds_selection_views_inside(frame)
            })
    }

    fn is_followed_by_selection_views(&self, frame: &FrameDrawing) -> bool {
        (frame.selection_views_leaf.zip(self.leaf.as_ref()))
            .is_some_and(|(holder, leaf)| leaf_identity(leaf) == holder)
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
        if !self.is_followed_by_selection_views(frame) {
            return;
        }
        let offset = self.layering.group_numbers_now.offset;
        let laid_out = self.rect.moved_by(Vector::new(-offset.x, -offset.y));
        let shown = frame.shown_area.part_inside(laid_out);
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

    /// The root's group, and the content of its layer, which the overlays drawn in that layer add to.
    pub fn root_group(&mut self, frame: &FrameDrawing) -> (Group, LayerContent) {
        let origin = Point::new(0.0, 0.0);
        let mut content = LayerContent::new(origin);
        let group = self.group(frame, origin, &mut content);
        (group, content)
    }

    fn group_in_content(&mut self, frame: &FrameDrawing, content: &mut LayerContent) -> Group {
        let place_in_content = self.layering.place_in_content;
        let drawn_area = frame.drawn_area;
        self.layering.in_drawn_area =
            self.rect.overlap(drawn_area).is_some() || drawn_area.contains(self.rect.origin);
        let mut drawing = if self.layering.in_drawn_area {
            self.drawing.get()
        } else {
            ViewDrawing::default()
        };
        if let Some(keyed) = &self.keyed {
            content.note_stamp(keyed.keys.changed_at());
        }
        self.check_nothing_lies_around_a_moved_content(&drawing);
        let content_offset = self.layering.group_numbers_now.content_offset;
        let own_corner = place_in_content.moved_by(content_offset.reversed());
        let own_rect = Rect::new(own_corner, self.rect.size);
        let newest_read_stamp = self.drawing.newest_read_stamp();
        (self.layering).count_drawing(&mut drawing, newest_read_stamp, own_rect, content);
        let mut items = drawing.items;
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
        let clipped = frame.inside_clip(self.rect);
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
}
