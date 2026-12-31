use std::rc::Rc;

use geometry::Point;
use host_contract::{
    ContestOfFinger, HitKind, HostEvent, HostEventKind, HostTime, PointerButton, PointerEvent,
    PointerId, PointerKind, PointerPhase, ScrollerName,
};

use crate::gesture_values::GestureValuesInEffect;
use crate::gestures::{
    Asked, Contest, Contestant, Gesture, GesturePhase, LastTap, OlderRouting, TouchMoment,
    TouchOutcome, TouchPhase, end_contest_of, hear_of_finger_beside, pair_the_last,
    place_of_contest_beside,
};
use crate::view_tree::kit_app::KitApp;
use crate::view_tree::kit_app::routing::{cancelled, ends_press};

/// The contests of the touches that are down, one for each, the last touch when it was a tap, and the one before the touch
/// that goes down now, which a double tap follows, which pointer went down last, and how the contest of its touch ended.
pub struct TouchContests<A> {
    under_way: Vec<Contest<A>>,
    last_tap: Option<LastTap>,
    tap_before: Option<LastTap>,
    went_down_last: Option<PointerId>,
    last_ended: Option<TouchOutcome>,
}

impl<A> TouchContests<A> {
    pub const NONE: Self = Self {
        under_way: Vec::new(),
        last_tap: None,
        tap_before: None,
        went_down_last: None,
        last_ended: None,
    };
}

const fn pointer_of(event: &HostEvent) -> Option<&PointerEvent> {
    match &event.kind {
        HostEventKind::Pointer(pointer) => Some(pointer),
        _ => None,
    }
}

