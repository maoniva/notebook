use host_contract::{
    EventOutcome, HostEvent, HostEventKind, PointerEvent, PointerId, PointerKind, PointerPhase,
};

use crate::describing::ControlId;
use crate::keyboard_focus::FocusCause;
use crate::view_tree::kit_app::KitApp;
use crate::view_tree::wrapped::ViewsSeen;

/// Where the root's children split for an event while views lie among wrapped controls: the wrapped controls in the
/// children from `views_at` up are offered it first, then the views, then the wrapped controls under them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewsFirst {
    views_at: usize,
}

/// A pointer pressed on the views, and whether the wrapped controls under them share it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PointerOfViews {
    pointer: PointerId,
    shared: bool,
}

impl<M, V: Copy, A: Clone + Send + 'static> KitApp<M, V, A> {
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
            HostEventKind::Scroll(scroll) => scroll.position,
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

    /// Offers `event` to the wrapped controls under the views, once the views did not take it, or once they took a
    /// finger's press on a list's row, which the controls under the list follow too until the row's swipe starts.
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

    /// The pointer pressed on the views that `event` belongs to, which they keep until it is let go, and which the
    /// wrapped controls under them share while it is a finger on a list's row that has not started to swipe.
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

    /// Tells every wrapped control that a finger it was offered is no longer its own, once the row it went down on
    /// started to swipe.
    pub(super) fn cancel_finger_under_swipe(&mut self, event: &HostEvent, swiped_before: bool) {
        let HostEventKind::Pointer(pointer) = &event.kind else {
            return;
        };
        if swiped_before || !self.row_swipes() {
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

    /// Whether a finger swipes a list's row now.
    pub(super) fn row_swipes(&self) -> bool {
        self.row_hold.is_some_and(|hold| {
            self.tree
                .list_of_path(hold.list())
                .is_some_and(|list| list.swiping().swipes())
        })
    }

    /// Moves the kit's focus to the control a wrapped control holds the keyboard's focus on.
    pub(super) fn follow_wrapped_focus(&mut self) {
        let Some(control) = self.tree.wrapped_focus() else {
            return;
        };
        if control != self.focus.focused() {
            self.focus.move_to(control, FocusCause::App);
            self.follow_text_input();
        }
    }

    /// Tells the wrapped controls what the views describe and where the views took the focus during an event, then
    /// follows the focus they hold.
    pub(super) fn tell_wrapped_of_views(&mut self, focused_before: Option<ControlId>) {
        if !self.tree.holds_wrapped() {
            return;
        }
        let focused = self.focus.focused();
        let views = ViewsSeen {
            descriptions: self.views_descriptions(),
            focused_by_views: focused_before
                .filter(|before| *before != focused)
                .map(|_| focused),
        };
        self.tree.tell_wrapped(&views);
        self.follow_wrapped_focus();
    }
}
