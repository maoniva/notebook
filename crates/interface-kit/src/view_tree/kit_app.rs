use std::cell::Cell;
use std::rc::Rc;

use geometry::{Point, Size};
use host_contract::{
    App, AppArea, EventOutcome, Frame, FrameRequest, Haptics, HitKind, HostEvent, HostEventKind,
    HostRequest, HostTime, Key, KeyEvent, NamedKey, PointerEvent, PointerId, TextInputDocument,
    ThreadWaker,
};
use part_timing::{time_part, time_part_and_its_steps, time_step};
use reactive_values::{
    Reactive, ScopeOwner, revision, scope, set_interface_thread_wake, take_in_answers,
};
use taffy::TaffyTree;

use crate::animation::set_current_frame_time;
use crate::describing::{ControlDescriptions, ControlId, DescribedControls, DescribesControls};
use crate::keyboard_focus::KeyboardFocus;
use crate::theme::Theme;
use crate::view_tree::dragging::BegunDrag;
use crate::view_tree::layer::{LayerKind, ROOT_PATH};
use crate::view_tree::leaf::{FrameValues, Leaf};
use crate::view_tree::leaf_context::KitRequests;
use crate::view_tree::leaf_document::LeafDocument;
use crate::view_tree::node::{HostStateSeen, KeyTaken, Layouts, Node};
use crate::view_tree::panned_panes::PanesParts;
use crate::view_tree::sent::{ActionRecord, Sent};
use crate::view_tree::view::View;
use crate::view_tree::views_seen::FocusSeen;

mod applying;
mod described_controls;
mod drag_events;
mod draining;
mod event_kinds;
mod focus_at_start;
mod following;
mod frame_parts;
mod held_presses;
mod hit_kinds;
mod laying_out;
mod leaf_events;
mod leaf_hover;
mod overlay_closing;
mod overlay_events;
mod overlay_views;
mod overlays_mounted;

use overlays_mounted::OverlaysMounted;
mod panes_fingers;
mod readers;
mod routing;
mod row_holds;
mod scroller_pulls;
mod scrolling_to_focus;
mod timed_parts;
mod views_followers;
mod warming_up;
mod window_focus;

use event_kinds::{
    is_about_the_host, is_key_press, is_platform_editing_or_menu_bar_choice, is_pointer_or_scroll,
};
use timed_parts::{
    APPLY_KEY, CHECK_READS_CHANGED, DRAIN_REQUESTS, ROUTE_EVENT, SHOW_FOCUS,
    TELL_FOLLOWERS_OF_VIEWS,
};

pub(super) struct LeafHold<A> {
    leaf: Rc<dyn Leaf<A>>,
    leaf_place: Point,
    last_event: PointerEvent,
}

impl<A> Clone for LeafHold<A> {
    fn clone(&self) -> Self {
        Self {
            leaf: Rc::clone(&self.leaf),
            leaf_place: self.leaf_place,
            last_event: self.last_event,
        }
    }
}

impl<A> LeafHold<A> {
    fn holds(&self, pointer: PointerId) -> bool {
        self.last_event.pointer == pointer
    }
}

/// What an app gives the kit's app: its model and the plain functions around it.
#[derive(Debug)]
pub struct KitParts<M, V, A> {
    /// The interface model the app starts with.
    pub model: M,
    /// Makes the model's reactive values, in the root's scope, from the model.
    pub make_values: fn(&M) -> V,
    /// Writes the model into its reactive values after each event, action and frame's advance, each value stamped only
    /// if it changed.
    pub stamp_values: fn(&M, &V),
    /// Sets up the root view, given the model's values.
    pub root: fn(&V) -> View<A>,
    /// Applies an action to the model, giving back the new model (ADR 0014).
    pub apply: fn(M, A) -> M,
    /// The action, if any, for a host event that no view takes, such as a wake from another thread.
    pub other_events: fn(&M, &HostEvent) -> Option<A>,
    /// Whether the host is handed the frame drawn last again, in place of a new one, as while the blocks of a far
    /// place are read (ADR 0013).
    pub keeps_last_frame: fn(&M) -> bool,
}

