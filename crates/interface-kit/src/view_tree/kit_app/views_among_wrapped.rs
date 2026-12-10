use host_contract::{
    EventOutcome, HostEvent, HostEventKind, HostTime, PointerButton, PointerEvent, PointerId,
    PointerKind, PointerPhase,
};

use crate::describing::{ControlDescriptions, ControlId};
use crate::keyboard_focus::FocusCause;
use crate::view_tree::kit_app::KitApp;
use crate::view_tree::kit_app::event_kinds::{is_about_the_app, is_scroll};
use crate::view_tree::views_seen::{FocusRequest, FocusSeen, ViewsSeen};

/// Where the root's children split for an event while views lie among wrapped controls: the wrapped controls in the
/// children from `views_at` up are offered it first, then the views, then the wrapped controls under them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewsFirst {
    views_at: usize,
}

/// The focus requests the kit took from its wrapped controls and has not yet applied.
#[derive(Debug, Default)]
pub struct FocusRequestsHeld {
    taken: Vec<FocusRequest>,
    waiting: Option<FocusMove>,
    frames_drawn: u64,
}

/// A move of the focus that a wrapped control asked for, kept while no view describes its control until a view does, a
/// newer request replaces it, or a frame drawn after the one it was taken in ends without it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FocusMove {
    control: ControlId,
    cause: FocusCause,
    taken_in_frame: u64,
}

/// A pointer pressed on the views, and whether the wrapped controls under them share it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PointerOfViews {
    pointer: PointerId,
    shared: bool,
}

impl PointerOfViews {
    pub fn holds(&self, pointer: PointerId) -> bool {
        self.pointer == pointer
    }
}

/// The Cancel of `pointer`'s touch, sent to whatever it began.
pub const fn cancelled(pointer: &PointerEvent) -> PointerEvent {
    PointerEvent {
        phase: PointerPhase::Cancel,
        button: None,
        ..*pointer
    }
}

