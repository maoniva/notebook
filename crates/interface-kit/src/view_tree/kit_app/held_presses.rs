use geometry::Point;
use host_contract::{
    Haptic, HostEvent, HostEventKind, HostTime, PointerButton, PointerEvent, PointerId,
    PointerPhase,
};
use reactive_values::Reactive;

use crate::kit_scroller::FINGER_DRAG_DISTANCE;
use crate::view_tree::kit_app::KitApp;
use crate::view_tree::kit_app::routing::ends_press;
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

/// A press that sends its action when let go over its view: the pointer holding it, the path of the view it went down on,
/// which keeps it, and the view it holds, none once that view is disabled.
pub struct ReleasePress<A> {
    pub(super) pointer: PointerId,
    pub(super) kept_by: u64,
    pub(super) view: Option<HeldView<A>>,
}

/// The view a release press holds: what it sends when let go over it, the view's held value, and the view's path, by
/// which its place is found when the pointer moves.
pub struct HeldView<A> {
    pub(super) action: Sent<A>,
    pub(super) haptic: Option<Haptic>,
    pub(super) held: Reactive<bool>,
    pub(super) path: u64,
    pub(super) finger_still: Option<FingerHeldStill>,
}

/// A finger's rest on a view, whose menu opens when it is over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RestOnAView {
    pub view: u64,
    pub is_over_at: HostTime,
}

/// A finger held still since it went down, on a list's row or a menu's button, whose menu opens under it: where it went
/// down, and when the menu opens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FingerHeldStill {
    pub(super) went_down_at: Point,
    pub(super) opens_menu_at: HostTime,
}

impl FingerHeldStill {
    pub(super) fn is_still_at(&self, position: Point) -> bool {
        self.went_down_at.distance_to(position) <= FINGER_DRAG_DISTANCE
    }
}

impl<A> HeldView<A> {
    fn finger_if_over_view_and_still_at(
        &self,
        position: Point,
        over: bool,
    ) -> Option<FingerHeldStill> {
        (self.finger_still).filter(|finger| over && finger.is_still_at(position))
    }
}

impl<A> ReleasePress<A> {
    pub(super) const fn holding_nothing(pointer: PointerId, kept_by: u64) -> Self {
        Self {
            pointer,
            kept_by,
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

pub(super) fn show_held(held: Reactive<bool>, shown: bool) {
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
        let over = (press.view.as_ref()).is_some_and(|view| self.is_over_held_view(view, pointer));
        match pointer.phase {
            PointerPhase::Enter | PointerPhase::Move => {
                press.show_held(over);
                self.end_rest_of_a_finger_that_moved_off(pointer.position, over);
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

    fn end_rest_of_a_finger_that_moved_off(&mut self, position: Point, over: bool) {
        if let Some(view) = (self.release_press.as_mut()).and_then(|press| press.view.as_mut()) {
            view.finger_still = view.finger_if_over_view_and_still_at(position, over);
        }
    }

    pub(super) fn view_that_keeps_a_lift(&self, pointer: &PointerEvent) -> Option<u64> {
        let press = (self.release_press.as_ref()).filter(|press| press.holds(pointer.pointer))?;
        self.press_of_path_is_over(press.kept_by, pointer.position, pointer.kind)?
            .then_some(press.kept_by)
    }

    pub(super) fn rest_on_a_menu_button(
        &self,
        pointer: PointerId,
        event: &HostEvent,
    ) -> Option<RestOnAView> {
        let view = (self.release_press.as_ref())
            .filter(|press| press.holds(pointer))?
            .view
            .as_ref()
            .filter(|view| view.held.is_live())?;
        let finger = view
            .finger_still
            .filter(|_| !self.resting_finger_leaves_by(event))?;
        Some(RestOnAView {
            view: view.path,
            is_over_at: finger.opens_menu_at,
        })
    }

    pub(super) fn finger_resting_on_a_menu_button(&self) -> Option<FingerHeldStill> {
        self.release_press.as_ref()?.view.as_ref()?.finger_still
    }

    pub(super) fn open_menu_under_a_resting_finger(&mut self, event: &HostEvent) {
        let rested_enough = (self.finger_resting_on_a_menu_button())
            .is_some_and(|finger| finger.opens_menu_at <= event.time);
        if !rested_enough || self.resting_finger_leaves_by(event) {
            return;
        }
        let Some(press) = &mut self.release_press else {
            return;
        };
        press.show_held(false);
        let (pointer, view) = (press.pointer, press.view.take());
        if let Some(view) = view.filter(|view| view.held.is_live()) {
            self.requests.press(view.action, view.haptic);
            self.let_panes_go_of_unpanned_touch(pointer);
        }
    }

    fn resting_finger_leaves_by(&self, event: &HostEvent) -> bool {
        let HostEventKind::Pointer(pointer) = &event.kind else {
            return false;
        };
        let Some(view) = (self.release_press.as_ref())
            .filter(|press| press.holds(pointer.pointer))
            .and_then(|press| press.view.as_ref())
        else {
            return false;
        };
        let over = self.is_over_held_view(view, pointer);
        pointer.phase == PointerPhase::Cancel
            || (view.finger_if_over_view_and_still_at(pointer.position, over)).is_none()
    }

    fn is_over_held_view(&self, view: &HeldView<A>, pointer: &PointerEvent) -> bool {
        self.press_of_path_is_over(view.path, pointer.position, pointer.kind)
            .unwrap_or(false)
    }

    pub(super) fn let_go_of_release_press(&mut self) {
        if let Some(press) = self.release_press.take() {
            press.show_held(false);
        }
    }

    pub(super) fn let_go_of_release_press_on_a_view_that_lets_go(&mut self) {
        let lets_go = (self.release_press.as_ref())
            .and_then(|press| press.view.as_ref())
            .is_some_and(|view| self.view_of_path_lets_go(view.path));
        if lets_go && let Some(press) = &mut self.release_press {
            press.show_held(false);
            press.view = None;
        }
    }

    pub(super) fn let_go_of_release_press_when_its_press_ends(&mut self, event: &HostEvent) {
        if let HostEventKind::Pointer(pointer) = &event.kind
            && ends_press(pointer)
        {
            self.let_go_of_release_press_held_by(pointer.pointer);
        }
    }

    pub(super) fn let_go_of_release_press_held_by(&mut self, pointer: PointerId) {
        if self.release_press_held_by(pointer) {
            self.let_go_of_release_press();
        }
    }

    pub(super) fn release_press_held_by(&self, pointer: PointerId) -> bool {
        self.release_press
            .as_ref()
            .is_some_and(|press| press.holds(pointer))
    }
}
