use crate::describing::{ControlId, DescribedControls};
use crate::keyboard_focus::{FocusCause, KeyboardFocus};
use crate::view_tree::kit_app::KitApp;
use crate::view_tree::node::OverlayTextInput;
use crate::view_tree::views_seen::{FocusRequest, FocusSeen, TextInputUnderOverlay, ViewsSeen};

/// The focus requests the kit took from the leaves that follow the views and has not yet applied.
#[derive(Debug, Default)]
pub struct FocusRequestsHeld {
    taken: Vec<FocusRequestTaken>,
    waiting: Option<FocusMove>,
    frames_drawn: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FocusRequestTaken {
    request: FocusRequest,
    event_scrolls_to_focus: bool,
}

/// A move of the focus that a leaf that follows the views asked for, kept while no view describes its
/// control until a view does, a newer request replaces it, or a frame drawn after the one it was taken in ends without
/// it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FocusMove {
    control: ControlId,
    cause: FocusCause,
    event_scrolls_to_focus: bool,
    taken_in_frame: u64,
}

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) fn tell_followers_of_views(&mut self) {
        if !self.shows_views_follower() {
            return;
        }
        self.apply_focus_requests();
        self.tell_followers_what_is_seen();
    }

    pub(super) fn tell_followers_of_a_moved_focus(&mut self) {
        if self.shows_views_follower() && self.apply_focus_requests() {
            self.tell_followers_what_is_seen();
        }
    }

    fn tell_followers_what_is_seen(&mut self) {
        self.tell_each_follower_of_views();
        if self.apply_focus_requests() {
            self.tell_each_follower_of_views();
            self.take_focus_requests_to_apply_later();
        }
    }

    fn shows_views_follower(&self) -> bool {
        let mut shows_one = false;
        self.overlays_mounted
            .visit_tree_and_open(&self.tree, &mut |views| {
                shows_one = shows_one || views.holds_views_follower();
            });
        shows_one
    }

    fn tell_each_follower_of_views(&self) {
        let seen = self.views_seen();
        self.overlays_mounted
            .visit_tree_and_open(&self.tree, &mut |views| views.tell_views_followers(&seen));
    }

    fn take_followers_focus_requests(&mut self) {
        let mut requests = Vec::new();
        self.overlays_mounted
            .visit_tree_and_open(&self.tree, &mut |views| {
                views.take_followers_focus_requests(&mut requests);
            });
        let event_scrolls_to_focus = self.focus.event_scrolls_to_focus();
        let taken = requests.into_iter().map(|request| FocusRequestTaken {
            request,
            event_scrolls_to_focus,
        });
        self.focus_requests.taken.extend(taken);
    }

    fn views_seen(&self) -> ViewsSeen {
        ViewsSeen {
            described: self.described_controls(),
            focus: self.focus_seen(),
            text_input_under_overlay: match self.tree.text_input_of_topmost_overlay() {
                OverlayTextInput::NotHeld => TextInputUnderOverlay::Left,
                OverlayTextInput::Held(..) => TextInputUnderOverlay::HeldByItsField,
                OverlayTextInput::StoppedUnderIt => TextInputUnderOverlay::Stopped,
            },
        }
    }

    pub(super) fn focus_seen(&self) -> FocusSeen {
        FocusSeen {
            focused: self.focus.focused(),
            ring_shows: self.focus.ring_shows(),
        }
    }

    pub(super) fn take_focus_requests_to_apply_later(&mut self) {
        let held = self.focus_requests.taken.len();
        self.take_followers_focus_requests();
        if self.focus_requests.taken.len() > held {
            self.want_frame();
        }
    }

    pub(super) fn tell_views_followers_and_end_stale_focus_wait(&mut self) {
        self.focus_requests.frames_drawn += 1;
        self.tell_followers_of_views();
        self.focus_requests.end_wait_taken_before_this_frame();
    }

    fn apply_focus_requests(&mut self) -> bool {
        self.take_followers_focus_requests();
        let requests = std::mem::take(&mut self.focus_requests.taken);
        let waiting = self.focus_requests.waiting.take();
        if requests.is_empty() && waiting.is_none() {
            return false;
        }
        let before = self.focus_seen();
        let described = self.described_controls();
        if requests.is_empty()
            && let Some(waiting) = waiting
        {
            self.move_focus_or_wait(waiting, &described);
        }
        let taken_in_frame = self.focus_requests.frames_drawn;
        for FocusRequestTaken {
            request,
            event_scrolls_to_focus,
        } in requests
        {
            self.focus_requests.waiting = None;
            match request {
                FocusRequest::MoveTo { control, cause } => {
                    let focus_move = FocusMove {
                        control,
                        cause,
                        event_scrolls_to_focus,
                        taken_in_frame,
                    };
                    self.move_focus_or_wait(focus_move, &described);
                    if self.focus_requests.waiting.is_some() {
                        self.want_frame();
                    }
                }
                FocusRequest::BackToStart { cause } => {
                    self.move_focus_as_in_the_event_that_asked(event_scrolls_to_focus, |focus| {
                        focus.go_back_to_start(&described, cause);
                    });
                }
            }
        }
        if self.focus_seen() == before {
            return false;
        }
        self.follow_text_input();
        true
    }

    fn move_focus_or_wait(&mut self, focus_move: FocusMove, described: &DescribedControls) {
        if self.focus.may_focus(focus_move.control, described) {
            self.move_focus_as_in_the_event_that_asked(
                focus_move.event_scrolls_to_focus,
                |focus| {
                    focus.move_to(focus_move.control, focus_move.cause);
                },
            );
        } else if !described.describes(focus_move.control) {
            self.focus_requests.waiting = Some(focus_move);
        }
    }

    fn move_focus_as_in_the_event_that_asked(
        &mut self,
        event_scrolls_to_focus: bool,
        move_focus: impl FnOnce(&mut KeyboardFocus),
    ) {
        let event_now_scrolls = self.focus.event_scrolls_to_focus();
        self.focus
            .set_event_scrolls_to_focus(event_scrolls_to_focus);
        move_focus(&mut self.focus);
        self.focus.set_event_scrolls_to_focus(event_now_scrolls);
    }
}

impl FocusRequestsHeld {
    fn end_wait_taken_before_this_frame(&mut self) {
        let frame = self.frames_drawn;
        if self
            .waiting
            .is_some_and(|waiting| waiting.taken_in_frame < frame)
        {
            self.waiting = None;
        }
    }
}
