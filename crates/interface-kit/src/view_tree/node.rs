use std::rc::Rc;

use drawing::{DisplayItem, DisplayList, Group};
use geometry::{Point, Rect, Size, Vector};
use host_contract::{
    EventOutcome, HitKind, HostEvent, HostEventKind, HostRequest, HostTime, TextInputDocument,
};
use reactive_values::{
    Derived, Reactive, Readable, ScopeId, ScopeOwner, derived_for_kit, set_up_in_scope_for_kit,
};
use taffy::{NodeId, TaffyTree};

use crate::describing::ControlDescriptions;
use crate::view_tree::leaf::{DrawContext, Leaf};
use crate::view_tree::style::Style;
use crate::view_tree::view::{ShownWhen, View};
use crate::view_tree::wrapped::WrappedControl;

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
    drawing: Option<Derived<DisplayList>>,
    drawing_runs: u64,
    size: Reactive<Size>,
    hovered: Reactive<bool>,
    press: Option<A>,
    hit_kind: Option<HitKind>,
    shown_when: Option<ShownWhen<A>>,
    scope: ScopeId,
    layout_id: Option<NodeId>,
    layout_children: Vec<NodeId>,
    rect: Rect,
    _scope_owners: Vec<ScopeOwner>,
}

fn draw_view(
    looks: &[crate::view_tree::view::Look],
    leaf: Option<&Rc<dyn Leaf>>,
    context: &DrawContext,
) -> DisplayList {
    let mut display_list = DisplayList::new();
    for look in looks {
        look(context, &mut display_list);
    }
    if let Some(leaf) = leaf {
        leaf.draw(context, &mut display_list);
    }
    display_list
}

fn rounded_to_device_pixels(place: Point, scale: f32) -> Point {
    Point::new(
        (place.x * scale).round() / scale,
        (place.y * scale).round() / scale,
    )
}

