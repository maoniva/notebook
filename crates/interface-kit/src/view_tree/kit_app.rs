use std::rc::Rc;

use drawing::{DisplayItem, DisplayList};
use geometry::{Point, Rect, Size};
use host_contract::{
    App, EventOutcome, Frame, FrameRequest, Haptics, HitKind, HostEvent, HostEventKind,
    HostRequest, HostState, HostTime, Key, KeyEvent, NamedKey, TextInputDocument, ThreadWaker,
};
use reactive_values::{
    CheckSwitch, Reactive, ScopeOwner, check_derived_values, check_switch, revision, scope,
    set_interface_thread_wake, take_in_answers,
};
use taffy::TaffyTree;
use taffy::prelude::length;

use crate::animation::set_current_frame_time;
use crate::describing::{ControlDescriptions, ControlId, DescribesControls};
use crate::keyboard_focus::{FocusCause, KeyboardFocus};
use crate::view_tree::dragging::Dragging;
use crate::view_tree::layer::{FrameDrawing, LayerKind, ROOT_PATH, check_layer_keys};
use crate::view_tree::leaf::Leaf;
use crate::view_tree::leaf_context::{KitRequests, LeafContext};
use crate::view_tree::leaf_document::LeafDocument;
use crate::view_tree::node::{
    Described, KeyTaken, Layouts, Mounting, Node, ParentPlace, compute_layout,
};
use crate::view_tree::sent::{ActionRecord, Sent};
use crate::view_tree::view::View;
use crate::view_tree::wrapped::WrappedControl;

mod applying;
mod drag_events;
mod event_kinds;
mod leaf_events;
mod overlay_events;
mod row_holds;
mod views_among_wrapped;
mod warming_up;

use event_kinds::is_about_the_host;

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
/// It holds the keyboard's focus, whose main control is the root view, by its name with part 0, and whose stops are
/// the views described in tree order, unless a view is marked to have it at the start. A key goes to every wrapped
/// control first, the topmost first, then to the focus's own keys, then to the focused view, or the root while the
/// focus is on the main control, and up through the views around it, then to the app's `other_events`; Escape goes to
/// the focus's own keys only once the views did not take it.
///
/// While a leaf that holds a text input document has the focus, the kit starts the host's text input with it and
/// lends the host that document, and stops the text input when the focus leaves it.
///
/// The model's values are stamped after each action, and after each event and each frame's advance, since a wrapped
/// control changes a model it shares with the app by itself. On a host that draws the selection, the root's child
/// marked with [`View::draws_over_selection`] and every child after it are drawn into the frame's `over_selection`.
/// The frame's platform paste control is the first a view places, in tree order.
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
    frame_time: Reactive<HostTime>,
    now: HostTime,
    scale: Reactive<f32>,
    state: Option<HostState>,
    focus: KeyboardFocus,
    requests: KitRequests<A>,
    pointer_holder: Option<(Rc<dyn Leaf<A>>, Point)>,
    text_input_control: Option<ControlId>,
    lent_document: Option<LeafDocument<A>>,
    drawn_again: Vec<String>,
    dragging: Option<Dragging<A>>,
    row_hold: Option<row_holds::RowHold>,
    views_pointer: Option<views_among_wrapped::PointerOfViews>,
    root_scope: ScopeOwner,
    actions_pending: ActionRecord,
    actions_applied: Vec<String>,
}

