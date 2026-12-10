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

/// A press that sends its action when let go over its view: the pointer holding it, and the view it holds, none once
/// that view is disabled.
pub struct ReleasePress<A> {
    pub(super) pointer: PointerId,
    pub(super) view: Option<HeldView<A>>,
}

/// The view a release press holds: what it sends when let go over it, the view's held value, and the view's path, by
/// which its place is found when the pointer moves.
pub struct HeldView<A> {
    pub(super) action: Sent<A>,
    pub(super) haptic: Option<Haptic>,
    pub(super) held: Reactive<bool>,
    pub(super) path: u64,
}

impl<A> ReleasePress<A> {
    /// A press on a disabled view, which is taken until it is let go and holds no view.
    pub(super) const fn holding_nothing(pointer: PointerId) -> Self {
        Self {
            pointer,
            view: None,
        }
    }

    fn show_held(&self, shown: bool) {
        if let Some(view) = &self.view {
            show_held(view.held, shown);
        }
    }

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
        let over = press.view.as_ref().is_some_and(|view| {
            self.tree
                .press_of_path_is_over(view.path, pointer.position, pointer.kind)
                .unwrap_or(false)
        });
        match pointer.phase {
            PointerPhase::Enter | PointerPhase::Move => {
                press.show_held(over);
                true
            }
            PointerPhase::Leave => {
                press.show_held(false);
                false
            }
            PointerPhase::Up if pointer.button == Some(PointerButton::Primary) => {
                press.show_held(false);
                if let Some(view) = self.release_press.take().and_then(|press| press.view)
                    && over
                    && view.held.is_live()
                {
                    self.requests.press(view.action, view.haptic);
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
            press.show_held(false);
        }
    }

    /// Lets go of the view a release press holds once that view is disabled; the press stays the views' until its
    /// pointer lifts.
    pub(super) fn let_go_of_release_press_on_a_disabled_view(&mut self) {
        if let Some(press) = &mut self.release_press
            && let Some(view) = &press.view
            && self.tree.view_of_path_is_disabled(view.path)
        {
            press.show_held(false);
            press.view = None;
        }
    }

    pub(super) fn let_go_of_release_press_when_its_pointer_lifts(&mut self, event: &HostEvent) {
        if let HostEventKind::Pointer(pointer) = &event.kind
            && (pointer.phase == PointerPhase::Cancel
                || pointer.phase == PointerPhase::Up
                    && pointer.button == Some(PointerButton::Primary))
            && self
                .release_press
                .as_ref()
                .is_some_and(|press| press.holds(pointer.pointer))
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
