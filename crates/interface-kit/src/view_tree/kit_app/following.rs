use host_contract::{HostTime, PointerButton, PointerEvent, PointerId, PointerPhase};

use crate::view_tree::kit_app::KitApp;
use crate::view_tree::view::OnPointer;

/// The views following the pointer that the mouse is over, by their paths, and the one a press went to, with the
/// pointer that pressed.
pub struct PointerFollowing<A> {
    over: Vec<(u64, OnPointer<A>)>,
    pressed: Option<(PointerId, OnPointer<A>)>,
}

impl<A> Default for PointerFollowing<A> {
    fn default() -> Self {
        Self {
            over: Vec::new(),
            pressed: None,
        }
    }
}

impl<A> PointerFollowing<A> {
    pub fn holds(&self, pointer: PointerId) -> bool {
        matches!(self.pressed, Some((pressed, _)) if pressed == pointer)
    }
}

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) fn follow_pointer(
        &mut self,
        pointer: &PointerEvent,
        time: HostTime,
        taken_by_wrapped: bool,
    ) -> bool {
        if let Some((pressed, on_pointer)) = self.following.pressed.clone()
            && pressed == pointer.pointer
        {
            if matches!(pointer.phase, PointerPhase::Up | PointerPhase::Cancel) {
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
        let left = PointerEvent {
            phase: PointerPhase::Leave,
            ..*pointer
        };
        for (path, on_pointer) in &self.following.over {
            if !over.iter().any(|(still, _)| still == path) {
                self.requests.send(on_pointer(left, time));
            }
        }
        for (_, on_pointer) in &over {
            self.requests.send(on_pointer(*pointer, time));
        }
        self.following.over = over;
    }
}
