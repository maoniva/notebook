use host_contract::{
    Haptic, HostEvent, HostEventKind, PointerButton, PointerEvent, PointerId, PointerPhase,
};
use reactive_values::Reactive;

use crate::view_tree::kit_app::KitApp;
use crate::view_tree::sent::Sent;

/// A press held on a view that sent its action when it went down: the pointer holding it and the view's held value.
#[derive(Clone, Copy)]
pub struct HeldPress {
    pub(super) pointer: PointerId,
    pub(super) held: Reactive<bool>,
}

impl HeldPress {
    pub(super) fn holds(&self, pointer: PointerId) -> bool {
        self.pointer == pointer
    }

    pub(super) fn let_go(&self) {
        show_held(self.held, false);
    }
}

/// A press held on a view that sends its action when let go over it: the pointer holding it, the action, the haptic
/// played with it, the view's held value and the view's path, by which its place is found when the pointer moves.
pub struct ReleasePress<A> {
    pub(super) pointer: PointerId,
    pub(super) action: Sent<A>,
    pub(super) haptic: Option<Haptic>,
    pub(super) held: Reactive<bool>,
    pub(super) path: u64,
}

impl<A> ReleasePress<A> {
    pub(super) fn holds(&self, pointer: PointerId) -> bool {
        self.pointer == pointer
    }
}

fn show_held(held: Reactive<bool>, shown: bool) {
    if held.is_live() {
        held.set(shown);
    }
}

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) fn follow_release_press(&mut self, pointer: &PointerEvent) -> bool {
        let Some(press) = self
            .release_press
            .as_ref()
            .filter(|press| press.holds(pointer.pointer))
        else {
            return false;
        };
        let over = |app: &Self, path| {
            app.tree
                .shown_rect_of_path(path)
                .is_some_and(|rect| rect.contains(pointer.position))
        };
        match pointer.phase {
            PointerPhase::Enter | PointerPhase::Move => {
                show_held(press.held, over(self, press.path));
                true
            }
            PointerPhase::Leave => {
                show_held(press.held, false);
                false
            }
            PointerPhase::Up if pointer.button == Some(PointerButton::Primary) => {
                if let Some(press) = self.release_press.take() {
                    show_held(press.held, false);
                    if press.held.is_live() && over(self, press.path) {
                        self.requests.press(press.action, press.haptic);
                    }
                }
                true
            }
            PointerPhase::Cancel => {
                self.let_go_of_release_press();
                true
            }
            PointerPhase::Down | PointerPhase::Up => false,
        }
    }

    pub(super) fn let_go_of_release_press(&mut self) {
        if let Some(press) = self.release_press.take() {
            show_held(press.held, false);
        }
    }

    pub(super) fn let_go_of_release_press_when_its_pointer_lifts(&mut self, event: &HostEvent) {
        if let HostEventKind::Pointer(pointer) = &event.kind
            && (pointer.phase == PointerPhase::Cancel
                || pointer.phase == PointerPhase::Up
                    && pointer.button == Some(PointerButton::Primary))
        {
            self.let_go_of_release_press_held_by_the_pointer_of(event);
        }
    }

    pub(super) fn let_go_of_release_press_held_by_the_pointer_of(&mut self, event: &HostEvent) {
        if let HostEventKind::Pointer(pointer) = &event.kind
            && self.release_press_held_by(pointer.pointer)
        {
            self.let_go_of_release_press();
        }
    }

    pub(super) fn release_press_held_by(&self, pointer: PointerId) -> bool {
        self.release_press
            .as_ref()
            .is_some_and(|press| press.holds(pointer))
    }
}
