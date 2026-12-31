use host_contract::{
    ContestOfFinger, HostEvent, HostEventKind, HostTime, PointerButton, PointerEvent, PointerId,
    PointerKind, PointerPhase,
};

use crate::gestures::{Asked, Contest, Contestant, DragPhase, LastTap, TouchOutcome, TouchPhase};
use crate::view_tree::kit_app::KitApp;
use crate::view_tree::kit_app::routing::{cancelled, ends_press};

/// The contests of the touches that are down, one for each, the tap before, which a double tap follows, and how the
/// last touch that ended came out.
pub struct TouchContests<A> {
    under_way: Vec<Contest<A>>,
    last_tap: Option<LastTap>,
    last_ended: Option<TouchOutcome>,
}

impl<A> TouchContests<A> {
    pub const NONE: Self = Self {
        under_way: Vec::new(),
        last_tap: None,
        last_ended: None,
    };
}

const fn pointer_of(event: &HostEvent) -> Option<&PointerEvent> {
    match &event.kind {
        HostEventKind::Pointer(pointer) => Some(pointer),
        _ => None,
    }
}

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    /// How the contest of the touch that went down last stands, or how it ended; `None` when no view declares a gesture
    /// where it went down.
    #[must_use]
    pub fn last_touch(&self) -> Option<TouchOutcome> {
        (self.contests.under_way.last())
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

    /// Lets time pass for the touches that are down, up to `event`: to when a touch did what the event tells of it, and
    /// to the event's time for the others.
    pub(super) fn let_time_pass_in_contests(&mut self, event: &HostEvent) {
        for place in 0..self.contests.under_way.len() {
            let contest = &self.contests.under_way[place];
            let last = *contest.last_event();
            let time = pointer_of(event)
                .filter(|pointer| contest.is_of(pointer.pointer))
                .map_or(event.time, |pointer| pointer.done_at(event.time));
            self.ask_contest(place, TouchPhase::TimePassed, &last, time);
        }
    }

    /// Begins the contest of the touch that `event` puts down, where a view declares a gesture that takes part, and says
    /// whether it did.
    pub(super) fn begin_contest(&mut self, event: &HostEvent) -> bool {
        let Some(pointer) = pointer_of(event).filter(|pointer| {
            pointer.phase == PointerPhase::Down && pointer.button == Some(PointerButton::Primary)
        }) else {
            return false;
        };
        self.contests
            .under_way
            .retain(|contest| !contest.is_of(pointer.pointer));
        self.contests.last_ended = None;
        let last_tap = self.contests.last_tap.take();
        let contestants =
            (self.views_at(pointer.position)).contestants_at(pointer.position, pointer.kind);
        if !contestants.iter().any(Contestant::is_declared) {
            return false;
        }
        let double_click_interval = (self.host_state.state())
            .map(|state| state.preferences.double_click_interval)
            .unwrap_or_default();
        let time = pointer.done_at(event.time);
        self.contests.under_way.push(Contest::new(
            pointer,
            time,
            contestants,
            last_tap,
            double_click_interval,
        ));
        let place = self.contests.under_way.len() - 1;
        self.ask_contest(place, TouchPhase::WentDown, pointer, time);
        true
    }

    /// Whether the press `event` that began a contest is the contest's alone, as a mouse's is: all it does beside is move
    /// the focus.
    pub(super) fn contest_keeps_from_its_down(&mut self, event: &HostEvent) -> bool {
        let Some(mouse) = pointer_of(event).filter(|pointer| pointer.kind == PointerKind::Mouse)
        else {
            return false;
        };
        self.let_press_move_the_focus(mouse, mouse.position, event.time);
        true
    }

    /// Gives `event` to the contest of its touch, and says whether the touch is the contest's alone, so that nothing of
    /// the older routing hears of it: once a declared gesture won, and for a mouse throughout.
    pub(super) fn contest_keeps(&mut self, event: &HostEvent) -> bool {
        let Some(pointer) = pointer_of(event).filter(|pointer| pointer.phase != PointerPhase::Down)
        else {
            return false;
        };
        let Some(place) =
            (self.contests.under_way.iter()).position(|contest| contest.is_of(pointer.pointer))
        else {
            return false;
        };
        let time = pointer.done_at(event.time);
        let lifts = pointer.phase != PointerPhase::Cancel && ends_press(pointer);
        if pointer.phase == PointerPhase::Cancel {
            self.contests.under_way[place].take_away();
            self.send_what_the_winner_sends(place, DragPhase::Cancelled);
        } else {
            let was_won = self.contests.under_way[place].is_won_by_a_declared_gesture();
            self.ask_contest(place, TouchPhase::Moved, pointer, time);
            if was_won && !lifts {
                self.send_what_the_winner_sends(place, DragPhase::Moved);
            }
        }
        if lifts {
            self.ask_contest(place, TouchPhase::Lifted, pointer, time);
            self.send_what_the_winner_sends(place, DragPhase::Ended);
        }
        let keeps = self.contests.under_way[place].is_won_by_a_declared_gesture()
            || pointer.kind == PointerKind::Mouse;
        if ends_press(pointer) {
            let contest = self.contests.under_way.remove(place);
            self.contests.last_tap = contest.as_a_tap(time).filter(|_| lifts);
            self.contests.last_ended = Some(contest.outcome());
        }
        keeps
    }

    /// Whether a declared gesture may still win the touch of `event`.
    pub(super) fn is_in_an_undecided_contest(&self, event: &HostEvent) -> bool {
        pointer_of(event).is_some_and(|pointer| {
            self.contest_standing_of(pointer.pointer) == ContestOfFinger::Undecided
        })
    }

    /// Ends the contests of touches that a gesture of the older routing took: a view's press that acts as it goes down,
    /// a drag, the panes' pan or a row's swipe.
    pub(super) fn end_contests_the_older_routing_won(&mut self) {
        for place in 0..self.contests.under_way.len() {
            let contest = &self.contests.under_way[place];
            if contest.is_undecided() && self.older_routing_took(contest.last_event().pointer) {
                self.contests.under_way[place].lose_to_the_older_routing();
            }
        }
    }

    fn older_routing_took(&self, pointer: PointerId) -> bool {
        self.held_press.is_some_and(|press| press.holds(pointer))
            || (self.dragging.as_ref()).is_some_and(|dragging| dragging.is_held_by(pointer))
            || (self.touched_panes.as_ref()).is_some_and(|panes| panes.place.pans_with(pointer))
            || (self.a_finger_swipes_a_row()
                && self.row_hold.is_some_and(|hold| hold.holds(pointer)))
    }

    fn ask_contest(
        &mut self,
        place: usize,
        phase: TouchPhase,
        pointer: &PointerEvent,
        time: HostTime,
    ) {
        self.drop_gestures_of_views_gone(place);
        let Asked {
            declared_gesture_won,
            scrollers_out,
        } = self.contests.under_way[place].ask(phase, pointer, time);
        if declared_gesture_won {
            self.cancel_what_the_pointer_began(pointer, time);
            self.let_panes_go_of_unpanned_touch(pointer.pointer);
            self.send_what_the_winner_sends(place, DragPhase::Began);
        } else {
            self.let_go_of_scrollers(&scrollers_out, pointer, time);
        }
    }

    fn drop_gestures_of_views_gone(&mut self, place: usize) {
        let overlays = self.overlays_mounted.open_overlays_of_views(&self.tree);
        let is_covered = self.a_modal_overlay_is_open();
        let is_there = |view| {
            !is_covered
                && (self.tree.holds_path_in_reach(view)
                    || (overlays.iter()).any(|overlay| overlay.holds_path_in_reach(view)))
        };
        self.contests.under_way[place].drop_views_gone(is_there);
    }

    fn let_go_of_scrollers(&self, scrollers: &[u64], pointer: &PointerEvent, time: HostTime) {
        let cancel = HostEvent {
            time,
            kind: HostEventKind::Pointer(cancelled(pointer)),
        };
        for scroller in scrollers {
            self.tree.offer_to_scroller_of_path(*scroller, &cancel);
            for overlay in self.open_overlays_of_views() {
                overlay.offer_to_scroller_of_path(*scroller, &cancel);
            }
        }
    }

    fn send_what_the_winner_sends(&mut self, place: usize, phase: DragPhase) {
        if let Some(sent) = self.contests.under_way[place].sent_by_winner(phase) {
            self.requests.send(sent);
        }
    }
}