/// An app run as a view tree: it implements the host contract for a root set-up and the app's model, lays the tree
/// out, routes events through it and draws it (`docs/design/components.md`).
///
/// It holds the keyboard's focus, whose main control is the root view, by its name with part 0, and whose stops are the
/// views described in tree order, unless a view is marked to have it at the start. A key goes to the focus's own keys
/// first, then to the leaves inside the focused view, then to the focused view, or the root while the focus is on the
/// main control, and up through the views around it, then to the app's `other_events`; Escape goes to the
/// focus's own keys only once the views did not take it. An open overlay of views that names its closing action is
/// closed by the Escape none of its views took, before the views under it are offered it, and an overlay of views that
/// closes with the focus on one of its views gives the focus back to the open overlay it came from, or to the control
/// that had the text input before, else to its opener. Any other Escape, and a focused view that is gone or disabled,
/// give the focus back to the view marked to have it at the start while that may have it, else to the main control.
///
/// While a leaf that holds a text input document has the focus, the kit starts the host's text input with it and
/// lends the host that document, and stops the text input when the focus leaves it.
///
/// The model's values are stamped after each action, and after each event and each frame's advance, since a leaf,
/// such as the notebook view's, changes a model it shares with the app by itself.
///
/// On a host that draws the selection, the view of the leaf whose text input document the kit lends the host is
/// followed by the slot of the platform's selection views, at the view's place. On a host whose paste control is the
/// platform's, the slot of the paste control the first view in tree order places ends the root's list. A view whose
/// group holds a slot gets no layer group, but for the root.
pub struct KitApp<M, V, A> {
    model: Option<M>,
    values: V,
    stamp_values: fn(&M, &V),
    apply: fn(M, A) -> M,
    other_events: fn(&M, &HostEvent) -> Option<A>,
    keeps_last_frame: fn(&M) -> bool,
    last_frame: Option<Frame>,
    tree: Node<A>,
    layouts: Layouts,
    laid_out_area: Option<Size>,
    frame: FrameValues,
    now: HostTime,
    host_state: HostStateSeen,
    focus: KeyboardFocus,
    window_focused: bool,
    requests: KitRequests<A>,
    leaf_hold: Option<LeafHold<A>>,
    hovered_leaf: Option<leaf_hover::HoveredLeaf<A>>,
    overlays_mounted: OverlaysMounted,
    focus_way_into_overlays: overlay_closing::FocusWayIntoOverlays,
    overlay_may_show_focus: Cell<bool>,
    held_press: Option<held_presses::HeldPress>,
    release_press: Option<held_presses::ReleasePress<A>>,
    text_input_taker: Option<leaf_events::TextInputTaker>,
    lent_document: Option<LeafDocument<A>>,
    drawn_again: Vec<String>,
    dragging: Option<BegunDrag<A>>,
    row_hold: Option<row_holds::RowHold>,
    pointer_with_taken_press: Option<PointerId>,
    touched_panes: Option<PanesParts<A>>,
    focus_requests: views_followers::FocusRequestsHeld,
    following: following::PointerFollowing<A>,
    root_scope: ScopeOwner,
    actions_pending: ActionRecord,
    actions_applied: Vec<String>,
}

impl<M, V, A> std::fmt::Debug for KitApp<M, V, A> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KitApp")
            .field("host_state", &self.host_state)
            .field("drawn_again", &self.drawn_again)
            .field("root_scope", &self.root_scope)
            .finish_non_exhaustive()
    }
}

