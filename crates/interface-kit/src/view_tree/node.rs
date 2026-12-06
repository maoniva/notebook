use std::rc::Rc;

use drawing::DisplayList;
use geometry::{Point, Rect, Size};
use host_contract::{EventOutcome, HitKind, HostEvent, HostRequest, HostTime, TextInputDocument};
use reactive_values::{
    Derived, Reactive, Readable, ScopeId, ScopeOwner, derived_for_kit, set_up_in_scope_for_kit,
};
use taffy::{NodeId, TaffyTree};

use crate::describing::{ControlDescriptions, moved_to_place};
use crate::view_tree::layer::{GroupNumbers, child_path};
use crate::view_tree::leaf::{DrawContext, Leaf};
use crate::view_tree::style::Style;
use crate::view_tree::view::{Look, ShownWhen, View};
use crate::view_tree::wrapped::WrappedControl;

mod events;
mod layering;

use events::{EventReach, event_position, event_reach};
use layering::NodeLayering;

pub type Layouts = TaffyTree<Size>;

/// The kit's side of one mounted view, kept between frames.
pub struct Node<A> {
    name: &'static str,
    pub(crate) style: Style,
    children: Vec<Self>,
    measured: Option<Derived<Size>>,
    measured_size: Option<Size>,
    leaf: Option<Rc<dyn Leaf>>,
    wrapped: Option<Box<dyn WrappedControl>>,
    looks: Rc<Vec<Look>>,
    drawing: Option<Derived<DisplayList>>,
    drawing_runs: u64,
    size: Reactive<Size>,
    hovered: Reactive<bool>,
    frame_time: Reactive<HostTime>,
    path: u64,
    layering: NodeLayering,
    press: Option<A>,
    hit_kind: Option<HitKind>,
    shown_when: Option<ShownWhen<A>>,
    scope: ScopeId,
    layout_id: Option<NodeId>,
    layout_children: Vec<NodeId>,
    rect: Rect,
    drawn_place: Point,
    _scope_owners: Vec<ScopeOwner>,
}

fn draw_view(looks: &[Look], leaf: Option<&Rc<dyn Leaf>>, context: &DrawContext) -> DisplayList {
    let mut display_list = DisplayList::new();
    for look in looks {
        look(context, &mut display_list);
    }
    if let Some(leaf) = leaf {
        leaf.draw(context, &mut display_list);
    }
    display_list
}

struct NodeValues {
    size: Reactive<Size>,
    hovered: Reactive<bool>,
    measured: Option<Derived<Size>>,
    drawing: Option<Derived<DisplayList>>,
    group_numbers: Option<Derived<GroupNumbers>>,
}

impl NodeValues {
    fn make(
        name: &'static str,
        leaf: Option<&Rc<dyn Leaf>>,
        drawn_looks: Option<Rc<Vec<Look>>>,
        frame_time: Reactive<HostTime>,
        group_numbers: Option<Box<dyn Fn() -> GroupNumbers>>,
    ) -> Self {
        let size = Reactive::new_for_kit("view size", Size::new(0.0, 0.0));
        let hovered = Reactive::new_for_kit("view hovered", false);
        let measured = leaf
            .cloned()
            .map(|leaf| derived_for_kit(name, move || leaf.measure()));
        let drawing = drawn_looks.map(|looks| {
            let context = DrawContext {
                size: Size::new(0.0, 0.0),
                hovered,
                frame_time,
            };
            drawing_of(name, looks, leaf.cloned(), size, context)
        });
        Self {
            size,
            hovered,
            measured,
            drawing,
            group_numbers: group_numbers.map(|numbers| derived_for_kit("group numbers", numbers)),
        }
    }
}

fn drawing_of(
    name: &'static str,
    looks: Rc<Vec<Look>>,
    leaf: Option<Rc<dyn Leaf>>,
    size: Reactive<Size>,
    context: DrawContext,
) -> Derived<DisplayList> {
    derived_for_kit(name, move || {
        let context = DrawContext {
            size: size.get(),
            ..context
        };
        draw_view(&looks, leaf.as_ref(), &context)
    })
}

