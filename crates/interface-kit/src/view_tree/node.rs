use std::rc::Rc;

use drawing::{DisplayItem, DisplayList, Group};
use geometry::{Point, Rect, Size, Vector};
use host_contract::{
    EventOutcome, Haptic, HitKind, HostEvent, HostEventKind, HostRequest, HostTime, KeyEvent,
    ScrollEvent, TextInputDocument,
};
use reactive_values::{
    Derived, Reactive, Readable, ScopeId, ScopeOwner, derived_for_kit, set_up_in_scope_for_kit,
};
use taffy::{NodeId, TaffyTree};

use crate::describing::{
    ControlDescription, ControlDescriptions, ControlId, ControlState, ControlStates, Role,
    moved_to_place,
};
use crate::keyboard_focus::{draw_focus_ring, presses_button};
use crate::theme::Theme;
use crate::view_tree::leaf::{DrawContext, Leaf};
use crate::view_tree::leaf_context::{KitRequests, LeafContext};
use crate::view_tree::style::Style;
use crate::view_tree::view::{ShownWhen, View, ViewDescription};
use crate::view_tree::wrapped::WrappedControl;

pub type Layouts = TaffyTree<Size>;

/// The kit's side of one mounted view, kept between frames.
pub struct Node<A> {
    pub(crate) name: &'static str,
    pub(crate) style: Style,
    children: Vec<Self>,
    measured: Option<Derived<Size>>,
    measured_size: Option<Size>,
    leaf: Option<Rc<dyn Leaf<A>>>,
    wrapped: Option<Box<dyn WrappedControl>>,
    drawing: Option<Derived<DisplayList>>,
    drawing_runs: u64,
    size: Reactive<Size>,
    hovered: Reactive<bool>,
    focused: Reactive<bool>,
    focus_ring_shown: Reactive<bool>,
    press: Option<A>,
    haptic_on_press: Option<Haptic>,
    on_key: Option<fn(&KeyEvent) -> Option<A>>,
    description: Option<ViewDescription>,
    hit_kind: Option<HitKind>,
    shown_when: Option<ShownWhen<A>>,
    scope: ScopeId,
    layout_id: Option<NodeId>,
    layout_children: Vec<NodeId>,
    rect: Rect,
    drawn_place: Point,
    _scope_owners: Vec<ScopeOwner>,
}

fn draw_view<A: 'static>(
    looks: &[crate::view_tree::view::Look],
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

