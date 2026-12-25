use std::cell::Cell;
use std::rc::Rc;

use geometry::{Point, Rect, Size};
use host_contract::{HostRequest, HostState, HostTime};
use part_timing::{time_part_and_its_steps, time_step};
use reactive_values::{
    Derived, Reactive, Readable, ScopeId, ScopeOwner, derived_for_kit, set_up_in_scope_for_kit,
};
use taffy::{NodeId, TaffyTree};

use crate::animation::AnimatedState;
use crate::describing::moved_from_place;
use crate::view_tree::keyed::KeyedParts;
use crate::view_tree::layer::{MovingGroupNumbers, child_path};
use crate::view_tree::leaf::{DrawContext, FrameValues, Leaf};
use crate::view_tree::panned_panes::PanesParts;
use crate::view_tree::style::Style;
use crate::view_tree::view::{
    Clipping, DescribedFocus, DescribedPlace, HitAnswers, Look, OnKey, OnPointer, OnSecondaryPress,
    PasteControlLook, PressTaking, ShownWhen, View, ViewDescription, ViewMotion, ViewPressParts,
    VisitTiming,
};

mod described_controls;
mod drag_handles;
mod focus_and_keys;
mod following;
mod hit_kinds;
mod hovering;
mod kept_branches;
mod keyed_views;
mod layering;
mod laying_out;
mod leaf_input;
mod leaf_requests;
mod overlays;
mod panned_panes;
mod paste_control;
mod pointer_takers;
mod pressing;
mod reach;
mod row_gestures;
mod rows;
mod rows_that_left;
mod scroller_pull;
mod scrolling_to_focus;
pub use scroller_pull::ScrollerPull;
pub use scrolling_to_focus::ScrollOutcome;
mod scrolling;
pub use scrolling::{NodeScroller, reaches_every_scroll_view};
mod still_looks;
mod view_drawing;
mod views_followers;
mod views_held;

use focus_and_keys::ShownFocus;
pub use focus_and_keys::{KeyTaken, KeyboardAndWindowFocus, ShownFocusRing};
use kept_branches::{KeptBranch, keeps_branch};
use layering::NodeLayering;
use laying_out::with_glide;
pub use laying_out::{HostStateSeen, ParentPlace, compute_layout};
use overlays::NodeOverlay;
pub use overlays::OverlayWithFocus;
use reach::NodeReach;
pub use rows::NodeList;
use rows::NodeRows;
use rows_that_left::RowInLayer;
use view_drawing::{ViewDrawing, draw_view};
use views_held::ViewsHeld;

pub type Layouts = TaffyTree<Size>;

/// What a view set up after the app started is given when the kit mounts it: the frame's values, the time, and the host's state.
#[derive(Clone, Debug)]
pub struct Mounting {
    pub frame: FrameValues,
    pub time: HostTime,
    pub host_state: Option<Rc<HostState>>,
}

/// The kit's side of one mounted view, kept between frames.
pub struct Node<A> {
    pub(crate) name: &'static str,
    pub(crate) style: Style,
    styled: Option<Derived<Style>>,
    children: Vec<Self>,
    measured: Option<Derived<Size>>,
    leaf: Option<Rc<dyn Leaf<A>>>,
    looks: Rc<Vec<Look>>,
    drawing: Derived<ViewDrawing>,
    size: Reactive<Size>,
    held: Option<Reactive<bool>>,
    focused: Reactive<bool>,
    shown_focus_ring: Reactive<Option<ShownFocusRing>>,
    last_walk: LastWalk,
    holds: ViewsHeld,
    frame: FrameValues,
    path: u64,
    layering: NodeLayering,
    press: Option<ViewPressParts<A>>,
    press_taking: PressTaking,
    on_key: Option<OnKey<A>>,
    on_pointer: Option<OnPointer<A>>,
    on_secondary_press: Option<OnSecondaryPress<A>>,
    description: Option<ViewDescription>,
    described_place: DescribedPlace,
    hit: HitAnswers,
    reach: NodeReach,
    paste_control_look: Option<Derived<Option<PasteControlLook>>>,
    shown_when: Option<ShownWhen<A>>,
    overlays: Vec<NodeOverlay<A>>,
    motion: ViewMotion<A>,
    scroller: Option<NodeScroller>,
    panes: Option<PanesParts<A>>,
    list: Option<NodeList<A>>,
    rows: Option<NodeRows<A>>,
    keyed: Option<KeyedParts<A>>,
    row_key: Option<u64>,
    row_in_layer: Option<Box<RowInLayer>>,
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
    drawn_rect_kept_in: Option<Reactive<Rect>>,
    visit_timing: VisitTiming,
    kept_branch: Option<Box<KeptBranch>>,
    _scope_owners: Vec<ScopeOwner>,
}