impl<A: Clone + 'static> Node<A> {
    /// Mounts `view` at `path` and every view inside it, making each one's values in the scope it was built in.
    pub fn mount(view: View<A>, frame_time: Reactive<HostTime>, path: u64) -> Self {
        let View {
            name,
            style,
            children,
            leaf,
            wrapped,
            looks,
            press,
            hit_kind,
            shown_when,
            layer,
            group_numbers,
            scope,
            scope_owners,
            ..
        } = view;
        let children = children
            .into_iter()
            .enumerate()
            .map(|(place, child)| Self::mount(child, frame_time, child_path(path, place)))
            .collect();
        let looks = Rc::new(looks);
        let drawn_looks = wrapped.is_none().then(|| Rc::clone(&looks));
        let values = set_up_in_scope_for_kit(scope, || {
            NodeValues::make(name, leaf.as_ref(), drawn_looks, frame_time, group_numbers)
        });
        Self {
            name,
            style,
            children,
            measured: values.measured,
            measured_size: None,
            leaf,
            wrapped,
            looks,
            drawing: values.drawing,
            drawing_runs: 0,
            size: values.size,
            hovered: values.hovered,
            frame_time,
            path,
            layering: NodeLayering::new(layer, values.group_numbers),
            press,
            hit_kind,
            shown_when,
            scope,
            layout_id: None,
            layout_children: Vec::new(),
            rect: Rect::new(Point::new(0.0, 0.0), Size::new(0.0, 0.0)),
            drawn_place: Point::new(0.0, 0.0),
            _scope_owners: scope_owners,
        }
    }

    fn update_shown(&mut self, layouts: &mut Layouts, frame_time: Reactive<HostTime>) {
        let Some(shown_when) = &self.shown_when else {
            return;
        };
        let shown = shown_when.shown.get();
        if shown && self.children.is_empty() {
            let view = set_up_in_scope_for_kit(self.scope, || (shown_when.set_up)());
            self.children
                .push(Self::mount(view, frame_time, child_path(self.path, 0)));
        } else if !shown && let Some(child) = self.children.pop() {
            child.forget_layout(layouts);
        }
    }

    fn forget_layout(&self, layouts: &mut Layouts) {
        for child in &self.children {
            child.forget_layout(layouts);
        }
        if let Some(id) = self.layout_id {
            layouts
                .remove(id)
                .expect("a mounted view's layout node is in the layout tree");
        }
    }

    /// Brings the layout tree up to date with the views: their children, and every leaf's measured size, which is a
    /// tracked read.
    pub fn update_layout_tree(
        &mut self,
        layouts: &mut Layouts,
        frame_time: Reactive<HostTime>,
    ) -> NodeId {
        self.update_shown(layouts, frame_time);
        let id = if let Some(id) = self.layout_id {
            id
        } else {
            let id = layouts
                .new_leaf(self.style.taffy_style())
                .expect("the layout tree takes a new node");
            self.layout_id = Some(id);
            id
        };
        if let Some(measured) = self.measured {
            let size = measured.get();
            if self.measured_size != Some(size) {
                layouts
                    .set_node_context(id, Some(size))
                    .expect("a mounted view's layout node is in the layout tree");
                layouts
                    .mark_dirty(id)
                    .expect("a mounted view's layout node is in the layout tree");
                self.measured_size = Some(size);
            }
        }
        let children: Vec<NodeId> = self
            .children
            .iter_mut()
            .map(|child| child.update_layout_tree(layouts, frame_time))
            .collect();
        if children != self.layout_children {
            layouts
                .set_children(id, &children)
                .expect("a mounted view's layout node is in the layout tree");
            self.layout_children = children;
        }
        id
    }

    /// Takes each view's place and size from the laid-out tree, under a parent at `parent_origin` in the app area and
    /// at `parent_in_layer` in the layer the view is in, worked out from the layer's laid-out locations alone.
    pub fn read_layout(&mut self, layouts: &Layouts, parent_origin: Point, parent_in_layer: Point) {
        let id = self
            .layout_id
            .expect("a view is synced before it is laid out");
        let layout = layouts
            .layout(id)
            .expect("a mounted view's layout node is in the layout tree");
        let size = Size::new(layout.size.width, layout.size.height);
        let numbers = self.layering.read_group_numbers();
        let location = Point::new(
            layout.location.x + numbers.offset.x,
            layout.location.y + numbers.offset.y,
        );
        self.rect = Rect::new(
            Point::new(parent_origin.x + location.x, parent_origin.y + location.y),
            size,
        );
        let in_layer = Point::new(
            parent_in_layer.x + location.x,
            parent_in_layer.y + location.y,
        );
        let children_in_layer = self.layering.read_laid_out_in_layer(in_layer);
        self.size.set(size);
        let origin = self.rect.origin;
        for child in &mut self.children {
            child.read_layout(layouts, origin, children_in_layer);
        }
    }

    /// Adds the names of the views whose drawing ran since the last time it was asked, in tree order.
    pub fn gather_drawn_again(&mut self, drawn_again: &mut Vec<&'static str>) {
        if let Some(drawing) = self.drawing {
            let runs = drawing.runs();
            if runs != self.drawing_runs {
                drawn_again.push(self.name);
                self.drawing_runs = runs;
            }
        }
        for child in &mut self.children {
            child.gather_drawn_again(drawn_again);
        }
    }

    /// Marks hovered the views under `point`, at each level the topmost child that takes the pointer there, or the
    /// topmost child under it where none does, and every other view not hovered. A wrapped control follows the
    /// pointer itself.
    pub fn set_hovered(&self, point: Option<Point>) {
        let under = point.filter(|point| self.rect.contains(*point));
        self.hovered.set(under.is_some() && self.wrapped.is_none());
        let topmost = under.and_then(|point| {
            self.children
                .iter()
                .rposition(|child| child.takes_pointer_at(point))
                .or_else(|| {
                    self.children
                        .iter()
                        .rposition(|child| child.rect.contains(point))
                })
        });
        for (index, child) in self.children.iter().enumerate() {
            child.set_hovered(under.filter(|_| topmost == Some(index)));
        }
    }

    fn takes_pointer_at(&self, point: Point) -> bool {
        self.rect.contains(point)
            && (self.press.is_some()
                || self.hit_kind.is_some()
                || self.wrapped.is_some()
                || self
                    .children
                    .iter()
                    .any(|child| child.takes_pointer_at(point)))
    }

    /// The action of the topmost view under `point` that takes a press: the children from the last, then this view.
    pub fn press_at(&self, point: Point) -> Option<&A> {
        if !self.rect.contains(point) {
            return None;
        }
        self.children
            .iter()
            .rev()
            .find_map(|child| child.press_at(point))
            .or(self.press.as_ref())
    }

    /// What the topmost view under `point` that gives a hit kind says lies there. A wrapped control that answers the
    /// background gives none.
    pub fn hit_kind_at(&self, point: Point) -> Option<HitKind> {
        if !self.rect.contains(point) {
            return None;
        }
        let wrapped_kind = self
            .wrapped
            .as_ref()
            .map(|wrapped| wrapped.hit_kind(self.in_own_coordinates(point)))
            .filter(|kind| *kind != HitKind::Background);
        if wrapped_kind.is_some() {
            return wrapped_kind;
        }
        self.children
            .iter()
            .rev()
            .find_map(|child| child.hit_kind_at(point))
            .or(self.hit_kind)
    }

    fn in_own_coordinates(&self, point: Point) -> Point {
        Point::new(point.x - self.drawn_place.x, point.y - self.drawn_place.y)
    }

    /// Offers `event` to the wrapped controls, the topmost first, in each one's own coordinates: an event about the
    /// app, such as a change of the host's state or a wake, to every one, and input until one takes it.
    pub fn offer_to_wrapped(&mut self, event: &HostEvent) -> EventOutcome {
        let reach = event_reach(event);
        let mut outcome = EventOutcome::Ignored;
        for child in self.children.iter_mut().rev() {
            if child.offer_to_wrapped(event) == EventOutcome::Handled {
                outcome = EventOutcome::Handled;
                if reach == EventReach::FirstTaker {
                    return outcome;
                }
            }
        }
        let mut own_event = event.clone();
        if let Some(position) = event_position(&mut own_event) {
            *position = self.in_own_coordinates(*position);
        }
        if let Some(wrapped) = &mut self.wrapped
            && wrapped.handle_event(&own_event) == EventOutcome::Handled
        {
            outcome = EventOutcome::Handled;
        }
        outcome
    }

    pub fn advance_wrapped(&mut self, time: HostTime) {
        if let Some(wrapped) = &mut self.wrapped {
            wrapped.advance(time);
        }
        for child in &mut self.children {
            child.advance_wrapped(time);
        }
    }

    /// Moves the wrapped controls' requests onto `requests`, a scroller's region moved into the app area.
    pub fn drain_wrapped(&mut self, requests: &mut Vec<HostRequest>) {
        if let Some(wrapped) = &mut self.wrapped {
            let first_new = requests.len();
            wrapped.drain_requests(requests);
            for request in &mut requests[first_new..] {
                if let HostRequest::SetScroller(scroller) = request {
                    scroller.region = moved_to_place(scroller.region, self.drawn_place);
                }
            }
        }
        for child in &mut self.children {
            child.drain_wrapped(requests);
        }
    }

    /// Adds the wrapped controls' descriptions, each rectangle moved into the app area.
    pub fn describe_wrapped(&self, descriptions: &mut ControlDescriptions) {
        if let Some(wrapped) = &self.wrapped {
            let mut own = ControlDescriptions::default();
            wrapped.describe(&mut own);
            descriptions.append_moved(own, self.drawn_place);
        }
        for child in &self.children {
            child.describe_wrapped(descriptions);
        }
    }

    pub fn gather_wrapped<'node>(&'node self, wrapped: &mut Vec<&'node dyn WrappedControl>) {
        if let Some(control) = &self.wrapped {
            wrapped.push(control.as_ref());
        }
        for child in &self.children {
            child.gather_wrapped(wrapped);
        }
    }

    fn has_text_input(&mut self) -> bool {
        self.wrapped
            .as_mut()
            .is_some_and(|wrapped| wrapped.text_input().is_some())
            || self.children.iter_mut().any(Self::has_text_input)
    }

    /// The text input document of the first wrapped control, in tree order, that has one.
    pub fn text_input(&mut self) -> Option<&mut dyn TextInputDocument> {
        if self
            .wrapped
            .as_mut()
            .is_some_and(|wrapped| wrapped.text_input().is_some())
        {
            return self
                .wrapped
                .as_mut()
                .and_then(|wrapped| wrapped.text_input());
        }
        self.children
            .iter_mut()
            .find_map(|child| child.has_text_input().then_some(child))
            .and_then(Self::text_input)
    }

    /// Whether every leaf is at rest.
    pub fn is_still(&self) -> bool {
        self.leaf.as_ref().is_none_or(|leaf| leaf.is_still())
            && self.children.iter().all(Self::is_still)
    }
}
