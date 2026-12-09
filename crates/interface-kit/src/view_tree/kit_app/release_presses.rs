use geometry::Rect;
use host_contract::{Haptic, PointerButton, PointerEvent, PointerId, PointerPhase};
use reactive_values::Reactive;

use crate::view_tree::kit_app::KitApp;
use crate::view_tree::sent::Sent;

#[derive(Clone, Copy)]
pub struct HeldPress {
    pub(super) pointer: PointerId,
    pub(super) held: Reactive<bool>,
}

impl HeldPress {
    pub(super) fn holds(&self, pointer: PointerId) -> bool {
        self.pointer == pointer
    }
}

/// A press held on a view that sends its action when let go over it: the pointer holding it, the action, the haptic
/// played with it, the view's held value and where the view is.
pub struct ReleasePress<A> {
    pub(super) pointer: PointerId,
    pub(super) action: Sent<A>,
    pub(super) haptic: Option<Haptic>,
    pub(super) held: Reactive<bool>,
    pub(super) rect: Rect,
}

impl<A> ReleasePress<A> {
    fn let_go(&self) {
        if self.held.is_live() {
            self.held.set(false);
        }
    }
}

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) fn follow_release_press(&mut self, pointer: &PointerEvent) -> bool {
        let Some(press) = self
            .release_press
            .as_ref()
            .filter(|press| press.pointer == pointer.pointer)
        else {
            return false;
        };
        match pointer.phase {
            PointerPhase::Enter | PointerPhase::Move => {
                if press.held.is_live() {
                    press.held.set(press.rect.contains(pointer.position));
                }
                true
            }
            PointerPhase::Up if pointer.button == Some(PointerButton::Primary) => {
                if let Some(press) = self.release_press.take() {
                    press.let_go();
                    if press.rect.contains(pointer.position) {
                        self.requests.press(press.action, press.haptic);
                    }
                }
                true
            }
            PointerPhase::Cancel => {
                if let Some(press) = self.release_press.take() {
                    press.let_go();
                }
                true
            }
            PointerPhase::Down | PointerPhase::Up | PointerPhase::Leave => false,
        }
    }

    pub(super) const fn holds_release_press(&self) -> bool {
        self.release_press.is_some()
    }
}