#[derive(Default)]
struct LastWalk {
    focus: Cell<ShownFocus>,
    left_by_pointer: Cell<bool>,
    drawing_runs: u64,
    measured_size: Option<Size>,
    shown_area: Rect,
    drawn_past_viewport: bool,
}

struct NodeValues {
    hover_shown: Option<Reactive<bool>>,
    size: Reactive<Size>,
    held: Option<Reactive<bool>>,
    focused: Reactive<bool>,
    shown_focus_ring: Reactive<Option<ShownFocusRing>>,
    measured: Option<Derived<Size>>,
    drawing: Derived<ViewDrawing>,
    group_numbers: Option<Derived<MovingGroupNumbers>>,
    styled: Option<Derived<Style>>,
}

struct ValuesOf<'view, A> {
    scope: ScopeId,
    frame: FrameValues,
    name: &'static str,
    leaf: Option<&'view Rc<dyn Leaf<A>>>,
    rows: Option<&'view NodeRows<A>>,
    drawn_looks: Rc<Vec<Look>>,
    shown_while_row_hovered: bool,
    takes_press: bool,
    style_from: Option<Box<dyn Fn() -> Style>>,
    group_numbers: Option<Box<dyn Fn() -> MovingGroupNumbers>>,
}

impl<'view, A> ValuesOf<'view, A> {
    fn of(
        view: &'view mut View<A>,
        frame: FrameValues,
        rows: Option<&'view NodeRows<A>>,
        looks: &Rc<Vec<Look>>,
    ) -> Self {
        Self {
            scope: view.scope,
            frame,
            name: view.name,
            drawn_looks: Rc::clone(looks),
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
            frame,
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
        let drawing = derived_for_kit(name, move || {
            if hover_shown.is_some_and(|shown| !shown.get()) {
                return ViewDrawing::default();
            }
            let context = DrawContext {
                size: size.get(),
                held,
                focused,
                frame,
            };
            draw_view(
                &drawn_looks,
                drawn_leaf.as_ref(),
                &context,
                shown_focus_ring,
            )
        });
        Self {
            hover_shown,
            size,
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
    pub fn mount(mut view: View<A>, frame: FrameValues, path: u64) -> Self {
        let (keeps_branch, holds) = (keeps_branch(&view, path), ViewsHeld::of(&view));
        let rows = view.rows.take().map(NodeRows::new);
        let looks = Rc::new(std::mem::take(&mut view.looks));
        let values = NodeValues::in_scope(ValuesOf::of(&mut view, frame, rows.as_ref(), &looks));
        let children = Self::mount_children(view.children, frame, path);
        Self {
            name: view.name,
            style: view.style,
            styled: values.styled,
            holds: holds.with_inside(children.iter().map(|child| child.holds)),
            children,
            measured: values.measured,
            leaf: view.leaf,
            looks,
            drawing: values.drawing,
            size: values.size,
            held: values.held,
            focused: values.focused,
            shown_focus_ring: values.shown_focus_ring,
            last_walk: LastWalk::default(),
            frame,
            path,
            layering: NodeLayering::new(view.layer, view.layer_while, values.group_numbers),
            press: view.press,
            press_taking: view.press_taking,
            on_key: view.on_key,
            on_pointer: view.on_pointer,
            on_secondary_press: view.on_secondary_press,
            description: view.description,
            described_place: view.described_place,
            hit: view.hit,
            reach: NodeReach::new(view.out_of_reach),
            paste_control_look: view.paste_control_look,
            shown_when: view.shown_when,
            overlays: view.overlays.into_iter().map(NodeOverlay::new).collect(),
            scroller: view.scroller.map(NodeScroller::new),
            panes: view.panes.filter(|panes| panes.finger_pan.is_some()),
            list: view.list.map(NodeList::new),
            rows,
            keyed: view.keyed,
            row_key: None,
            row_in_layer: None,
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
            drawn_rect_kept_in: view.drawn_rect_kept_in,
            visit_timing: view.visit_timing,
            kept_branch: keeps_branch.then(KeptBranch::boxed),
            _scope_owners: view.scope_owners,
        }
    }

    fn mount_children(children: Vec<View<A>>, frame: FrameValues, path: u64) -> Vec<Self> {
        children
            .into_iter()
            .enumerate()
            .map(|(index, child)| Self::mount(child, frame, child_path(path, index)))
            .collect()
    }

    /// Adds the names of the views whose drawing ran since the last time it was asked, in tree order.
    pub fn gather_drawn_again(&mut self, drawn_again: &mut Vec<String>) {
        if self.last_frame_left_branch_out() {
            return;
        }
        let runs = self.drawing.runs();
        if runs != self.last_walk.drawing_runs {
            drawn_again.push(self.shown_name());
            self.last_walk.drawing_runs = runs;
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

    /// The name of the view whose path is `key`, which is the key of the layer it declares, among this view, those
    /// inside it and those of its overlays.
    pub fn name_of_layer(&self, key: u64) -> Option<String> {
        if self.path == key {
            return Some(self.shown_name());
        }
        let mounted = self.overlays.iter().filter_map(NodeOverlay::mounted);
        (self.children.iter().chain(mounted)).find_map(|view| view.name_of_layer(key))
    }

    /// The name a script and a failing check give the view.
    pub fn shown_name(&self) -> String {
        self.row_key.map_or_else(
            || self.name.to_owned(),
            |key| format!("{} row {key}", self.name),
        )
    }

    const fn clips_children(&self) -> bool {
        self.scroller.is_some() || !matches!(self.clipping, Clipping::Free)
    }

    const fn clip_corner_radius(&self) -> f32 {
        match self.clipping {
            Clipping::ToOwnCapsule => self.rect.size.height / 2.0,
            Clipping::ToOwnRect | Clipping::Free => 0.0,
        }
    }

    fn is_hidden(&self) -> bool {
        self.last_walk.drawn_past_viewport
            || self.is_hidden_until_its_row_is_hovered()
            || self.reach.is_out_of_reach()
    }

    fn is_hidden_until_its_row_is_hovered(&self) -> bool {
        self.hover_shown
            .is_some_and(|shown| !shown.get_untracked_for_kit())
    }

    const fn in_own_coordinates(&self, point: Point) -> Point {
        moved_from_place(point, self.drawn_place)
    }

    /// Whether every leaf is at rest and no animated value a view keeps is moving, but for those in a list's rows drawn
    /// past its viewport.
    pub fn is_still(&self) -> bool {
        self.last_walk.drawn_past_viewport || self.holds_nothing_that_moves()
    }

    fn holds_nothing_that_moves(&self) -> bool {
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
                .is_none_or(|rows| !rows.glides_at(self.frame.time.get_untracked_for_kit()))
            && self.children.iter().all(Self::is_still)
            && self
                .overlays
                .iter()
                .filter_map(NodeOverlay::mounted)
                .all(Self::is_still)
    }

    const fn drawn_rect(&self) -> Rect {
        Rect::new(self.drawn_place, self.rect.size)
    }

    /// Whether a value this view or one under it lays out, draws or shows from has changed after the stamp `stamp`.
    pub fn reads_changed_after(&self, stamp: u64) -> bool {
        if self.branch_reads_unchanged_after(stamp) {
            return false;
        }
        let changed = |newest_read_stamp: u64| newest_read_stamp > stamp;
        self.measured
            .is_some_and(|measured| changed(measured.newest_read_stamp()))
            || self
                .styled
                .is_some_and(|styled| changed(styled.newest_read_stamp()))
            || changed(self.drawing.newest_read_stamp())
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
            || self.reach.changed_after(stamp)
            || self
                .paste_control_look
                .is_some_and(|look| changed(look.newest_read_stamp()))
            || self
                .scroller
                .as_ref()
                .is_some_and(|scroller| scroller.jump_asked_after(stamp))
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
