use std::time::Duration;

use geometry::Point;
use host_contract::{HostRequest, HostTime, PointerEvent, PointerId, PointerKind, PointerPhase};

use crate::view_tree::kit_app::KitApp;

const FINGER_HELD_FOR_MENU: Duration = Duration::from_millis(500);
const FINGER_STILL_DISTANCE: f32 = 10.0;

/// A press held on a list's row: it goes to the view it went down on when it is let go over that view, and a finger
/// held still on the row for 500 ms asks for the row's menu where it went down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RowHold {
    pointer: PointerId,
    list: u64,
    key: u64,
    target: Option<u64>,
    over: bool,
    finger_still: Option<(Point, HostTime)>,
}

impl RowHold {
    pub fn holds(&self, pointer: PointerId) -> bool {
        self.pointer == pointer
    }

    pub const fn list(&self) -> u64 {
        self.list
    }
}

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) fn let_go_of_row(&mut self, pointer: &PointerEvent) {
        let Some(hold) = self.row_hold.filter(|hold| hold.pointer == pointer.pointer) else {
            return;
        };
        self.row_hold = None;
        if let Some(list) = self.tree.list_of_path(hold.list) {
            list.swiping().forget_unstarted();
        }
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
        let on_the_row_itself = target.as_ref().is_none_or(|target| target.is_row);
        let target = target.map(|target| target.path);
        let finger = pointer.kind == PointerKind::Finger;
        if let Some(node_list) = self.tree.list_of_path(list) {
            node_list.swiping().forget_unstarted();
            if finger && on_the_row_itself {
                node_list.begin_swipe(key, pointer);
            }
        }
        self.row_hold = Some(RowHold {
            pointer: pointer.pointer,
            list,
            key,
            target,
            over: true,
            finger_still: finger.then_some((point, time)),
        });
        if finger {
            self.requests
                .request(HostRequest::WakeAt(HostTime(time.0 + FINGER_HELD_FOR_MENU)));
        }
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
                        self.row_hold = Some(hold);
                        return true;
                    }
                }
                let target = self
                    .tree
                    .press_target_at(pointer.position)
                    .map(|target| target.path);
                hold.over = self.tree.list_row_at(pointer.position) == Some((hold.list, hold.key))
                    && target == hold.target;
                hold.finger_still = hold.finger_still.filter(|(down_at, _)| {
                    (pointer.position.x - down_at.x).hypot(pointer.position.y - down_at.y)
                        <= FINGER_STILL_DISTANCE
                });
                self.row_hold = Some(hold);
                true
            }
            PointerPhase::Up | PointerPhase::Cancel => {
                self.row_hold = None;
                let lifted = pointer.phase == PointerPhase::Up;
                if let Some(list) = self.tree.list_of_path(hold.list) {
                    if list.swiping().swipes() {
                        let acts = list.swiping().end(pointer, lifted, time);
                        if let Some(action) = acts.and_then(|key| list.swipe_action(key)) {
                            self.requests.send(action);
                        }
                        return true;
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
                true
            }
            PointerPhase::Down | PointerPhase::Leave => false,
        }
    }

    pub(super) fn take_finger_held(&mut self, time: HostTime) {
        let Some(hold) = self.row_hold else {
            return;
        };
        let Some((at, since)) = hold.finger_still else {
            return;
        };
        if since.0 + FINGER_HELD_FOR_MENU > time.0 {
            return;
        }
        self.row_hold = None;
        if let Some(list) = self.tree.list_of_path(hold.list) {
            list.swiping().forget_unstarted();
            if let Some(action) = list.menu(hold.key, at) {
                self.requests.send(action);
                self.let_panes_go_of_unpanned_touch(hold.pointer);
            }
        }
    }
}
