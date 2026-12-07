use host_contract::{
    EventOutcome, HostEvent, HostEventKind, PointerEvent, PointerId, PointerKind, PointerPhase,
};

use crate::describing::{ControlDescriptions, ControlId};
use crate::keyboard_focus::FocusCause;
use crate::view_tree::kit_app::KitApp;
use crate::view_tree::kit_app::event_kinds::{is_about_the_app, is_scroll};
use crate::view_tree::wrapped::{FocusRequest, FocusSeen, ViewsSeen};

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
    waiting: Option<WaitingFocus>,
    frames_drawn: u64,
}

/// A request to move the focus to a control that no view described when the kit tried it, kept until a view describes
/// it, a newer request replaces it, or a frame drawn after the one it was taken in ends without it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct WaitingFocus {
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

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) fn route_among_wrapped(&mut self, event: &HostEvent) -> (EventOutcome, bool) {
        let views_first = self.views_first(event);
        if let Some(outcome) = self.outcome_an_overlay_settles(event) {
            return (outcome, false);
        }
        let mut settled = if self.take_kit_reply(event) {
            Some(EventOutcome::Handled)
        } else {
            self.send_any_pointer(event);
            self.offer_to_wrapped_over(event, views_first)
        };
        let mut taken_by_wrapped = settled.is_some();
        let taken_by_scroller =
            (!taken_by_wrapped || is_about_the_app(event)) && self.tree.offer_to_scrollers(event);
        let input_taken = taken_by_wrapped || taken_by_scroller && is_scroll(event);
        let taken_by_views = self.route_to_views(event, input_taken) || taken_by_scroller;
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
        let point = match &event.kind {
            HostEventKind::Pointer(pointer) => {
                if self.views_hold_pointer(pointer) {
                    return Some(ViewsFirst {
                        views_at: self.tree.child_count(),
                    });
                }
                match pointer.phase {
                    PointerPhase::Leave | PointerPhase::Cancel => return None,
                    PointerPhase::Enter
                    | PointerPhase::Move
                    | PointerPhase::Down
                    | PointerPhase::Up => pointer.position,
                }
            }
            HostEventKind::Scroll(scroll) => {
                return self
                    .tree
                    .topmost_view_child_scrolled_at(scroll.position)
                    .map(|views_at| ViewsFirst { views_at });
            }
            _ => return None,
        };
        self.tree
            .topmost_view_child_at(point)
            .map(|views_at| ViewsFirst { views_at })
    }

    fn views_hold_pointer(&self, pointer: &PointerEvent) -> bool {
        pointer.phase != PointerPhase::Down
            && (self
                .views_pointer
                .is_some_and(|held| held.pointer == pointer.pointer)
                || self
                    .row_hold
                    .is_some_and(|hold| hold.holds(pointer.pointer))
                || self.pointer_holder.is_some()
                || self.following.holds(pointer.pointer)
                || self.dragging.is_some())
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
            .filter(|held| held.pointer == pointer.pointer)?;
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
            .is_some_and(|held| held.pointer == pointer.pointer && held.shared);
        if !shared || !self.row_leans_into_swipe(pointer) {
            return;
        }
        if let Some(held) = &mut self.views_pointer {
            held.shared = false;
        }
        let cancel = HostEvent {
            time: event.time,
            kind: HostEventKind::Pointer(PointerEvent {
                phase: PointerPhase::Cancel,
                ..*pointer
            }),
        };
        let _ = self.tree.offer_to_wrapped(&cancel);
    }

    fn row_leans_into_swipe(&self, pointer: &PointerEvent) -> bool {
        self.row_hold.is_some_and(|hold| {
            self.tree
                .list_of_path(hold.list())
                .is_some_and(|list| list.swiping().finger_leans_into_swipe(pointer))
        })
    }

    pub(super) fn follow_wrapped_focus(&mut self) {
        let Some(control) = self.tree.wrapped_focus() else {
            return;
        };
        if control != self.focus.focused() {
            self.focus.move_to(control, FocusCause::App);
            self.follow_text_input();
        }
    }

    pub(super) fn tell_wrapped_of_views(&mut self, focused_before: Option<ControlId>) {
        if !self.tree.holds_wrapped() {
            return;
        }
        let focused = self.focus.focused();
        self.apply_wrapped_focus_requests();
        let focused_by_views = focused_before
            .filter(|before| *before != focused && self.focus.focused() == focused)
            .map(|_| focused);
        self.tree.tell_wrapped(&self.views_seen(focused_by_views));
        if self.apply_wrapped_focus_requests() {
            self.tree.tell_wrapped(&self.views_seen(None));
        }
        self.follow_wrapped_focus();
    }

    fn views_seen(&self, focused_by_views: Option<ControlId>) -> ViewsSeen {
        ViewsSeen {
            descriptions: self.views_descriptions(),
            focus: FocusSeen {
                focused: self.focus.focused(),
                ring_shows: self.focus.ring_shows(),
            },
            focused_by_views,
        }
    }

    pub(super) fn take_focus_requests_made_by_actions(&mut self) {
        let taken_before = self.focus_requests.taken.len();
        self.tree
            .take_wrapped_focus_requests(&mut self.focus_requests.taken);
        if self.focus_requests.taken.len() > taken_before {
            self.want_frame();
        }
    }

    pub(super) fn start_frame_of_focus_requests(&mut self) {
        self.focus_requests.frames_drawn += 1;
    }

    pub(super) fn end_frame_of_focus_requests(&mut self) {
        let frame = self.focus_requests.frames_drawn;
        if self
            .focus_requests
            .waiting
            .is_some_and(|waiting| waiting.taken_in_frame < frame)
        {
            self.focus_requests.waiting = None;
        }
    }

    fn apply_wrapped_focus_requests(&mut self) -> bool {
        let mut requests = std::mem::take(&mut self.focus_requests.taken);
        self.tree.take_wrapped_focus_requests(&mut requests);
        if requests.is_empty() && self.focus_requests.waiting.is_none() {
            return false;
        }
        let before = (self.focus.focused(), self.focus.ring_shows());
        let described = self.views_descriptions();
        if let Some(waiting) = self.focus_requests.waiting.take() {
            self.move_focus_or_wait(waiting, &described);
        }
        let taken_in_frame = self.focus_requests.frames_drawn;
        for request in requests {
            self.focus_requests.waiting = None;
            match request {
                FocusRequest::MoveTo { control, cause } => {
                    let waiting = WaitingFocus {
                        control,
                        cause,
                        taken_in_frame,
                    };
                    self.move_focus_or_wait(waiting, &described);
                    if self.focus_requests.waiting.is_some() {
                        self.want_frame();
                    }
                }
                FocusRequest::BackToStart { cause } => {
                    if self.focus.may_focus(self.focus_at_start, &described) {
                        self.focus.move_to(self.focus_at_start, cause);
                    }
                }
            }
        }
        if (self.focus.focused(), self.focus.ring_shows()) == before {
            return false;
        }
        self.follow_text_input();
        true
    }

    fn move_focus_or_wait(&mut self, request: WaitingFocus, described: &ControlDescriptions) {
        if self.focus.may_focus(request.control, described) {
            self.focus.move_to(request.control, request.cause);
        } else if !described
            .as_slice()
            .iter()
            .any(|description| description.id == request.control)
        {
            self.focus_requests.waiting = Some(request);
        }
    }
}
