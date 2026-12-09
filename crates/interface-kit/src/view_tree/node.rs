use std::rc::Rc;

use drawing::DisplayList;
use geometry::{Point, Rect, Size};
use host_contract::{Haptic, HitKind, HostRequest, HostState, HostTime};
use part_timing::{time_part_and_its_steps, time_step};
use reactive_values::{
    Derived, Reactive, Readable, ScopeId, ScopeOwner, derived_for_kit, set_up_in_scope_for_kit,
};
use taffy::{NodeId, TaffyTree};

use crate::animation::AnimatedState;
use crate::describing::moved_from_place;
use crate::view_tree::keyed::KeyedParts;
use crate::view_tree::layer::{GroupNumbers, child_path};
use crate::view_tree::leaf::{DrawContext, Leaf};
use crate::view_tree::panned_panes::PanesParts;
use crate::view_tree::sent::Sent;
use crate::view_tree::style::Style;
use crate::view_tree::view::{
    Clipping, DescribedFocus, DescribedFrom, DescribedPlace, Look, OnDescribedKey, OnKey,
    OnPointer, OnSecondaryPress, ShownWhen, View, ViewDescription, ViewMotion, VisitTiming,
};
use crate::view_tree::wrapped::WrappedControl;

mod drag_handles;
mod focus_and_keys;
mod following;
mod keyed_views;
mod layering;
mod laying_out;
mod leaf_input;
mod overlays;
mod panned_panes;
mod pressing;
mod row_gestures;
mod rows;
mod scrolling;
mod wrapped_controls;

pub use focus_and_keys::{Described, KeyTaken, KeyboardAndWindowFocus, ShownFocusRing};
use layering::{NodeLayering, draw_view};
use laying_out::with_glide;
pub use laying_out::{ParentPlace, compute_layout};
use overlays::NodeOverlay;
pub use rows::NodeList;
use rows::NodeRows;
use scrolling::NodeScroller;

pub type Layouts = TaffyTree<Size>;

/// What a view set up after the app started is given when the kit mounts it: the frame's time, and the host's state.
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
    looks: Rc<Vec<Look>>,
    drawing: Option<Derived<DisplayList>>,
    drawing_runs: u64,
    size: Reactive<Size>,
    hovered: Reactive<bool>,
    held: Option<Reactive<bool>>,
    focused: Reactive<bool>,
    shown_focus_ring: Reactive<Option<ShownFocusRing>>,
    frame_time: Reactive<HostTime>,
    path: u64,
    layering: NodeLayering,
    press: Option<Sent<A>>,
    haptic_on_press: Option<Haptic>,
    on_key: Option<OnKey<A>>,
    on_described_key: Option<OnDescribedKey<A>>,
    on_pointer: Option<OnPointer<A>>,
    described_from: Option<DescribedFrom>,
    on_secondary_press: Option<OnSecondaryPress<A>>,
    description: Option<ViewDescription>,
    described_place: DescribedPlace,
    hit_kind: Option<HitKind>,
    shown_when: Option<ShownWhen<A>>,
    overlays: Vec<NodeOverlay<A>>,
    motion: ViewMotion<A>,
    scroller: Option<NodeScroller>,
    panes: Option<PanesParts<A>>,
    list: Option<NodeList<A>>,
    rows: Option<NodeRows<A>>,
    keyed: Option<KeyedParts<A>>,
    row_key: Option<u64>,
    part: u64,
    hover_shown: Option<Reactive<bool>>,
    root_size: Option<Size>,
    focused_at_start: bool,
    described_focus: DescribedFocus,
    clipping: Clipping,
    removed_scroller_requests: Vec<HostRequest>,
    scope: ScopeId,
    layout_id: Option<NodeId>,
    layout_children: Vec<NodeId>,
    rect: Rect,
    drawn_place: Point,
    shown_area: Rect,
    visit_timing: VisitTiming,
    _scope_owners: Vec<ScopeOwner>,
}

/// Which views are counted as taking the pointer: every one, or every one but a leaf that takes the pointer, which says
/// itself whether it took a press it was offered and is offered no press but the primary one.
#[derive(Clone, Copy, PartialEq, Eq)]
enum PointerTakers {
    WithLeaves,
    ViewsAlone,
}

struct NodeValues {
    hover_shown: Option<Reactive<bool>>,
    size: Reactive<Size>,
    hovered: Reactive<bool>,
    held: Option<Reactive<bool>>,
    focused: Reactive<bool>,
    shown_focus_ring: Reactive<Option<ShownFocusRing>>,
    measured: Option<Derived<Size>>,
    drawing: Option<Derived<DisplayList>>,
    group_numbers: Option<Derived<GroupNumbers>>,
    styled: Option<Derived<Style>>,
}

struct ValuesOf<'view, A> {
    scope: ScopeId,
    frame_time: Reactive<HostTime>,
    name: &'static str,
    leaf: Option<&'view Rc<dyn Leaf<A>>>,
    rows: Option<&'view NodeRows<A>>,
    drawn_looks: Option<Rc<Vec<Look>>>,
    shown_while_row_hovered: bool,
    takes_press: bool,
    style_from: Option<Box<dyn Fn() -> Style>>,
    group_numbers: Option<Box<dyn Fn() -> GroupNumbers>>,
}

impl<'view, A> ValuesOf<'view, A> {
    fn of(
        view: &'view mut View<A>,
        frame_time: Reactive<HostTime>,
        rows: Option<&'view NodeRows<A>>,
        looks: &Rc<Vec<Look>>,
    ) -> Self {
        Self {
            scope: view.scope,
            frame_time,
            name: view.name,
            drawn_looks: view.wrapped.is_none().then(|| Rc::clone(looks)),
            shown_while_row_hovered: view.shown_while_row_hovered,
            takes_press: view.press.is_some(),
            style_from: view.style_from.take(),
            group_numbers: with_glide(view.group_numbers.take(), view.motion.glide),
            leaf: view.leaf.as_ref(),
            rows,
        }
    }
}

