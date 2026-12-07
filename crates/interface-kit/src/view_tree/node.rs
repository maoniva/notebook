use std::rc::Rc;

use drawing::DisplayList;
use geometry::{Point, Rect, Size};
use host_contract::{Haptic, HitKind, HostRequest, HostState, HostTime};
use reactive_values::{
    Derived, Reactive, Readable, ScopeId, ScopeOwner, derived_for_kit, set_up_in_scope_for_kit,
};
use taffy::{NodeId, TaffyTree};

use crate::animation::{Animated, AnimatedState, Glide};
use crate::describing::moved_from_place;
use crate::keyboard_focus::draw_focus_ring;
use crate::theme::Theme;
use crate::view_tree::keyed::KeyedParts;
use crate::view_tree::layer::{GroupNumbers, child_path};
use crate::view_tree::leaf::{DrawContext, Leaf};
use crate::view_tree::sent::Sent;
use crate::view_tree::style::Style;
use crate::view_tree::view::{
    Clipping, DescribedPlace, Drag, Look, OnKey, SelectionSide, ShownWhen, View, ViewDescription,
    ViewMotion,
};
use crate::view_tree::wrapped::WrappedControl;

mod focus_and_keys;
mod keyed_views;
mod layering;
mod laying_out;
mod leaf_input;
mod overlays;
mod row_gestures;
mod rows;
mod scrolling;
mod wrapped_controls;

pub use focus_and_keys::{Described, KeyTaken};
use layering::NodeLayering;
use overlays::NodeOverlay;
pub use laying_out::{ParentPlace, compute_layout};
pub use rows::NodeList;
use rows::NodeRows;
use scrolling::NodeScroller;

pub type Layouts = TaffyTree<Size>;

/// What a view set up after the app started is given when the kit mounts it: the frame's time, and the host's state,
/// which its leaves follow from the start.
#[derive(Clone, Copy, Debug)]
pub struct Mounting {
    pub frame_time: Reactive<HostTime>,
    pub time: HostTime,
    pub host_state: Option<HostState>,
}

/// The kit's side of one mounted view, kept between frames.
pub struct Node<A> {
    pub(crate) name: &'static str,
    pub(crate) style: Style,
    styled: Option<Derived<Style>>,
    children: Vec<Self>,
    measured: Option<Derived<Size>>,
    measured_size: Option<Size>,
    leaf: Option<Rc<dyn Leaf<A>>>,
    wrapped: Option<Box<dyn WrappedControl>>,
    selection_side: SelectionSide,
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
    press: Option<Sent<A>>,
    haptic_on_press: Option<Haptic>,
    on_key: Option<OnKey<A>>,
    description: Option<ViewDescription>,
    described_place: DescribedPlace,
    hit_kind: Option<HitKind>,
    shown_when: Option<ShownWhen<A>>,
    overlay: Option<NodeOverlay<A>>,
    motion: ViewMotion<A>,
    scroller: Option<NodeScroller>,
    list: Option<NodeList<A>>,
    rows: Option<NodeRows<A>>,
    keyed: Option<KeyedParts<A>>,
    row_key: Option<u64>,
    part: u64,
    hover_shown: Option<Reactive<bool>>,
    root_size: Option<Size>,
    focused_at_start: bool,
    clipping: Clipping,
    removed_scroller_requests: Vec<HostRequest>,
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
    hover_shown: Option<Reactive<bool>>,
    size: Reactive<Size>,
    hovered: Reactive<bool>,
    focused: Reactive<bool>,
    focus_ring_shown: Reactive<bool>,
    measured: Option<Derived<Size>>,
    drawing: Option<Derived<DisplayList>>,
    group_numbers: Option<Derived<GroupNumbers>>,
    styled: Option<Derived<Style>>,
}

struct ValuesOf<'view, A> {
    name: &'static str,
    leaf: Option<&'view Rc<dyn Leaf<A>>>,
    rows: Option<&'view NodeRows<A>>,
    drawn_looks: Option<Rc<Vec<Look>>>,
    shown_while_row_hovered: bool,
    style_from: Option<Box<dyn Fn() -> Style>>,
}