/// The Leave of `pointer`, sent to what it was over.
pub const fn leave_of(pointer: &PointerEvent) -> PointerEvent {
    PointerEvent {
        phase: PointerPhase::Leave,
        button: None,
        ..*pointer
    }
}

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) fn route_among_wrapped(&mut self, event: &HostEvent) -> (EventOutcome, bool) {
        if self.offer_finger_held_by_panes(event) {
            self.send_any_pointer(event);
            self.let_go_of_release_press_when_its_pointer_lifts(event);
            return (EventOutcome::Handled, false);
        }
        let views_first = self.views_first(event);
        self.let_go_when_the_pressing_pointer_lifts(event);
        if let Some(outcome) = self.outcome_an_overlay_settles(event) {
            self.let_go_of_release_press_when_its_pointer_lifts(event);
            return (outcome, false);
        }
        let mut settled = if self.take_reply_of_a_leaf(event) {
            Some(EventOutcome::Handled)
        } else {
            self.send_any_pointer(event);
            self.offer_to_wrapped_over(event, views_first)
        };
        if settled.is_none() {
            self.offer_finger_down_to_panes(event);
        }
        let mut taken_by_wrapped = settled.is_some();
        let taken_by_scroller =
            (!taken_by_wrapped || is_about_the_app(event)) && self.tree.offer_to_scrollers(event);
        if taken_by_scroller && let HostEventKind::Pointer(pointer) = &event.kind {
            self.let_go_of_release_press_held_by(pointer.pointer);
        }
        let input_taken = taken_by_wrapped || taken_by_scroller && is_scroll(event);
        let taken_by_views = self.route_to_views(event, input_taken) || taken_by_scroller;
        self.let_go_of_release_press_when_its_pointer_lifts(event);
        self.leave_pressed_finger_to_its_press(event);
        self.cancel_finger_under_swipe(event);
        if !taken_by_wrapped
            && let Some(under) = self.offer_to_wrapped_under(event, views_first, taken_by_views)
        {
            settled = Some(under);
            taken_by_wrapped = true;
        }
        let outcome = if taken_by_views {
            EventOutcome::Handled
        } else {
            settled.unwrap_or(EventOutcome::Ignored)
        };
        (outcome, taken_by_wrapped)
    }

    pub(super) fn views_first(&self, event: &HostEvent) -> Option<ViewsFirst> {
        let pointer = match &event.kind {
            HostEventKind::Pointer(pointer) => pointer,
            HostEventKind::Scroll(scroll) => {
                return self
                    .tree
                    .topmost_view_child_scrolled_at(scroll.position)
                    .map(|views_at| ViewsFirst { views_at });
            }
            _ => return None,
        };
        if self.views_hold_pointer(pointer) {
            return Some(ViewsFirst {
                views_at: self.tree.child_count(),
            });
        }
        if matches!(pointer.phase, PointerPhase::Leave | PointerPhase::Cancel) {
            return None;
        }
        let taking_views = self.tree.topmost_view_child_at(pointer.position);
        let panned_panes = if pointer.kind == PointerKind::Finger {
            self.tree
                .topmost_view_child_panned_by_finger_at(pointer.position)
        } else {
            None
        };
        taking_views
            .max(panned_panes)
            .map(|views_at| ViewsFirst { views_at })
    }

    fn views_hold_pointer(&self, pointer: &PointerEvent) -> bool {
        if pointer.phase == PointerPhase::Down {
            return pointer.button != Some(PointerButton::Primary)
                && self.following.holds(pointer.pointer);
        }
        self.views_pointer
            .is_some_and(|held| held.holds(pointer.pointer))
            || self
                .row_hold
                .is_some_and(|hold| hold.holds(pointer.pointer))
            || self
                .leaf_hold
                .as_ref()
                .is_some_and(|hold| hold.holds(pointer.pointer))
            || self.following.holds(pointer.pointer)
            || self.dragging.is_some()
    }

    pub(super) fn offer_to_wrapped_over(
        &mut self,
        event: &HostEvent,
        views_first: Option<ViewsFirst>,
    ) -> Option<EventOutcome> {
        match views_first {
            Some(ViewsFirst { views_at }) => {
                let count = self.tree.child_count();
                self.tree
                    .offer_to_wrapped_in(event, (views_at + 1).min(count)..count)
            }
            None => self.tree.offer_to_wrapped(event),
        }
    }

    pub(super) fn offer_to_wrapped_under(
        &mut self,
        event: &HostEvent,
        views_first: Option<ViewsFirst>,
        taken_by_views: bool,
    ) -> Option<EventOutcome> {
        let ViewsFirst { views_at } = views_first?;
        let under = 0..views_at.min(self.tree.child_count());
        match self.follow_pointer_of_views(event, taken_by_views) {
            None if !taken_by_views => self.tree.offer_to_wrapped_in(event, under),
            Some(PointerOfViews { shared: true, .. }) => {
                let outcome = self.tree.offer_to_wrapped_in(event, under);
                if let HostEventKind::Pointer(pointer) = &event.kind
                    && pointer.phase == PointerPhase::Move
                    && outcome == Some(EventOutcome::Handled)
                {
                    self.views_pointer = None;
                    self.let_go_of_row(pointer);
                }
                None
            }
            _ => None,
        }
    }

    fn follow_pointer_of_views(
        &mut self,
        event: &HostEvent,
        taken_by_views: bool,
    ) -> Option<PointerOfViews> {
        let HostEventKind::Pointer(pointer) = &event.kind else {
            return None;
        };
        if pointer.phase == PointerPhase::Down {
            if !taken_by_views {
                return None;
            }
            let held = PointerOfViews {
                pointer: pointer.pointer,
                shared: pointer.kind == PointerKind::Finger
                    && self
                        .row_hold
                        .is_some_and(|hold| hold.holds(pointer.pointer)),
            };
            self.views_pointer = Some(held);
            return Some(held);
        }
        let held = self
            .views_pointer
            .filter(|held| held.holds(pointer.pointer))?;
        if matches!(pointer.phase, PointerPhase::Up | PointerPhase::Cancel) {
            self.views_pointer = None;
        }
        Some(held)
    }

    pub(super) fn cancel_finger_under_swipe(&mut self, event: &HostEvent) {
        let HostEventKind::Pointer(pointer) = &event.kind else {
            return;
        };
        let shared = self
            .views_pointer
            .is_some_and(|held| held.holds(pointer.pointer) && held.shared);
        if !shared || !self.row_leans_into_swipe(pointer) {
            return;
        }
        if let Some(held) = &mut self.views_pointer {
            held.shared = false;
        }
        self.cancel_for_wrapped(pointer, event.time);
    }

    pub(super) fn cancel_for_wrapped(&mut self, pointer: &PointerEvent, time: HostTime) {
        let cancel = HostEvent {
            time,
            kind: HostEventKind::Pointer(cancelled(pointer)),
        };
        let _ = self.tree.offer_to_wrapped(&cancel);
    }

    pub(super) fn row_leans_into_swipe(&self, pointer: &PointerEvent) -> bool {
        self.row_hold.is_some_and(|hold| {
            self.tree
                .list_of_path(hold.list())
                .is_some_and(|list| list.swiping().finger_leans_into_swipe(pointer))
        })
    }

    pub(super) fn tell_wrapped_of_views(&mut self) {
        if !self.tree.holds_views_follower() {
            return;
        }
        self.apply_wrapped_focus_requests();
        self.tree.tell_views_followers(&self.views_seen());
        if self.apply_wrapped_focus_requests() {
            self.tree.tell_views_followers(&self.views_seen());
        }
    }

    fn views_seen(&self) -> ViewsSeen {
        ViewsSeen {
            descriptions: self.views_descriptions(),
            focus: FocusSeen {
                focused: self.focus.focused(),
                ring_shows: self.focus.ring_shows(),
            },
        }
    }

    pub(super) fn take_focus_requests_made_by_actions(&mut self) {
        let taken_before = self.focus_requests.taken.len();
        self.tree
            .take_followers_focus_requests(&mut self.focus_requests.taken);
        if self.focus_requests.taken.len() > taken_before {
            self.want_frame();
        }
    }

    pub(super) fn tell_views_followers_and_end_stale_focus_wait(&mut self) {
        self.focus_requests.frames_drawn += 1;
        self.tell_wrapped_of_views();
        self.focus_requests.end_wait_taken_before_this_frame();
    }

    fn apply_wrapped_focus_requests(&mut self) -> bool {
        let mut requests = std::mem::take(&mut self.focus_requests.taken);
        self.tree.take_followers_focus_requests(&mut requests);
        let waiting = self.focus_requests.waiting.take();
        if requests.is_empty() && waiting.is_none() {
            return false;
        }
        let before = (self.focus.focused(), self.focus.ring_shows());
        let described = self.views_descriptions();
        if requests.is_empty()
            && let Some(waiting) = waiting
        {
            self.move_focus_or_wait(waiting, &described);
        }
        let taken_in_frame = self.focus_requests.frames_drawn;
        for request in requests {
            self.focus_requests.waiting = None;
            match request {
                FocusRequest::MoveTo { control, cause } => {
                    let focus_move = FocusMove {
                        control,
                        cause,
                        taken_in_frame,
                    };
                    self.move_focus_or_wait(focus_move, &described);
                    if self.focus_requests.waiting.is_some() {
                        self.want_frame();
                    }
                }
                FocusRequest::BackToStart { cause } => {
                    self.focus.go_back_to_start(&described, cause);
                }
            }
        }
        if (self.focus.focused(), self.focus.ring_shows()) == before {
            return false;
        }
        self.follow_text_input();
        true
    }

    fn move_focus_or_wait(&mut self, focus_move: FocusMove, described: &ControlDescriptions) {
        if self.focus.may_focus(focus_move.control, described) {
            self.focus.move_to(focus_move.control, focus_move.cause);
        } else if !described.describes(focus_move.control) {
            self.focus_requests.waiting = Some(focus_move);
        }
    }
}

impl FocusRequestsHeld {
    fn end_wait_taken_before_this_frame(&mut self) {
        let frame = self.frames_drawn;
        if self
            .waiting
            .is_some_and(|waiting| waiting.taken_in_frame < frame)
        {
            self.waiting = None;
        }
    }
}
