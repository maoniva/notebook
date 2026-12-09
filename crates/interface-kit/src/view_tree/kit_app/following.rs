use host_contract::{
    HostEvent, HostEventKind, HostTime, PointerButton, PointerEvent, PointerId, PointerPhase,
};

use crate::view_tree::kit_app::KitApp;
use crate::view_tree::kit_app::views_among_wrapped::leave_of;
use crate::view_tree::sent::Sent;
use crate::view_tree::view::OnPointer;

/// The views following the pointer that the mouse is over, by their paths, and the one a press went to, with the
/// pointer that pressed; and what the root sends for every pointer event.
pub struct PointerFollowing<A> {
    over: Vec<(u64, OnPointer<A>)>,
    pressed: Option<(PointerId, OnPointer<A>)>,
    every_event: Option<fn(PointerEvent, HostTime) -> A>,
}

impl<A> PointerFollowing<A> {
    pub const fn new(every_event: Option<fn(PointerEvent, HostTime) -> A>) -> Self {
        Self {
            over: Vec::new(),
            pressed: None,
            every_event,
        }
    }

    pub fn holds(&self, pointer: PointerId) -> bool {
        matches!(self.pressed, Some((pressed, _)) if pressed == pointer)
    }
}

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) fn send_any_pointer(&mut self, event: &HostEvent) {
        if let (HostEventKind::Pointer(pointer), Some(every_event)) =
            (&event.kind, self.following.every_event)
        {
            self.requests
                .send(Sent::Action(every_event(*pointer, event.time)));
        }
    }

    pub(super) fn follow_pointer(
        &mut self,
        pointer: &PointerEvent,
        time: HostTime,
        taken_by_wrapped: bool,
    ) -> bool {
        if let Some((pressed, on_pointer)) = self.following.pressed.clone()
            && pressed == pointer.pointer
        {
            let lifted =
                pointer.phase == PointerPhase::Up && pointer.button == Some(PointerButton::Primary);
            if lifted || pointer.phase == PointerPhase::Cancel {
                self.following.pressed = None;
            }
            self.requests.send(on_pointer(*pointer, time));
            return true;
        }
        self.follow_hover(pointer, time);
        if pointer.phase != PointerPhase::Down
            || pointer.button != Some(PointerButton::Primary)
            || taken_by_wrapped
        {
            return false;
        }
        let Some(on_pointer) = self.tree.follower_at(pointer.position) else {
            return false;
        };
        self.focus.pointer_pressed();
        self.requests.send(on_pointer(*pointer, time));
        self.following.pressed = Some((pointer.pointer, on_pointer));
        true
    }

    fn follow_hover(&mut self, pointer: &PointerEvent, time: HostTime) {
        let moving = matches!(pointer.phase, PointerPhase::Enter | PointerPhase::Move);
        if !moving && !matches!(pointer.phase, PointerPhase::Leave | PointerPhase::Cancel) {
            return;
        }
        let mut over = Vec::new();
        if moving {
            self.tree.followers_under(pointer.position, &mut over);
        }
        let leave = leave_of(pointer);
        for (path, on_pointer) in &self.following.over {
            if !over.iter().any(|(still, _)| still == path) {
                self.requests.send(on_pointer(leave, time));
            }
        }
        for (_, on_pointer) in &over {
            self.requests.send(on_pointer(*pointer, time));
        }
        self.following.over = over;
    }
}
