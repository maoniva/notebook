use std::time::Duration;

use geometry::Point;
use host_contract::{
    HeldRowId, HostEvent, HostEventKind, HostTime, PointerEvent, PointerId, PointerKind,
    PointerPhase,
};
use reactive_values::Reactive;

use crate::view_tree::kit_app::KitApp;
use crate::view_tree::kit_app::held_presses::{FingerHeldStill, RestOnAView, show_held};
use crate::view_tree::kit_app::routing::{cancelled, ends_press};
use crate::view_tree::row_swipe::RowSwiping;

const FINGER_HELD_FOR_MENU: Duration = Duration::from_millis(500);

/// A press held on a list's row: it goes to the view it went down on when it is let go over that view, and a finger
/// held still on the row for 500 ms asks for the row's menu where it went down. An action of the row's shows held while
/// the press on it is over it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RowHold {
    pointer: PointerId,
    list: u64,
    key: u64,
    target: Option<u64>,
    over: bool,
    held_action: Option<Reactive<bool>>,
    finger_still: Option<FingerHeldStill>,
}

impl RowHold {
    pub fn holds(&self, pointer: PointerId) -> bool {
        self.pointer == pointer
    }

    fn show_action_held(&self, shown: bool) {
        if let Some(held) = self.held_action {
            show_held(held, shown);
        }
    }
}

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    fn swiping_of_held_row(&self) -> Option<&RowSwiping> {
        let hold = self.row_hold?;
        let list = self.tree.list_of_path(hold.list)?;
        Some(list.swiping())
    }

    pub(super) fn row_leans_into_swipe(&self, pointer: &PointerEvent) -> bool {
        self.swiping_of_held_row()
            .is_some_and(|swiping| swiping.finger_leans_into_swipe(pointer))
    }

    pub(super) fn a_finger_swipes_a_row(&self) -> bool {
        self.swiping_of_held_row().is_some_and(RowSwiping::swipes)
    }

    pub(super) fn hold_row(
        &mut self,
        pointer: &PointerEvent,
        point: Point,
        time: HostTime,
    ) -> bool {
        let Some((list, key)) = self.tree.list_row_at(point) else {
            return false;
        };
        let target = self.tree.press_target_at(point);
        let reached = target.is_some()
            || self.tree.list_of_path(list).is_some_and(|list| {
                list.swipe_action(key).is_some() || list.menu(key, point).is_some()
            });
        if !reached {
            return false;
        }
        if self.a_finger_swipes_a_row() {
            return true;
        }
        let on_the_row_itself = target.as_ref().is_none_or(|target| target.is_row);
        let held_action = target
            .as_ref()
            .filter(|target| !target.is_row)
            .and_then(|target| target.held);
        let target = target.map(|target| target.path);
        let finger = pointer.kind == PointerKind::Finger;
        let may_swipe = finger && on_the_row_itself && !self.tree.panes_are_leaving(point);
        if let Some(node_list) = self.tree.list_of_path(list) {
            node_list.swiping().forget_unstarted();
            if may_swipe {
                node_list.begin_swipe(key, pointer);
            }
        }
        self.take_row_hold();
        let hold = RowHold {
            pointer: pointer.pointer,
            list,
            key,
            target,
            over: true,
            held_action,
            finger_still: finger.then(|| FingerHeldStill {
                went_down_at: point,
                opens_menu_at: HostTime(time.0 + FINGER_HELD_FOR_MENU),
            }),
        };
        hold.show_action_held(true);
        self.row_hold = Some(hold);
        true
    }

    pub(super) fn follow_row_hold(&mut self, pointer: &PointerEvent, time: HostTime) -> bool {
        let Some(mut hold) = self.row_hold.filter(|hold| hold.pointer == pointer.pointer) else {
            return false;
        };
        match pointer.phase {
            PointerPhase::Enter | PointerPhase::Move => {
                if let Some(list) = self.tree.list_of_path(hold.list) {
                    if let Some(haptic) = list.swiping().follow(pointer) {
                        self.requests.play_haptic(haptic);
                    }
                    if list.swiping().swipes() {
                        hold.finger_still = None;
                        hold.over = false;
                        hold.show_action_held(false);
                        self.row_hold = Some(hold);
                        return true;
                    }
                }
                let target = self
                    .tree
                    .press_target_at(pointer.position)
                    .map(|target| target.path);
                hold.over = !self.overlay_of_views_holds(pointer.position)
                    && self.tree.list_row_at(pointer.position) == Some((hold.list, hold.key))
                    && target == hold.target;
                hold.show_action_held(hold.over);
                hold.finger_still =
                    (hold.finger_still).filter(|finger| finger.is_still_at(pointer.position));
                self.row_hold = Some(hold);
                true
            }
            PointerPhase::Up if !ends_press(pointer) => false,
            PointerPhase::Up | PointerPhase::Cancel => {
                self.end_row_hold(&hold, pointer, time);
                true
            }
            PointerPhase::Leave => {
                hold.show_action_held(false);
                false
            }
            PointerPhase::Down => false,
        }
    }

    fn end_row_hold(&mut self, hold: &RowHold, pointer: &PointerEvent, time: HostTime) {
        self.take_row_hold();
        let lifted = pointer.phase == PointerPhase::Up;
        if let Some(list) = self.tree.list_of_path(hold.list) {
            if list.swiping().swipes() {
                let acts = list.swiping().end(pointer, lifted, time);
                if let Some(action) = acts.and_then(|key| list.swipe_action(key)) {
                    self.requests.send(action);
                }
                self.want_frame();
                return;
            }
            list.swiping().forget_unstarted();
        }
        if lifted
            && hold.over
            && let Some(target) = self
                .tree
                .press_target_at(pointer.position)
                .filter(|target| Some(target.path) == hold.target)
        {
            self.requests.press(target.action.clone(), target.haptic);
        }
    }

    fn take_row_hold(&mut self) {
        if let Some(hold) = self.row_hold.take() {
            hold.show_action_held(false);
        }
    }

    pub(super) fn cancel_row_hold_whose_pointer_lifts(&mut self, event: &HostEvent) {
        if let HostEventKind::Pointer(pointer) = &event.kind
            && ends_press(pointer)
        {
            self.follow_row_hold(&cancelled(pointer), event.time);
        }
    }

    pub(super) fn finger_waiting_for_a_row_s_menu(&self) -> Option<FingerHeldStill> {
        self.row_hold?
            .finger_still
            .filter(|_| !self.platform_lifts_held_rows())
    }

    pub(super) fn rest_on_a_row(
        &self,
        pointer: PointerId,
        event: &HostEvent,
    ) -> Option<RestOnAView> {
        let hold = self.row_hold.filter(|hold| hold.holds(pointer))?;
        if matches!(event.kind, HostEventKind::HeldRowLifted { .. }) {
            return Some(RestOnAView {
                view: hold.list,
                is_over_at: hold.finger_still?.opens_menu_at.min(event.time),
            });
        }
        let finger = self.finger_waiting_for_a_row_s_menu()?;
        self.row_under_a_still_finger()?;
        Some(RestOnAView {
            view: hold.list,
            is_over_at: finger.opens_menu_at,
        })
    }

    pub(super) fn row_view_a_lift_presses(&self, pointer: &PointerEvent) -> Option<u64> {
        let hold = (self.row_hold).filter(|hold| hold.over && hold.holds(pointer.pointer))?;
        let target = self.tree.press_target_at(pointer.position)?;
        (Some(target.path) == hold.target).then_some(target.path)
    }

    pub(super) fn row_under_a_still_finger(&self) -> Option<HeldRowId> {
        let hold = self.row_hold?;
        let finger = hold.finger_still?;
        let list = self.tree.list_of_path(hold.list)?;
        list.menu(hold.key, finger.went_down_at)?;
        Some(HeldRowId {
            list: hold.list,
            row: hold.key,
        })
    }

    pub(super) fn let_go_of_row_hold(&mut self) {
        let Some(hold) = self.row_hold else {
            return;
        };
        self.take_row_hold();
        if let Some(list) = self.tree.list_of_path(hold.list) {
            list.swiping().forget_unstarted();
        }
        self.let_panes_go_of_unpanned_touch(hold.pointer);
    }

    pub(super) fn take_finger_held(&mut self, time: HostTime) {
        let Some(hold) = self.row_hold else {
            return;
        };
        let Some(finger) = self
            .finger_waiting_for_a_row_s_menu()
            .filter(|finger| finger.opens_menu_at <= time)
        else {
            return;
        };
        self.take_row_hold();
        if let Some(list) = self.tree.list_of_path(hold.list) {
            list.swiping().forget_unstarted();
            if let Some(action) = list.menu(hold.key, finger.went_down_at) {
                self.requests.send(action);
                self.let_panes_go_of_unpanned_touch(hold.pointer);
            }
        }
    }
}