struct BeforeEvent {
    revision: u64,
    focus: FocusSeen,
}

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    /// The app with `parts`, its root set up in a scope of its own with the model's values.
    #[must_use]
    pub fn new(parts: KitParts<M, V, A>) -> Self {
        let KitParts {
            model,
            make_values,
            stamp_values,
            root,
            apply,
            other_events,
            keeps_last_frame,
        } = parts;
        let ((values, frame, (tree, every_pointer)), root_scope) = scope("root", || {
            let frame = FrameValues {
                time: Reactive::new_for_kit("frame time", HostTime::default()),
                device_scale: Reactive::new_for_kit("device pixel scale", 1.0_f32),
            };
            set_current_frame_time(frame.time, HostTime::default());
            let values = make_values(&model);
            let mut root_view = root(&values);
            let every_pointer = root_view.on_any_pointer.take();
            let tree = Node::mount(root_view.layer(LayerKind::Root), frame, ROOT_PATH);
            (values, frame, (tree, every_pointer))
        });
        let focus = KeyboardFocus::new(ControlId::new(tree.name, 0));
        Self {
            model: Some(model),
            values,
            stamp_values,
            apply,
            other_events,
            keeps_last_frame,
            last_frame: None,
            tree,
            layouts: unrounded_layouts(),
            laid_out_area: None,
            frame,
            now: HostTime::default(),
            host_state: HostStateSeen::default(),
            focus,
            window_focused: false,
            requests: KitRequests::new(),
            leaf_hold: None,
            hovered_leaf: None,
            overlays_mounted: OverlaysMounted::default(),
            focus_way_into_overlays: overlay_closing::FocusWayIntoOverlays::default(),
            overlay_may_show_focus: Cell::new(false),
            held_press: None,
            release_press: None,
            text_input_taker: None,
            lent_document: None,
            drawn_again: Vec::new(),
            dragging: None,
            row_hold: None,
            pointer_with_taken_press: None,
            touched_panes: None,
            focus_requests: views_followers::FocusRequestsHeld::default(),
            following: following::PointerFollowing::new(every_pointer),
            root_scope,
            actions_pending: None,
            actions_applied: Vec::new(),
        }
        .with_focus_started_if_described()
    }

    const fn model(&self) -> &M {
        self.model
            .as_ref()
            .expect("the model is back once its action is applied")
    }

    fn focus_keys(&mut self, key: &KeyEvent) -> bool {
        if !self.focus.may_move_on(key) {
            return false;
        }
        if !KeyboardFocus::is_moved_by(key) {
            let focused = self.focus.focused();
            if focused != self.focus.main() && !self.describes_enabled(focused) {
                self.focus.keep_among(&self.described_controls());
            }
            return false;
        }
        let described = self.checked_descriptions();
        self.focus.keep_among(&DescribedControls::of(&described));
        let overlay_stops = KeyboardFocus::moves_among_stops(key)
            .then(|| self.describe_topmost_overlay_of_views())
            .flatten();
        self.focus
            .handle_key(key, overlay_stops.as_ref().unwrap_or(&described))
    }

    fn route_key(&mut self, key: &KeyEvent) -> bool {
        let escape = key.key == Key::Named(NamedKey::Escape);
        if !escape && self.focus_keys(key) {
            return true;
        }
        if escape && self.offer_key_to_held_leaf(key) {
            return true;
        }
        self.route_key_to_views(key) || (escape && self.focus_keys(key))
    }

    fn route_key_to_views(&mut self, key: &KeyEvent) -> bool {
        let focused = self.focus.focused();
        let taken_in_topmost_overlay = self
            .overlays_mounted
            .open_overlays_of_views(&self.tree)
            .last()
            .map_or(KeyTaken::NotHere, |topmost| {
                topmost.offer_key(focused, key, &mut self.requests)
            });
        let taken = match taken_in_topmost_overlay {
            KeyTaken::NotHere | KeyTaken::Ignored => {
                if self.escape_closes_overlay_of_views(key) {
                    return true;
                }
                self.offer_key_under_topmost_overlay_of_views(focused, key)
            }
            _ => taken_in_topmost_overlay,
        };
        match taken {
            KeyTaken::ByFocused => {
                self.focus.key_used();
                true
            }
            KeyTaken::ByViewAround | KeyTaken::ByLeafInside => true,
            KeyTaken::NotHere if self.focus.focused() == self.focus.main() => {
                self.tree.take_key_as_focused(key, &mut self.requests)
            }
            KeyTaken::NotHere | KeyTaken::Ignored => false,
        }
    }

    fn offer_key_under_topmost_overlay_of_views(
        &mut self,
        focused: ControlId,
        key: &KeyEvent,
    ) -> KeyTaken {
        self.overlays_mounted
            .open_overlays_of_views(&self.tree)
            .into_iter()
            .rev()
            .skip(1)
            .map(|lower| lower.offer_key(focused, key, &mut self.requests))
            .find(|taken| !matches!(taken, KeyTaken::NotHere | KeyTaken::Ignored))
            .unwrap_or_else(|| {
                if self.an_overlay_of_views_keeps_key(key) {
                    KeyTaken::ByViewAround
                } else {
                    self.tree.offer_key(focused, key, &mut self.requests)
                }
            })
    }

    fn route_to_views(&mut self, event: &HostEvent) -> bool {
        match &event.kind {
            HostEventKind::Pointer(pointer) => self.route_pointer(pointer, event.time),
            HostEventKind::TextCommand(command) => self.route_text_command(*command),
            HostEventKind::Key(key) => self.route_key(key),
            HostEventKind::Scroll(scroll) => {
                let views = self.overlays_mounted.views_at(&self.tree, scroll.position);
                views.scroll_at(scroll, &mut self.requests)
            }
            _ if is_platform_editing_or_menu_bar_choice(event) => self.route_platform_event(event),
            _ => false,
        }
    }

    fn show_focus(&self) {
        let ring_theme = self
            .host_state
            .state()
            .map_or(Theme::LIGHT, Theme::for_host);
        self.tree
            .show_focus(self.focus.focused(), self.focus.ring_shows(), &ring_theme);
        self.show_focus_in_overlay_of_views(&ring_theme);
    }

    fn untimed_handle_event(&mut self, event: &HostEvent) -> EventOutcome {
        set_current_frame_time(self.frame.time, event.time);
        self.now = event.time;
        let before = BeforeEvent {
            revision: revision(),
            focus: self.focus_seen(),
        };
        self.take_written_text_input();
        self.take_finger_held(event.time);
        self.follow_window_focus(event);
        if let HostEventKind::Started(state) | HostEventKind::StateChanged(state) = &event.kind {
            self.host_state.follow(state.clone());
            self.requests
                .set_plays_haptics(state.abilities.haptics == Haptics::Played);
            self.tree.follow_host(state);
            self.want_frame();
        }
        if event.kind == HostEventKind::WokenByThread && take_in_answers() {
            self.want_frame();
        }
        let mut outcome = time_step(ROUTE_EVENT, || self.route(event));
        if outcome == EventOutcome::Ignored
            && let Some(action) = (self.other_events)(self.model(), event)
        {
            self.requests.send(Sent::Action(action));
            outcome = EventOutcome::Handled;
        }
        self.follow_text_input();
        let nothing_took_it = outcome == EventOutcome::Ignored && !is_about_the_host(event);
        if nothing_took_it && !self.changed_a_value_or_the_focus_since(&before) {
            self.tell_followers_of_a_moved_focus();
        } else {
            time_step(TELL_FOLLOWERS_OF_VIEWS, || self.tell_followers_of_views());
        }
        self.apply_sent_actions();
        self.take_focus_requests_to_apply_later();
        if take_in_answers() {
            self.want_frame();
        }
        self.stamp();
        self.let_go_of_release_press_on_a_view_that_lets_go();
        if !nothing_took_it || self.changed_a_value_or_the_focus_since(&before) {
            time_step(SHOW_FOCUS, || self.show_focus());
        }
        let reads_changed = revision() != before.revision
            && time_step(CHECK_READS_CHANGED, || {
                self.tree.reads_changed_after(before.revision)
            });
        if reads_changed || self.focus.scroll_to_focus_wanted() || is_about_the_host(event) {
            self.want_frame();
            if let Some(area) = self.host_state.area() {
                self.lay_out_after_event(area);
            }
        }
        if self.tree.take_reveals(event.time) {
            self.want_frame();
        }
        outcome
    }

    fn lay_out_after_event(&mut self, area: AppArea) {
        self.lay_out_and_start_focus(area);
        self.scroll_to_moved_focus(area);
        self.let_go_of_drag_whose_handle_is_gone();
        self.follow_text_input();
        self.tell_followers_of_views();
        self.scroll_to_focus_moved_by_followers(area);
    }

    fn changed_a_value_or_the_focus_since(&self, before: &BeforeEvent) -> bool {
        revision() != before.revision || self.focus_seen() != before.focus
    }

    fn want_frame(&mut self) {
        self.requests.want_frame();
    }
}

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> App for KitApp<M, V, A> {
    fn handle_event(&mut self, event: HostEvent) -> EventOutcome {
        (self.focus).set_event_scrolls_to_focus(!is_pointer_or_scroll(&event));
        if is_key_press(&event) {
            return time_part_and_its_steps(APPLY_KEY, || self.untimed_handle_event(&event));
        }
        self.untimed_handle_event(&event)
    }

    fn draw_frame(&mut self, request: FrameRequest) -> Frame {
        self.draw_and_keep_frame(request)
    }

    fn text_input(&mut self) -> Option<&mut dyn TextInputDocument> {
        self.lend_text_input()
    }

    fn hit_kind(&self, point: Point) -> HitKind {
        self.topmost_hit_kind(point)
    }

    fn is_bare_paper(&self, point: Point) -> bool {
        self.topmost_bare_paper(point)
    }

    fn drain_requests(&mut self, requests: &mut Vec<HostRequest>) {
        time_part(DRAIN_REQUESTS, || {
            let written = self
                .lent_document
                .as_ref()
                .is_some_and(|document| document.written);
            self.take_written_text_input();
            self.tell_text_input_of_changes(written);
            self.take_requests_of_leaves_and_scrollers();
            self.requests.drain_host_requests(requests);
        });
    }

    fn wake_from_threads_with(&mut self, waker: ThreadWaker) {
        set_interface_thread_wake(move || waker.wake());
    }
}

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> DescribesControls
    for KitApp<M, V, A>
{
    fn control_descriptions(&self) -> ControlDescriptions {
        self.describe_tree_and_overlays()
    }
}

fn unrounded_layouts() -> Layouts {
    let mut layouts = TaffyTree::new();
    layouts.disable_rounding();
    layouts
}