impl<M, V, A> std::fmt::Debug for KitApp<M, V, A> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KitApp")
            .field("state", &self.state)
            .field("drawn_again", &self.drawn_again)
            .field("root_scope", &self.root_scope)
            .finish_non_exhaustive()
    }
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
        let ((values, frame_time, scale, tree), root_scope) = scope("root", || {
            let frame_time = Reactive::new_for_kit("frame time", HostTime::default());
            set_current_frame_time(frame_time, HostTime::default());
            let values = make_values(&model);
            let scale = Reactive::new_for_kit("device pixel scale", 1.0_f32);
            let tree = Node::mount(root(&values).layer(LayerKind::Root), frame_time, ROOT_PATH);
            (values, frame_time, scale, tree)
        });
        let mut layouts = TaffyTree::new();
        layouts.disable_rounding();
        let mut focus = KeyboardFocus::new(ControlId::new(tree.name, 0));
        if let Some(control) = tree.focused_at_start() {
            focus.move_to(control, FocusCause::App);
        }
        Self {
            model: Some(model),
            values,
            stamp_values,
            apply,
            other_events,
            keeps_last_frame,
            last_frame: None,
            tree,
            layouts,
            laid_out_area: None,
            frame_time,
            now: HostTime::default(),
            scale,
            state: None,
            focus,
            requests: KitRequests::new(),
            pointer_holder: None,
            text_input_control: None,
            lent_document: None,
            drawn_again: Vec::new(),
            dragging: None,
            row_hold: None,
            views_pointer: None,
            root_scope,
            actions_pending: None,
            actions_applied: Vec::new(),
        }
    }

    const fn model(&self) -> &M {
        self.model
            .as_ref()
            .expect("the model is back once its action is applied")
    }

    /// The views whose drawing ran for the last frame, in tree order.
    #[must_use]
    pub fn drawn_again(&self) -> &[String] {
        &self.drawn_again
    }

    /// Every wrapped control in the tree, in tree order, for an app that reads a control's own state, such as a test
    /// app's field selection, while its controls are wrapped; each can be downcast through `Any`.
    #[must_use]
    pub fn wrapped_controls(&self) -> Vec<&dyn WrappedControl> {
        let mut wrapped = Vec::new();
        self.tree.gather_wrapped(&mut wrapped);
        wrapped
    }

    fn views_descriptions(&self) -> ControlDescriptions {
        let mut descriptions = ControlDescriptions::default();
        self.tree.describe(
            None,
            self.focus.focused(),
            Described::ViewsAndLeaves,
            &mut descriptions,
        );
        self.tree.describe_overlays(
            self.focus.focused(),
            Described::ViewsAndLeaves,
            &mut descriptions,
        );
        let stops = descriptions.as_slice();
        let main = self.focus.main();
        let first_inside_root = usize::from(self.tree.is_described());
        for description in stops.iter().skip(first_inside_root) {
            debug_assert!(
                description.id != main,
                "a view inside the root describes the control `{}` part {}, the root's own id and the keyboard \
                 focus's main control: a described view needs a name of its own",
                main.control,
                main.part
            );
        }
        for (place, description) in stops.iter().enumerate() {
            debug_assert!(
                stops[..place]
                    .iter()
                    .all(|earlier| earlier.id != description.id),
                "two views describe the control `{}` part {}: a described view needs a name of its own",
                description.id.control,
                description.id.part
            );
        }
        descriptions
    }

    fn focus_keys(&mut self, key: &KeyEvent) -> bool {
        if !self.focus.may_move_on(key) {
            return false;
        }
        let stops = self.views_descriptions();
        self.focus.keep_among(&stops);
        self.focus.handle_key(key, &stops)
    }

    fn route_key(&mut self, key: &KeyEvent) -> bool {
        let escape = key.key == Key::Named(NamedKey::Escape);
        if !escape && self.focus_keys(key) {
            return true;
        }
        self.route_key_to_views(key) || (escape && self.focus_keys(key))
    }

    fn route_key_to_views(&mut self, key: &KeyEvent) -> bool {
        match self
            .tree
            .offer_key(self.focus.focused(), key, &mut self.requests)
        {
            KeyTaken::ByFocused => {
                self.focus.key_used();
                true
            }
            KeyTaken::ByViewAround => true,
            KeyTaken::NotHere if self.focus.focused() == self.focus.main() => {
                self.tree.take_key_as_focused(key, &mut self.requests)
            }
            KeyTaken::NotHere | KeyTaken::Ignored => false,
        }
    }

    fn take_kit_reply(&mut self, event: &HostEvent) -> bool {
        let HostEventKind::ServiceReply { id, result } = &event.kind else {
            return false;
        };
        if !KitRequests::<A>::is_kit_request(*id) {
            return false;
        }
        if let Some((leaf, place)) = self.requests.take_asker(*id) {
            leaf.reply(
                *id,
                result,
                &mut LeafContext::new(&mut self.requests, &leaf, place),
            );
        }
        true
    }

    fn route_to_views(&mut self, event: &HostEvent, input_taken: bool) -> bool {
        match &event.kind {
            HostEventKind::Pointer(pointer) => self.route_pointer(pointer, event.time, input_taken),
            HostEventKind::TextCommand(command) if !input_taken => {
                self.route_text_command(*command)
            }
            HostEventKind::Key(key) if !input_taken => self.route_key(key),
            HostEventKind::Scroll(scroll) if !input_taken => {
                self.tree.scroll_at(scroll, &mut self.requests)
            }
            _ => false,
        }
    }

    fn show_focus(&self) {
        let focused = self.focus.focused();
        self.tree
            .show_focus(focused, self.focus.shows() && focused != self.focus.main());
    }

    fn lay_out(&mut self, area: Size, scale: f32) {
        let mounting = Mounting {
            frame_time: self.frame_time,
            time: self.now,
            host_state: self.state,
        };
        let root = self.tree.update_layout_tree(&mut self.layouts, mounting);
        if self.laid_out_area != Some(area) {
            let mut style = self.tree.style.taffy_style();
            style.size = taffy::Size {
                width: length(area.width),
                height: length(area.height),
            };
            self.layouts
                .set_style(root, style)
                .expect("the root's layout node is in the layout tree");
            self.laid_out_area = Some(area);
        }
        compute_layout(&mut self.layouts, root, area);
        let origin = Point::new(0.0, 0.0);
        let place = ParentPlace {
            origin,
            in_layer: origin,
            layer_drawn: origin,
            shown: Rect::new(origin, area),
            scale,
            host_state: self.state,
        };
        self.tree.read_layout(&mut self.layouts, place);
        for overlay in self.tree.overlays_mut() {
            overlay.lay_out_overlay(&mut self.layouts, area, place);
        }
    }

    fn want_frame(&mut self) {
        self.requests.want_frame();
    }
}

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> App for KitApp<M, V, A> {
    fn handle_event(&mut self, event: HostEvent) -> EventOutcome {
        set_current_frame_time(self.frame_time, event.time);
        self.now = event.time;
        let revision_before = revision();
        self.take_written_text_input();
        self.take_finger_held(event.time);
        if let HostEventKind::Started(state) | HostEventKind::StateChanged(state) = &event.kind {
            self.state = Some(*state);
            self.requests
                .set_plays_haptics(state.abilities.haptics == Haptics::Played);
            self.tree.follow_host(state);
            self.want_frame();
        }
        if event.kind == HostEventKind::WokenByThread && take_in_answers() {
            self.want_frame();
        }
        self.follow_wrapped_focus();
        let focused_before = self.focus.focused();
        let (mut outcome, taken_by_wrapped) = self.route_among_wrapped(&event);
        if !taken_by_wrapped
            && outcome == EventOutcome::Ignored
            && let Some(action) = (self.other_events)(self.model(), &event)
        {
            self.requests.send(Sent::Action(action));
            outcome = EventOutcome::Handled;
        }
        self.follow_text_input();
        self.tell_wrapped_of_views(Some(focused_before));
        self.apply_sent_actions();
        self.follow_wrapped_focus();
        if take_in_answers() {
            self.want_frame();
        }
        self.stamp();
        self.show_focus();
        if self.tree.reads_changed_after(revision_before) || is_about_the_host(&event) {
            self.want_frame();
            if let Some(state) = self.state {
                self.lay_out(state.area.size, state.area.scale.0);
                self.follow_text_input();
                self.tell_wrapped_of_views(None);
            }
        }
        if self.tree.take_reveals(event.time) {
            self.want_frame();
        }
        outcome
    }

    fn draw_frame(&mut self, request: FrameRequest) -> Frame {
        set_current_frame_time(self.frame_time, request.time);
        self.frame_time.set(request.time);
        self.now = request.time;
        if let Some(pending) = &mut self.actions_pending {
            self.actions_applied = std::mem::take(pending);
        }
        self.tree.advance_wrapped(request.time);
        self.tree.advance_scrollers(request.time);
        self.stamp();
        let state = self
            .state
            .expect("the host starts the app before asking for a frame");
        if (self.keeps_last_frame)(self.model())
            && let Some(last) = &self.last_frame
        {
            self.drawn_again.clear();
            return last.clone();
        }
        self.lay_out(state.area.size, state.area.scale.0);
        self.follow_text_input();
        self.tell_wrapped_of_views(None);
        self.scale.set(state.area.scale.0);
        let origin = Point::new(0.0, 0.0);
        let frame = FrameDrawing {
            scale: state.area.scale.0,
            scale_stamp: self.scale.changed_at(),
            shown_area: Rect::new(origin, state.area.size),
        };
        self.show_focus();
        let over_selection_from = state
            .abilities
            .draws_selection
            .then(|| self.tree.first_child_over_selection())
            .flatten();
        let (mut root_group, mut over_selection) =
            self.tree.root_groups(&frame, over_selection_from);
        for overlay in self.tree.overlays_mut() {
            let group = DisplayItem::Group(overlay.overlay_group(&frame));
            if over_selection_from.is_some() {
                over_selection.push(group);
            } else {
                root_group.items.push(group);
            }
        }
        let mut display_list = DisplayList::new();
        display_list.push(DisplayItem::Group(root_group));
        self.drawn_again.clear();
        self.tree.gather_drawn_again(&mut self.drawn_again);
        if check_switch() == CheckSwitch::On
            && let Err(failure) =
                check_layer_keys(&display_list)
                .and_then(|()| self.tree.check_layer_items(None))
                .and_then(|()| {
                    self.tree
                        .overlays_mut()
                        .into_iter()
                        .try_for_each(|overlay| overlay.check_layer_items(None))
                })
        {
            panic!("{failure}");
        }
        if let Err(missed) = check_derived_values() {
            panic!("{missed}");
        }
        if !self.tree.is_still() {
            self.want_frame();
        }
        let frame = Frame {
            size: state.area.size,
            scale: state.area.scale,
            display_list,
            paste_control: self.tree.paste_control(),
            over_selection,
        };
        self.last_frame = Some(frame.clone());
        frame
    }

    fn text_input(&mut self) -> Option<&mut dyn TextInputDocument> {
        self.lend_text_input()
    }

    fn hit_kind(&self, point: Point) -> HitKind {
        self.tree
            .topmost_open_overlay()
            .and_then(|overlay| overlay.hit_kind_at(point))
            .or_else(|| self.tree.hit_kind_at(point))
            .unwrap_or(HitKind::Background)
    }

    fn drain_requests(&mut self, requests: &mut Vec<HostRequest>) {
        self.take_written_text_input();
        self.tell_text_input_of_changes();
        let mut wrapped_requests = Vec::new();
        let mut wake = None;
        self.tree.drain_wrapped(&mut wrapped_requests);
        self.tree.drain_scrollers(&mut wrapped_requests, &mut wake);
        for request in wrapped_requests {
            match request {
                HostRequest::Frame => self.want_frame(),
                HostRequest::WakeAt(at) => {
                    wake = Some(wake.map_or(at, |earlier: HostTime| earlier.min(at)));
                }
                request => self.requests.request(request),
            }
        }
        if let Some(at) = wake {
            self.requests.request(HostRequest::WakeAt(at));
        }
        self.requests.drain_host_requests(requests);
    }

    fn wake_from_threads_with(&mut self, waker: ThreadWaker) {
        set_interface_thread_wake(move || waker.wake());
    }
}

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> DescribesControls
    for KitApp<M, V, A>
{
    fn control_descriptions(&self) -> ControlDescriptions {
        let mut descriptions = ControlDescriptions::default();
        self.tree.describe(
            None,
            self.focus.focused(),
            Described::Everything,
            &mut descriptions,
        );
        self.tree.describe_overlays(
            self.focus.focused(),
            Described::Everything,
            &mut descriptions,
        );
        descriptions
    }
}