/// Where a key offered along the path to the focused view ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyTaken {
    /// The focused view is not inside this view.
    NotHere,
    /// No view on the path took it.
    Ignored,
    /// The focused view took it.
    ByFocused,
    /// A view around the focused one took it.
    ByParent,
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
            haptic_on_press,
            on_key,
            description,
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
        let (size, hovered, focused, focus_ring_shown, measured, drawing) =
            set_up_in_scope_for_kit(scope, || {
                let size = Reactive::new_for_kit("view size", Size::new(0.0, 0.0));
                let hovered = Reactive::new_for_kit("view hovered", false);
                let focused = Reactive::new_for_kit("view focused", false);
                let focus_ring_shown = Reactive::new_for_kit("view focus ring shown", false);
                let measured = leaf
                    .clone()
                    .map(|leaf| derived_for_kit(name, move || leaf.measure()));
                let drawn_leaf = leaf.clone();
                let drawing = wrapped.is_none().then(|| {
                    derived_for_kit(name, move || {
                        let context = DrawContext {
                            size: size.get(),
                            hovered,
                            focused,
                            frame_time,
                        };
                        draw_view(&looks, drawn_leaf.as_ref(), &context, focus_ring_shown)
                    })
                });
                (size, hovered, focused, focus_ring_shown, measured, drawing)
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
            focused,
            focus_ring_shown,
            press,
            haptic_on_press,
            on_key,
            description,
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
        self.drawn_place = place;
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

    /// The action of the topmost view under `point` that takes a press, and the haptic it plays with it: the children
    /// from the last, then this view.
    pub fn press_at(&self, point: Point) -> Option<(&A, Option<Haptic>)> {
        if !self.rect.contains(point) {
            return None;
        }
        self.children
            .iter()
            .rev()
            .find_map(|child| child.press_at(point))
            .or_else(|| {
                self.press
                    .as_ref()
                    .map(|press| (press, self.haptic_on_press))
            })
    }

    /// The control of the topmost leaf under `point` that a press gives the keyboard's focus, the first it describes.
    pub fn focus_taker_at(&self, point: Point) -> Option<ControlId> {
        if !self.rect.contains(point) {
            return None;
        }
        self.children
            .iter()
            .rev()
            .find_map(|child| child.focus_taker_at(point))
            .or_else(|| {
                let leaf = self.leaf.as_ref().filter(|leaf| leaf.takes_focus())?;
                let mut own = ControlDescriptions::default();
                leaf.describe(&mut own);
                own.as_slice().first().map(|description| description.id)
            })
    }

    /// The id of the view's own description, if it is described.
    fn control_id(&self) -> Option<ControlId> {
        self.description
            .as_ref()
            .map(|_| ControlId::new(self.name, 0))
    }

    /// The role of `control` if this view or its leaf describes it.
    fn role_of(&self, control: ControlId) -> Option<Role> {
        if self.control_id() == Some(control) {
            return self
                .description
                .as_ref()
                .map(|description| description.role);
        }
        let leaf = self.leaf.as_ref()?;
        let mut own = ControlDescriptions::default();
        leaf.describe(&mut own);
        own.as_slice()
            .iter()
            .find(|description| description.id == control)
            .map(|description| description.role)
    }

    fn holds_control(&self, control: ControlId) -> bool {
        self.role_of(control).is_some()
    }

    /// Marks focused the view that describes `focused`, every other view not, and shows the ring around it when
    /// `ring_shown`, unless it is a list, which draws its own ring around the row its keys are on.
    pub fn show_focus(&self, focused: ControlId, ring_shown: bool) {
        let role = self.role_of(focused);
        self.focused.set(role.is_some());
        self.focus_ring_shown
            .set(ring_shown && role.is_some_and(|role| role != Role::List));
        for child in &self.children {
            child.show_focus(focused, ring_shown);
        }
    }

    /// Offers `key` to the view that holds `focused`, then to each view around it up to this one, until one takes it.
    pub fn offer_key(
        &self,
        focused: ControlId,
        key: &KeyEvent,
        requests: &mut KitRequests<A>,
    ) -> KeyTaken {
        let in_children = self
            .children
            .iter()
            .map(|child| child.offer_key(focused, key, requests))
            .find(|taken| *taken != KeyTaken::NotHere);
        match in_children {
            Some(KeyTaken::Ignored) => {
                if self.take_key(key, false, requests) {
                    KeyTaken::ByParent
                } else {
                    KeyTaken::Ignored
                }
            }
            Some(taken) => taken,
            None if self.holds_control(focused) => {
                if self.take_key(key, true, requests) {
                    KeyTaken::ByFocused
                } else {
                    KeyTaken::Ignored
                }
            }
            None => KeyTaken::NotHere,
        }
    }

    fn take_key(&self, key: &KeyEvent, focused: bool, requests: &mut KitRequests<A>) -> bool {
        if let Some(leaf) = &self.leaf
            && leaf.key(key, &mut LeafContext::new(requests, leaf)) == EventOutcome::Handled
        {
            return true;
        }
        if let Some(action) = self.on_key.and_then(|on_key| on_key(key)) {
            requests.actions.push(action);
            return true;
        }
        if focused
            && presses_button(key)
            && let Some(press) = &self.press
        {
            requests.actions.push(press.clone());
            return true;
        }
        false
    }

    /// Offers `scroll` to the topmost leaf under its point that takes it, in that leaf's own coordinates.
    pub fn scroll_at(&self, scroll: &ScrollEvent, requests: &mut KitRequests<A>) -> bool {
        if !self.rect.contains(scroll.position) {
            return false;
        }
        if self
            .children
            .iter()
            .rev()
            .any(|child| child.scroll_at(scroll, requests))
        {
            return true;
        }
        let Some(leaf) = &self.leaf else {
            return false;
        };
        let own_scroll = ScrollEvent {
            position: self.in_own_coordinates(scroll.position),
            ..*scroll
        };
        leaf.scroll(&own_scroll, &mut LeafContext::new(requests, leaf)) == EventOutcome::Handled
    }

    /// Adds the descriptions of this view and every view inside it, in tree order, each a part of the nearest
    /// described view around it, and the wrapped controls' when `with_wrapped`.
    pub fn describe(
        &self,
        parent: Option<ControlId>,
        focused: ControlId,
        with_wrapped: bool,
        descriptions: &mut ControlDescriptions,
    ) {
        let place = self.drawn_place;
        let mut parent_inside = parent;
        if let (Some(description), Some(id)) = (&self.description, self.control_id()) {
            descriptions.push(ControlDescription {
                id,
                parent,
                role: description.role,
                label: (description.label)(),
                value: None,
                rect: Rect::new(place, self.rect.size),
                states: ControlStates::NONE.with_if(ControlState::Focused, id == focused),
                place_in_set: None,
                problem: None,
            });
            parent_inside = Some(id);
        }
        if let Some(leaf) = &self.leaf {
            let mut own = ControlDescriptions::default();
            leaf.describe(&mut own);
            descriptions.append_from_leaf(own, place, parent_inside, focused);
        }
        if with_wrapped && let Some(wrapped) = &self.wrapped {
            let mut own = ControlDescriptions::default();
            wrapped.describe(&mut own);
            descriptions.append_moved(own, place);
        }
        for child in &self.children {
            child.describe(parent_inside, focused, with_wrapped, descriptions);
        }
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

#[derive(PartialEq, Eq)]
enum EventReach {
    EveryWrappedControl,
    FirstTaker,
}

const fn event_reach(event: &HostEvent) -> EventReach {
    match event.kind {
        HostEventKind::Started(_)
        | HostEventKind::StateChanged(_)
        | HostEventKind::Lifecycle(_)
        | HostEventKind::WindowFocus(_)
        | HostEventKind::Wake
        | HostEventKind::WokenByThread
        | HostEventKind::WindowPlaced(_) => EventReach::EveryWrappedControl,
        HostEventKind::Pointer(_)
        | HostEventKind::Key(_)
        | HostEventKind::Scroll(_)
        | HostEventKind::ScrollerMoved { .. }
        | HostEventKind::TextCommand(_)
        | HostEventKind::EditMenuWanted { .. }
        | HostEventKind::PlatformSelectionDragStarted
        | HostEventKind::PlatformSelectionDragEnded
        | HostEventKind::KeyboardCaretFloatStarted
        | HostEventKind::KeyboardCaretFloatEnded
        | HostEventKind::PlatformPasteControlPressed
        | HostEventKind::ServiceReply { .. }
        | HostEventKind::MenuBarItemChosen { .. } => EventReach::FirstTaker,
    }
}

const fn event_position(event: &mut HostEvent) -> Option<&mut Point> {
    match &mut event.kind {
        HostEventKind::Pointer(pointer) => Some(&mut pointer.position),
        HostEventKind::Scroll(scroll) => Some(&mut scroll.position),
        HostEventKind::Started(_)
        | HostEventKind::StateChanged(_)
        | HostEventKind::Lifecycle(_)
        | HostEventKind::WindowFocus(_)
        | HostEventKind::Wake
        | HostEventKind::WokenByThread
        | HostEventKind::WindowPlaced(_)
        | HostEventKind::Key(_)
        | HostEventKind::ScrollerMoved { .. }
        | HostEventKind::TextCommand(_)
        | HostEventKind::EditMenuWanted { .. }
        | HostEventKind::PlatformSelectionDragStarted
        | HostEventKind::PlatformSelectionDragEnded
        | HostEventKind::KeyboardCaretFloatStarted
        | HostEventKind::KeyboardCaretFloatEnded
        | HostEventKind::PlatformPasteControlPressed
        | HostEventKind::ServiceReply { .. }
        | HostEventKind::MenuBarItemChosen { .. } => None,
    }
}