fn touch_going_down(event: &HostEvent) -> Option<&PointerEvent> {
    pointer_of(event).filter(|pointer| {
        pointer.phase == PointerPhase::Down && pointer.button == Some(PointerButton::Primary)
    })
}

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    /// How the contest of the touch that went down last stands, or how it ended; `None` when no view declares a gesture
    /// where it went down.
    #[must_use]
    pub fn last_touch(&self) -> Option<TouchOutcome> {
        let last = self.contests.went_down_last?;
        (self.contests.under_way.iter())
            .find(|contest| contest.is_of(last))
            .map(Contest::outcome)
            .or_else(|| self.contests.last_ended.clone())
    }

    pub(super) fn contest_standing_of(&self, finger: PointerId) -> ContestOfFinger {
        let contest = (self.contests.under_way.iter()).find(|contest| contest.is_of(finger));
        match contest {
            Some(contest) if contest.is_won_by_a_declared_gesture() => ContestOfFinger::Won,
            Some(contest) if contest.a_declared_gesture_decides() => ContestOfFinger::Undecided,
            _ => ContestOfFinger::LeftToThePlatform,
        }
    }

    pub(super) fn contests_ask_again_at(&self) -> Option<HostTime> {
        (self.contests.under_way.iter())
            .filter_map(Contest::asks_again_at)
            .min()
    }

    pub(super) fn let_time_pass_for_fingers(&mut self, event: &HostEvent) {
        for place in 0..self.contests.under_way.len() {
            let contest = &self.contests.under_way[place];
            let last = *contest.last_event();
            let moment = TouchMoment {
                phase: TouchPhase::TimePassed,
                event: last,
                time: pointer_of(event)
                    .filter(|pointer| contest.is_of(pointer.pointer))
                    .map_or(event.time, |pointer| pointer.done_at(event.time)),
            };
            let rest = (self.rest_on_a_row(last.pointer, event))
                .or_else(|| self.rest_on_a_menu_button(last.pointer, event))
                .filter(|rest| rest.is_over_at <= event.time);
            if let Some(rest) = rest {
                let over = TouchMoment {
                    time: rest.is_over_at.min(moment.time),
                    ..moment
                };
                let older = OlderRouting {
                    rest_is_over_on: Some(rest.view),
                    ..OlderRouting::default()
                };
                self.ask_contest(place, over, older);
            }
            self.ask_contest(place, moment, OlderRouting::default());
        }
        self.take_finger_held(event.time);
        self.open_menu_under_a_resting_finger(event);
    }

    pub(super) fn note_touch_that_goes_down(&mut self, event: &HostEvent) {
        let Some(pointer) = touch_going_down(event) else {
            return;
        };
        end_contest_of(&mut self.contests.under_way, pointer.pointer);
        self.contests.last_ended = None;
        self.contests.went_down_last = Some(pointer.pointer);
        self.contests.tap_before = self.contests.last_tap.take();
    }

    pub(super) fn begin_contest(&mut self, event: &HostEvent) -> bool {
        let Some(pointer) = touch_going_down(event) else {
            return false;
        };
        let last_tap = self.contests.tap_before.take();
        let contestants =
            (self.views_at(pointer.position)).contestants_at(pointer.position, pointer.kind);
        if !contestants.iter().any(Contestant::is_declared) {
            return false;
        }
        let Some(state) = self.host_state.state() else {
            return false;
        };
        let time = pointer.done_at(event.time);
        let values = GestureValuesInEffect::of(state.gesture_values, pointer.kind);
        let contest = Contest::new(pointer, time, contestants, values)
            .after(last_tap, state.preferences.double_click_interval);
        self.contests.under_way.push(contest);
        pair_the_last(&mut self.contests.under_way);
        let place = self.contests.under_way.len() - 1;
        let went_down = TouchMoment {
            phase: TouchPhase::WentDown,
            event: *pointer,
            time,
        };
        self.ask_contest(place, went_down, OlderRouting::default());
        self.offer_down_to_contesting_scrollers(place, event);
        true
    }

    pub(super) fn contest_keeps_from_its_down(&mut self, event: &HostEvent) -> bool {
        let Some(pointer) = pointer_of(event) else {
            return false;
        };
        let keeps = pointer.kind == PointerKind::Mouse
            || self.contest_standing_of(pointer.pointer) == ContestOfFinger::Won;
        if keeps {
            self.let_press_move_the_focus(pointer, pointer.position, event.time);
        }
        keeps
    }

    pub(super) fn contest_keeps(&mut self, event: &HostEvent) -> bool {
        let Some(pointer) = pointer_of(event)
            .filter(|pointer| !matches!(pointer.phase, PointerPhase::Down | PointerPhase::Leave))
        else {
            return false;
        };
        let Some(place) =
            (self.contests.under_way.iter()).position(|contest| contest.is_of(pointer.pointer))
        else {
            return false;
        };
        let moved = TouchMoment {
            phase: TouchPhase::Moved,
            event: *pointer,
            time: pointer.done_at(event.time),
        };
        let lifts = pointer.phase != PointerPhase::Cancel && ends_press(pointer);
        self.drop_gestures_of_views_gone(place);
        if pointer.phase == PointerPhase::Cancel {
            self.contests.under_way[place].take_away();
            self.send_what_the_winners_send(place, GesturePhase::Cancelled);
        } else {
            self.contests.under_way[place].note(moved);
            if !lifts {
                self.send_what_the_winners_send(place, GesturePhase::Moved);
            }
            self.ask_contest(place, moved, OlderRouting::default());
        }
        if lifts {
            let lifted = TouchMoment {
                phase: TouchPhase::Lifted,
                ..moved
            };
            self.ask_contest(place, lifted, self.older_routing_at_the_lift(pointer));
            self.send_what_the_winners_send(place, GesturePhase::Ended);
        }
        let keeps = self.contests.under_way[place].is_won_by_a_declared_gesture()
            || pointer.kind == PointerKind::Mouse && pointer.phase != PointerPhase::Cancel;
        if ends_press(pointer) {
            let contest = &self.contests.under_way[place];
            self.contests.last_tap = contest.as_a_tap().filter(|_| lifts);
            if self.contests.went_down_last == Some(pointer.pointer) {
                self.contests.last_ended = Some(contest.outcome());
            }
            end_contest_of(&mut self.contests.under_way, pointer.pointer);
        }
        keeps
    }

    pub(super) fn is_in_an_undecided_contest(&self, event: &HostEvent) -> bool {
        pointer_of(event).is_some_and(|pointer| {
            self.contest_standing_of(pointer.pointer) == ContestOfFinger::Undecided
        })
    }

    pub(super) fn end_contests_the_older_routing_won(&mut self) {
        let taken: Vec<PointerId> = (self.contests.under_way.iter())
            .map(|contest| contest.last_event().pointer)
            .filter(|pointer| self.older_routing_took(*pointer))
            .collect();
        for pointer in taken {
            self.end_contest_the_older_routing_won(pointer);
        }
    }

    pub(super) fn end_contest_the_older_routing_won(&mut self, pointer: PointerId) {
        if let Some(contest) = (self.contests.under_way.iter_mut())
            .find(|contest| contest.is_of(pointer) && contest.is_undecided())
        {
            contest.lose_to_the_older_routing();
        }
    }

    fn older_routing_at_the_lift(&self, pointer: &PointerEvent) -> OlderRouting {
        OlderRouting {
            press_kept_by: (self.view_that_keeps_a_lift(pointer))
                .or_else(|| self.row_view_a_lift_presses(pointer)),
            a_leaf_holds_it: (self.leaf_hold.as_ref())
                .is_some_and(|hold| hold.holds(pointer.pointer)),
            rest_is_over_on: None,
        }
    }

    fn offer_down_to_contesting_scrollers(&self, place: usize, down: &HostEvent) {
        self.offer_to_scrollers_of_paths(&self.contests.under_way[place].scrollers(), down);
    }

    fn older_routing_took(&self, pointer: PointerId) -> bool {
        self.held_press.is_some_and(|press| press.holds(pointer))
            || self.following.is_pressed_by(pointer)
            || (self.dragging.as_ref()).is_some_and(|dragging| dragging.is_held_by(pointer))
            || (self.touched_panes.as_ref()).is_some_and(|panes| panes.place.pans_with(pointer))
            || (self.a_finger_swipes_a_row()
                && self.row_hold.is_some_and(|hold| hold.holds(pointer)))
    }

    fn ask_contest(&mut self, place: usize, moment: TouchMoment, older: OlderRouting) {
        let (pointer, time) = (&moment.event, moment.time);
        self.drop_gestures_of_views_gone(place);
        hear_of_finger_beside(&mut self.contests.under_way, place);
        let (before, rest) = self.contests.under_way.split_at_mut(place);
        let Some((contest, after)) = rest.split_first_mut() else {
            return;
        };
        contest.note(moment);
        let Asked {
            declared_gesture_won,
            sent,
            won_two_fingers,
            scrollers_out,
        } = contest.ask(older, |winner| {
            (before.iter().chain(after.iter()))
                .any(|other| other.is_followed_by_the_gesture_of(winner))
        });
        if declared_gesture_won {
            self.take_from_the_older_routing(pointer, time);
        } else {
            self.let_go_of_scrollers(&scrollers_out, pointer, time);
        }
        for (gesture, follows) in &won_two_fingers {
            self.win_the_finger_beside(place, gesture, *follows, time);
        }
        for sent in sent {
            self.requests.send(sent);
        }
    }

    fn win_the_finger_beside(
        &mut self,
        place: usize,
        gesture: &Rc<Gesture<A>>,
        follows: bool,
        time: HostTime,
    ) {
        let Some(beside) = place_of_contest_beside(&self.contests.under_way, place) else {
            return;
        };
        let contest = &mut self.contests.under_way[beside];
        contest.win_with_the_other_finger(gesture, follows);
        let pointer = *contest.last_event();
        self.take_from_the_older_routing(&pointer, time);
    }

    fn take_from_the_older_routing(&mut self, pointer: &PointerEvent, time: HostTime) {
        self.cancel_touch_and_no_other(pointer, time);
        self.let_panes_go_of_unpanned_touch(pointer.pointer);
    }

    fn drop_gestures_of_views_gone(&mut self, place: usize) {
        let overlays = self.overlays_mounted.open_overlays_of_views(&self.tree);
        let is_there = |view| {
            self.tree.holds_path_in_reach(view)
                || (overlays.iter()).any(|overlay| overlay.holds_path_in_reach(view))
        };
        self.contests.under_way[place].drop_views_gone(is_there);
        if self.a_modal_overlay_is_open() {
            self.contests.under_way[place].take_away();
        }
    }

    fn let_go_of_scrollers(&self, scrollers: &[u64], pointer: &PointerEvent, time: HostTime) {
        let cancel = HostEvent {
            time,
            kind: HostEventKind::Pointer(cancelled(pointer)),
        };
        self.offer_to_scrollers_of_paths(scrollers, &cancel);
    }

    fn offer_to_scrollers_of_paths(&self, scrollers: &[u64], event: &HostEvent) {
        for scroller in scrollers {
            self.tree.offer_to_scroller_of_path(*scroller, event);
            for overlay in self.open_overlays_of_views() {
                overlay.offer_to_scroller_of_path(*scroller, event);
            }
        }
    }

    pub(super) fn topmost_views_leave_finger_to_scroller(
        &self,
        point: Point,
        scroller: ScrollerName,
    ) -> bool {
        if self.overlays_mounted.one_leaf_is_topmost(&self.tree) {
            return false;
        }
        let topmost = self.views_at(point);
        topmost
            .scroller_takes_part_at(point, scroller)
            .unwrap_or_else(|| {
                std::ptr::eq(topmost, &raw const self.tree)
                    && self.topmost_hit_kind(point) != HitKind::Toolbar
            })
    }

    fn send_what_the_winners_send(&mut self, place: usize, phase: GesturePhase) {
        hear_of_finger_beside(&mut self.contests.under_way, place);
        for sent in self.contests.under_way[place].sent_by_winners(phase) {
            self.requests.send(sent);
        }
    }
}
