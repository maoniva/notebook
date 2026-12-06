use std::rc::Rc;

use drawing::DisplayList;
use geometry::{Point, Rect, Size};
use host_contract::{Haptic, HitKind, HostState, HostTime, KeyEvent};
use reactive_values::{
    Derived, Reactive, Readable, ScopeId, ScopeOwner, derived_for_kit, set_up_in_scope_for_kit,
};
use taffy::{NodeId, TaffyTree};

use crate::animation::{Animated, AnimatedState, Glide};
use crate::describing::moved_from_place;
use crate::keyboard_focus::draw_focus_ring;
use crate::theme::Theme;
use crate::view_tree::layer::{GroupNumbers, child_path};
use crate::view_tree::leaf::{DrawContext, Leaf};
use crate::view_tree::style::Style;
use crate::view_tree::view::{Drag, Look, ShownWhen, View, ViewDescription, ViewMotion};
use crate::view_tree::wrapped::WrappedControl;

mod focus_and_keys;
mod layering;
mod leaf_input;
mod wrapped_controls;

pub use focus_and_keys::{Described, KeyTaken};
use layering::NodeLayering;

pub type Layouts = TaffyTree<Size>;

/// What a view set up after the app started is given when the kit mounts it: the frame's time, and the host's state,
/// which its leaves follow from the start.
#[derive(Clone, Copy, Debug)]
pub struct Mounting {
    pub frame_time: Reactive<HostTime>,
    pub host_state: Option<HostState>,
}

/// The kit's side of one mounted view, kept between frames.
pub struct Node<A> {
    pub(crate) name: &'static str,
    pub(crate) style: Style,
    children: Vec<Self>,
    measured: Option<Derived<Size>>,
    measured_size: Option<Size>,
    leaf: Option<Rc<dyn Leaf<A>>>,
    wrapped: Option<Box<dyn WrappedControl>>,
    looks: Rc<Vec<Look>>,
    drawing: Option<Derived<DisplayList>>,
    drawing_runs: u64,
    size: Reactive<Size>,
    hovered: Reactive<bool>,
    focused: Reactive<bool>,
    focus_ring_shown: Reactive<bool>,
    frame_time: Reactive<HostTime>,
    path: u64,
    layering: NodeLayering,
    press: Option<A>,
    haptic_on_press: Option<Haptic>,
    on_key: Option<fn(&KeyEvent) -> Option<A>>,
    description: Option<ViewDescription>,
    hit_kind: Option<HitKind>,
    shown_when: Option<ShownWhen<A>>,
    motion: ViewMotion<A>,
    focused_at_start: bool,
    scope: ScopeId,
    layout_id: Option<NodeId>,
    layout_children: Vec<NodeId>,
    rect: Rect,
    drawn_place: Point,
    _scope_owners: Vec<ScopeOwner>,
}

fn draw_view<A: 'static>(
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

struct NodeValues {
    size: Reactive<Size>,
    hovered: Reactive<bool>,
    focused: Reactive<bool>,
    focus_ring_shown: Reactive<bool>,
    measured: Option<Derived<Size>>,
    drawing: Option<Derived<DisplayList>>,
    group_numbers: Option<Derived<GroupNumbers>>,
}