impl<A: Clone + 'static> Node<A> {
    /// Mounts `view` and every view inside it, making each one's values in the scope it was built in.
    pub fn mount(view: View<A>, frame_time: Reactive<HostTime>) -> Self {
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
            scope,
            scope_owners,
            ..
        } = view;
        let children = children
            .into_iter()
            .map(|child| Self::mount(child, frame_time))
            .collect();
        let (size, hovered, measured, drawing) = set_up_in_scope_for_kit(scope, || {
            let size = Reactive::new_for_kit("view size", Size::new(0.0, 0.0));
            let hovered = Reactive::new_for_kit("view hovered", false);
            let measured = leaf
                .clone()
                .map(|leaf| derived_for_kit(name, move || leaf.measure()));
            let drawn_leaf = leaf.clone();
            let drawing = wrapped.is_none().then(|| {
                derived_for_kit(name, move || {
                    let context = DrawContext {
                        size: size.get(),
                        hovered,
                        frame_time,
                    };
                    draw_view(&looks, drawn_leaf.as_ref(), &context)
                })
            });
            (size, hovered, measured, drawing)
        });
        Self {
            name,
            style,
            children,
            measured,
            measured_size: None,
            leaf,
            wrapped,
            drawing,
            drawing_runs: 0,
            size,
            hovered,
            press,
            hit_kind,
            shown_when,
            scope,
            layout_id: None,
            layout_children: Vec::new(),
            rect: Rect::new(Point::new(0.0, 0.0), Size::new(0.0, 0.0)),
            _scope_owners: scope_owners,
        }
    }

    fn update_shown(&mut self, layouts: &mut Layouts, frame_time: Reactive<HostTime>) {
        let Some(shown_when) = &self.shown_when else {
            return;
        };
        let shown = (shown_when.shown)();
        if shown && self.children.is_empty() {
            let view = set_up_in_scope_for_kit(self.scope, || (shown_when.set_up)());
            self.children.push(Self::mount(view, frame_time));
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
    pub fn sync(&mut self, layouts: &mut Layouts, frame_time: Reactive<HostTime>) -> NodeId {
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
            .map(|child| child.sync(layouts, frame_time))
            .collect();
        if children != self.layout_children {
            layouts
                .set_children(id, &children)
                .expect("a mounted view's layout node is in the layout tree");
            self.layout_children = children;
        }
        id
    }

    /// Takes each view's place and size from the laid-out tree, under a parent at `parent_origin` in the app area.
    pub fn read_layout(&mut self, layouts: &Layouts, parent_origin: Point) {
        let id = self
            .layout_id
            .expect("a view is synced before it is laid out");
        let layout = layouts
            .layout(id)
            .expect("a mounted view's layout node is in the layout tree");
        let size = Size::new(layout.size.width, layout.size.height);
        self.rect = Rect::new(
            Point::new(
                parent_origin.x + layout.location.x,
                parent_origin.y + layout.location.y,
            ),
            size,
        );
        self.size.set(size);
        let origin = self.rect.origin;
        for child in &mut self.children {
            child.read_layout(layouts, origin);
        }
    }

    /// The view's group, with its own drawing and its children's groups. Its place in the app area is rounded to whole
    /// device pixels, and the group's offset is what moves it there from its parent's rounded place.
    pub fn group(&mut self, scale: f32, parent_place: Point) -> Group {
        let place = rounded_to_device_pixels(self.rect.origin, scale);
        let mut items = if let Some(drawing) = self.drawing {
            drawing.get()
        } else if let Some(wrapped) = &mut self.wrapped {
            let mut display_list = DisplayList::new();
            wrapped.draw(&mut display_list);
            display_list
        } else {
            DisplayList::new()
        };
        for child in &mut self.children {
            items.push(DisplayItem::Group(child.group(scale, place)));
        }
        Group::new(items).moved(Vector::new(
            place.x - parent_place.x,
            place.y - parent_place.y,
        ))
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

    /// Marks hovered the views under `point`, the topmost child at each level, and every other view not hovered. A
    /// wrapped control follows the pointer itself.
    pub fn set_hovered(&self, point: Option<Point>) {
        let under = point.filter(|point| self.rect.contains(*point));
        self.hovered.set(under.is_some() && self.wrapped.is_none());
        let topmost = under.and_then(|point| {
            self.children
                .iter()
                .rposition(|child| child.rect.contains(point))
        });
        for (index, child) in self.children.iter().enumerate() {
            child.set_hovered(under.filter(|_| topmost == Some(index)));
        }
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

    /// What the topmost view under `point` that gives a hit kind says lies there.
    pub fn hit_kind_at(&self, point: Point) -> Option<HitKind> {
        if !self.rect.contains(point) {
            return None;
        }
        if let Some(wrapped) = &self.wrapped {
            return Some(wrapped.hit_kind(self.in_own_coordinates(point)));
        }
        self.children
            .iter()
            .rev()
            .find_map(|child| child.hit_kind_at(point))
            .or(self.hit_kind)
    }

    fn in_own_coordinates(&self, point: Point) -> Point {
        Point::new(point.x - self.rect.origin.x, point.y - self.rect.origin.y)
    }

    fn event_in_own_coordinates(&self, event: &HostEvent) -> HostEvent {
        let mut moved = event.clone();
        match &mut moved.kind {
            HostEventKind::Pointer(pointer) => {
                pointer.position = self.in_own_coordinates(pointer.position);
            }
            HostEventKind::Scroll(scroll) => {
                scroll.position = self.in_own_coordinates(scroll.position);
            }
            _ => {}
        }
        moved
    }

    /// Offers `event` to the wrapped controls, the topmost first, in each one's own coordinates: an event about the
    /// app, such as a change of the host's state or a wake, to every one, and input until one takes it.
    pub fn offer_to_wrapped(&mut self, event: &HostEvent) -> EventOutcome {
        let to_every_one = matches!(
            event.kind,
            HostEventKind::Started(_)
                | HostEventKind::StateChanged(_)
                | HostEventKind::Lifecycle(_)
                | HostEventKind::WindowFocus(_)
                | HostEventKind::Wake
                | HostEventKind::WokenByThread
                | HostEventKind::WindowPlaced(_)
        );
        let mut outcome = EventOutcome::Ignored;
        for child in self.children.iter_mut().rev() {
            if child.offer_to_wrapped(event) == EventOutcome::Handled {
                outcome = EventOutcome::Handled;
                if !to_every_one {
                    return outcome;
                }
            }
        }
        let own_event = self.event_in_own_coordinates(event);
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

    pub fn drain_wrapped(&mut self, requests: &mut Vec<HostRequest>) {
        if let Some(wrapped) = &mut self.wrapped {
            wrapped.drain_requests(requests);
        }
        for child in &mut self.children {
            child.drain_wrapped(requests);
        }
    }

    pub fn describe_wrapped(&self, descriptions: &mut ControlDescriptions) {
        if let Some(wrapped) = &self.wrapped {
            wrapped.describe(descriptions);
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