impl NodeValues {
    fn in_scope<A: 'static>(view: ValuesOf<'_, A>) -> Self {
        set_up_in_scope_for_kit(view.scope, || Self::new(view))
    }

    fn new<A: 'static>(view: ValuesOf<'_, A>) -> Self {
        let ValuesOf {
            frame_time,
            name,
            leaf,
            rows,
            drawn_looks,
            shown_while_row_hovered,
            takes_press,
            style_from,
            group_numbers,
            ..
        } = view;
        let hover_shown = shown_while_row_hovered
            .then(|| Reactive::new_for_kit("view shown on its row's hover", false));
        let size = Reactive::new_for_kit("view size", Size::new(0.0, 0.0));
        let hovered = Reactive::new_for_kit("view hovered", false);
        let held = takes_press.then(|| Reactive::new_for_kit("view held", false));
        let focused = Reactive::new_for_kit("view focused", false);
        let shown_focus_ring = Reactive::new_for_kit("view focus ring shown", None);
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
                    held,
                    focused,
                    frame_time,
                };
                draw_view(&looks, drawn_leaf.as_ref(), &context, shown_focus_ring)
            })
        });
        Self {
            hover_shown,
            size,
            hovered,
            held,
            focused,
            shown_focus_ring,
            measured,
            drawing,
            group_numbers: group_numbers.map(|numbers| derived_for_kit("group numbers", numbers)),
            styled: style_from.map(|style| derived_for_kit("view style", style)),
        }
    }
}

impl<A: Clone + 'static> Node<A> {
    fn timed_visit<R>(&mut self, visit: impl FnOnce(&mut Self) -> R) -> R {
        let name = self.name;
        match self.visit_timing {
            VisitTiming::Step => time_step(name, || visit(self)),
            VisitTiming::PartWithSteps => time_part_and_its_steps(name, || visit(self)),
        }
    }

    /// Mounts `view` at `path` and every view inside it, making each one's values in the scope it was built in.
    pub fn mount(mut view: View<A>, frame_time: Reactive<HostTime>, path: u64) -> Self {
        let rows = view.rows.take().map(NodeRows::new);
        let looks = Rc::new(std::mem::take(&mut view.looks));
        let values =
            NodeValues::in_scope(ValuesOf::of(&mut view, frame_time, rows.as_ref(), &looks));
        Self {
            name: view.name,
            style: view.style,
            styled: values.styled,
            children: Self::mount_children(view.children, frame_time, path),
            measured: values.measured,
            measured_size: None,
            leaf: view.leaf,
            wrapped: view.wrapped,
            looks,
            drawing: values.drawing,
            drawing_runs: 0,
            size: values.size,
            hovered: values.hovered,
            held: values.held,
            focused: values.focused,
            shown_focus_ring: values.shown_focus_ring,
            frame_time,
            path,
            layering: NodeLayering::new(view.layer, view.layer_while, values.group_numbers),
            press: view.press,
            haptic_on_press: view.haptic_on_press,
            on_key: view.on_key,
            on_described_key: view.on_described_key,
            on_pointer: view.on_pointer,
            described_from: view.described_from,
            on_secondary_press: view.on_secondary_press,
            description: view.description,
            described_place: view.described_place,
            hit_kind: view.hit_kind,
            shown_when: view.shown_when,
            overlays: view.overlays.into_iter().map(NodeOverlay::new).collect(),
            scroller: view.scroller.map(NodeScroller::new),
            panes: view.panes.filter(|panes| panes.finger_pan.is_some()),
            list: view.list.map(NodeList::new),
            rows,
            keyed: view.keyed,
            row_key: None,
            part: 0,
            hover_shown: values.hover_shown,
            root_size: None,
            focused_at_start: view.focused_at_start,
            described_focus: view.described_focus,
            clipping: view.clipping,
            motion: view.motion,
            removed_scroller_requests: Vec::new(),
            scope: view.scope,
            layout_id: None,
            layout_children: Vec::new(),
            rect: Rect::default(),
            drawn_place: Point::default(),
            shown_area: Rect::default(),
            visit_timing: view.visit_timing,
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
        for mounted in self
            .overlays
            .iter_mut()
            .filter_map(NodeOverlay::mounted_mut)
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
        self.pointer_taken_at(point, PointerTakers::WithLeaves) == Some(true)
    }

    /// Whether a view under `point` takes the pointer there, leaving out a leaf that takes the pointer.
    pub(super) fn view_but_a_leaf_takes_pointer_at(&self, point: Point) -> bool {
        self.pointer_taken_at(point, PointerTakers::ViewsAlone) == Some(true)
    }

    fn pointer_taken_at(&self, point: Point, counted: PointerTakers) -> Option<bool> {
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
            .find_map(|child| child.pointer_taken_at(point, counted))
        {
            return Some(taken);
        }
        (self.press.is_some()
            || self.on_pointer.is_some()
            || self.hit_kind.is_some()
            || self.wrapped.as_ref().is_some_and(|wrapped| {
                wrapped.hit_kind(self.in_own_coordinates(point)) != HitKind::Background
            })
            || self.leaf.as_ref().is_some_and(|leaf| {
                leaf.takes_focus() || counted == PointerTakers::WithLeaves && leaf.takes_pointer()
            }))
        .then_some(true)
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
                .overlays
                .iter()
                .filter_map(NodeOverlay::mounted)
                .all(Self::is_still)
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
            || self.overlays.iter().any(|overlay| {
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
}