impl NodeValues {
    fn new<A: 'static>(
        name: &'static str,
        leaf: Option<&Rc<dyn Leaf<A>>>,
        drawn_looks: Option<Rc<Vec<Look>>>,
        frame_time: Reactive<HostTime>,
        group_numbers: Option<Box<dyn Fn() -> GroupNumbers>>,
    ) -> Self {
        let size = Reactive::new_for_kit("view size", Size::new(0.0, 0.0));
        let hovered = Reactive::new_for_kit("view hovered", false);
        let focused = Reactive::new_for_kit("view focused", false);
        let focus_ring_shown = Reactive::new_for_kit("view focus ring shown", false);
        let measured = leaf
            .cloned()
            .map(|leaf| derived_for_kit(name, move || leaf.measure()));
        let drawn_leaf = leaf.cloned();
        let drawing = drawn_looks.map(|looks| {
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
        Self {
            size,
            hovered,
            focused,
            focus_ring_shown,
            measured,
            drawing,
            group_numbers: group_numbers.map(|numbers| derived_for_kit("group numbers", numbers)),
        }
    }
}

fn with_glide(
    group_numbers: Option<Box<dyn Fn() -> GroupNumbers>>,
    glide: Option<Glide>,
) -> Option<Box<dyn Fn() -> GroupNumbers>> {
    let Some(glide) = glide else {
        return group_numbers;
    };
    Some(Box::new(move || {
        let mut numbers = group_numbers
            .as_ref()
            .map_or(GroupNumbers::NONE, |numbers| numbers());
        let offset = glide.group_offset();
        numbers.offset =
            geometry::Vector::new(numbers.offset.x + offset.x, numbers.offset.y + offset.y);
        numbers
    }))
}

impl<A: Clone + 'static> Node<A> {
    /// Mounts `view` at `path` and every view inside it, making each one's values in the scope it was built in.
    pub fn mount(view: View<A>, frame_time: Reactive<HostTime>, path: u64) -> Self {
        let children = Self::mount_children(view.children, frame_time, path);
        let looks = Rc::new(view.looks);
        let drawn_looks = view.wrapped.is_none().then(|| Rc::clone(&looks));
        let values = set_up_in_scope_for_kit(view.scope, || {
            NodeValues::new(
                view.name,
                view.leaf.as_ref(),
                drawn_looks,
                frame_time,
                with_glide(view.group_numbers, view.motion.glide),
            )
        });
        Self {
            name: view.name,
            style: view.style,
            children,
            measured: values.measured,
            measured_size: None,
            leaf: view.leaf,
            wrapped: view.wrapped,
            looks,
            drawing: values.drawing,
            drawing_runs: 0,
            size: values.size,
            hovered: values.hovered,
            focused: values.focused,
            focus_ring_shown: values.focus_ring_shown,
            frame_time,
            path,
            layering: NodeLayering::new(view.layer, view.layer_while, values.group_numbers),
            press: view.press,
            haptic_on_press: view.haptic_on_press,
            on_key: view.on_key,
            description: view.description,
            hit_kind: view.hit_kind,
            shown_when: view.shown_when,
            focused_at_start: view.focused_at_start,
            motion: view.motion,
            scope: view.scope,
            layout_id: None,
            layout_children: Vec::new(),
            rect: Rect::new(Point::new(0.0, 0.0), Size::new(0.0, 0.0)),
            drawn_place: Point::new(0.0, 0.0),
            _scope_owners: view.scope_owners,
        }
    }

    fn mount_children(
        children: Vec<View<A>>,
        frame_time: Reactive<HostTime>,
        path: u64,
    ) -> Vec<Self> {
        children
            .into_iter()
            .enumerate()
            .map(|(index, child)| Self::mount(child, frame_time, child_path(path, index)))
            .collect()
    }

    fn update_shown(&mut self, layouts: &mut Layouts, mounting: Mounting) {
        let Some(shown_when) = &self.shown_when else {
            return;
        };
        let shown = shown_when.shown.get();
        if shown && self.children.is_empty() {
            let view = set_up_in_scope_for_kit(self.scope, || (shown_when.set_up)());
            let child = Self::mount(view, mounting.frame_time, child_path(self.path, 0));
            if let Some(state) = &mounting.host_state {
                child.follow_host(state);
            }
            self.children.push(child);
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
    pub fn update_layout_tree(&mut self, layouts: &mut Layouts, mounting: Mounting) -> NodeId {
        self.update_shown(layouts, mounting);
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
            .map(|child| child.update_layout_tree(layouts, mounting))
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
        if let Some(glide) = self.motion.glide {
            glide.lay_out_at(Point::new(layout.location.x, layout.location.y));
        }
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
                || self.leaf.as_ref().is_some_and(|leaf| leaf.takes_focus())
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
            .or_else(|| {
                self.leaf
                    .as_ref()
                    .and_then(|leaf| leaf.hit_kind(self.in_own_coordinates(point)))
            })
            .or(self.hit_kind)
    }

    const fn in_own_coordinates(&self, point: Point) -> Point {
        moved_from_place(point, self.drawn_place)
    }

    /// Whether every leaf is at rest and no animated value a view keeps is moving.
    pub fn is_still(&self) -> bool {
        self.leaf.as_ref().is_none_or(|leaf| leaf.is_still())
            && self
                .motion
                .kept_animated
                .iter()
                .all(|value| value.state() != AnimatedState::Moving)
            && self.children.iter().all(Self::is_still)
    }

    /// Whether a view of the tree is a handle for a drag of `value`.
    pub fn holds_drag_of(&self, value: Animated) -> bool {
        self.motion
            .drag
            .as_ref()
            .is_some_and(|drag| drag.value.is(value))
            || self.children.iter().any(|child| child.holds_drag_of(value))
    }

    /// The drag of the topmost view under `point` that is a handle for one: the children from the last, then this
    /// view.
    pub fn drag_at(&self, point: Point) -> Option<&Drag<A>> {
        if !self.rect.contains(point) {
            return None;
        }
        self.children
            .iter()
            .rev()
            .find_map(|child| child.drag_at(point))
            .or(self.motion.drag.as_ref())
    }
}