impl NodeValues {
    fn new<A: 'static>(
        view: ValuesOf<'_, A>,
        frame_time: Reactive<HostTime>,
        group_numbers: Option<Box<dyn Fn() -> GroupNumbers>>,
    ) -> Self {
        let ValuesOf {
            name,
            leaf,
            rows,
            drawn_looks,
            shown_while_row_hovered,
            style_from,
        } = view;
        let hover_shown = shown_while_row_hovered
            .then(|| Reactive::new_for_kit("view shown on its row's hover", false));
        let size = Reactive::new_for_kit("view size", Size::new(0.0, 0.0));
        let hovered = Reactive::new_for_kit("view hovered", false);
        let focused = Reactive::new_for_kit("view focused", false);
        let focus_ring_shown = Reactive::new_for_kit("view focus ring shown", false);
        let measured = leaf
            .cloned()
            .map(|leaf| derived_for_kit(name, move || leaf.measure()))
            .or_else(|| {
                rows.cloned()
                    .map(|rows| derived_for_kit(name, move || rows.content_size()))
            });
        let drawn_leaf = leaf.cloned();
        let drawing = drawn_looks.map(|looks| {
            derived_for_kit(name, move || {
                if hover_shown.is_some_and(|shown| !shown.get()) {
                    return DisplayList::new();
                }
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
            hover_shown,
            size,
            hovered,
            focused,
            focus_ring_shown,
            measured,
            drawing,
            group_numbers: group_numbers.map(|numbers| derived_for_kit("group numbers", numbers)),
            styled: style_from.map(|style| derived_for_kit("view style", style)),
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
        let (rows, looks) = (view.rows.map(NodeRows::new), Rc::new(view.looks));
        let group_numbers = with_glide(view.group_numbers, view.motion.glide);
        let (name, leaf, style_from) = (view.name, view.leaf, view.style_from);
        let values = set_up_in_scope_for_kit(view.scope, || {
            let of = ValuesOf {
                name,
                leaf: leaf.as_ref(),
                rows: rows.as_ref(),
                drawn_looks: view.wrapped.is_none().then(|| Rc::clone(&looks)),
                shown_while_row_hovered: view.shown_while_row_hovered,
                style_from,
            };
            NodeValues::new(of, frame_time, group_numbers)
        });
        Self {
            name,
            style: view.style,
            styled: values.styled,
            children: Self::mount_children(view.children, frame_time, path),
            measured: values.measured,
            measured_size: None,
            leaf,
            wrapped: view.wrapped,
            selection_side: view.selection_side,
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
            described_place: view.described_place,
            hit_kind: view.hit_kind,
            shown_when: view.shown_when,
            overlay: view.overlay.map(NodeOverlay::new),
            scroller: view.scroller.map(NodeScroller::new),
            list: view.list.map(NodeList::new),
            rows,
            keyed: view.keyed,
            row_key: None,
            part: 0,
            hover_shown: values.hover_shown,
            root_size: None,
            focused_at_start: view.focused_at_start,
            clipping: view.clipping,
            motion: view.motion,
            removed_scroller_requests: Vec::new(),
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

    /// Adds the names of the views whose drawing ran since the last time it was asked, in tree order.
    pub fn gather_drawn_again(&mut self, drawn_again: &mut Vec<String>) {
        if let Some(drawing) = self.drawing {
            let runs = drawing.runs();
            if runs != self.drawing_runs {
                drawn_again.push(self.shown_name());
                self.drawing_runs = runs;
            }
        }
        for child in &mut self.children {
            child.gather_drawn_again(drawn_again);
        }
        if let Some(mounted) = self
            .overlay
            .as_mut()
            .and_then(|overlay| overlay.mounted_mut())
        {
            mounted.gather_drawn_again(drawn_again);
        }
    }

    /// Marks hovered the views under `point`, at each level the topmost child that takes the pointer there, or the
    /// topmost child under it where none does, and every other view not hovered. A wrapped control follows the
    /// pointer itself.
    /// A view shown while its row is hovered shows while the pointer is over the row it is in, `row_hovered`.
    pub fn set_hovered(&self, point: Option<Point>, row_hovered: bool) {
        let under = point.filter(|point| self.rect.contains(*point));
        self.hovered.set(under.is_some() && self.wrapped.is_none());
        let row_hovered = if self.row_key.is_some() {
            under.is_some()
        } else {
            row_hovered
        };
        if let Some(shown) = self.hover_shown {
            shown.set(row_hovered);
        }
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
            child.set_hovered(under.filter(|_| topmost == Some(index)), row_hovered);
        }
    }

    pub(super) fn takes_pointer_at(&self, point: Point) -> bool {
        self.pointer_taken_at(point) == Some(true)
    }

    fn pointer_taken_at(&self, point: Point) -> Option<bool> {
        if self.is_hidden() || !self.rect.contains(point) {
            return None;
        }
        if self.hit_kind == Some(HitKind::Background) {
            return Some(false);
        }
        if let Some(taken) = self
            .children
            .iter()
            .rev()
            .find_map(|child| child.pointer_taken_at(point))
        {
            return Some(taken);
        }
        (self.press.is_some()
            || self.hit_kind.is_some()
            || self.wrapped.as_ref().is_some_and(|wrapped| {
                wrapped.hit_kind(self.in_own_coordinates(point)) != HitKind::Background
            })
            || self.leaf.as_ref().is_some_and(|leaf| leaf.takes_focus()))
        .then_some(true)
    }

    /// The action of the topmost view under `point` that takes a press, and the haptic it plays with it: the children
    /// from the last, then this view.
    pub fn press_at(&self, point: Point) -> Option<(&Sent<A>, Option<Haptic>)> {
        if self.is_hidden() || !self.rect.contains(point) {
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
        if self.is_hidden() || !self.rect.contains(point) {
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

    /// The name a script and a failing check give the view.
    pub fn shown_name(&self) -> String {
        self.row_key.map_or_else(
            || self.name.to_owned(),
            |key| format!("{} row {key}", self.name),
        )
    }

    const fn clips_children(&self) -> bool {
        self.scroller.is_some() || matches!(self.clipping, Clipping::ToOwnRect)
    }

    fn is_hidden(&self) -> bool {
        self.hover_shown
            .is_some_and(|shown| !shown.get_untracked_for_kit())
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
            && self.list.as_ref().is_none_or(NodeList::is_still)
            && self
                .rows
                .as_ref()
                .is_none_or(|rows| !rows.glides_at(self.frame_time.get_untracked_for_kit()))
            && self.children.iter().all(Self::is_still)
            && self
                .overlay
                .as_ref()
                .and_then(NodeOverlay::mounted)
                .is_none_or(Self::is_still)
    }

    /// Whether a value this view or one under it lays out, draws or shows from has changed after the stamp `stamp`.
    pub fn reads_changed_after(&self, stamp: u64) -> bool {
        let changed = |newest_read_stamp: u64| newest_read_stamp > stamp;
        self.measured
            .is_some_and(|measured| changed(measured.newest_read_stamp()))
            || self
                .styled
                .is_some_and(|styled| changed(styled.newest_read_stamp()))
            || self
                .drawing
                .is_some_and(|drawing| changed(drawing.newest_read_stamp()))
            || self
                .shown_when
                .as_ref()
                .is_some_and(|shown_when| changed(shown_when.shown.newest_read_stamp()))
            || self.overlay.as_ref().is_some_and(|overlay| {
                changed(overlay.shown_read_stamp())
                    || overlay
                        .mounted()
                        .is_some_and(|mounted| mounted.reads_changed_after(stamp))
            })
            || self.layering.group_numbers_changed_after(stamp)
            || self
                .keyed
                .as_ref()
                .is_some_and(|keyed| keyed.changed_after(stamp))
            || self
                .children
                .iter()
                .any(|child| child.reads_changed_after(stamp))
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
