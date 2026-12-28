use host_contract::{
    AppArea, Haptics, HostEvent, HostEventKind, HostState, PointerPhase, ScrollPhase,
    ScrollerMotion,
};

use crate::keyboard_focus::KeyboardFocus;
use crate::view_tree::kit_app::KitApp;
use crate::view_tree::node::ScrollOutcome;

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) fn follow_host_state(&mut self, state: &HostState) {
        let scrolls_to_field = self.focused_field_surroundings_change_with(state);
        self.host_state.follow(state.clone());
        self.requests
            .set_plays_haptics(state.abilities.haptics == Haptics::Played);
        self.tree.follow_host(&self.host_state);
        self.want_frame();
        if scrolls_to_field {
            self.focus.want_scroll_to_focus();
        }
    }

    fn focused_field_surroundings_change_with(&self, state: &HostState) -> bool {
        if !self.a_field_takes_typing() {
            return false;
        }
        if self.text_input_leaf_lies_in_sheet() {
            return state.sheet.is_some() && state.sheet != self.host_state.sheet();
        }
        let keyboard_before = self.host_state.area().and_then(|area| area.keyboard);
        state.area.keyboard.is_some() && state.area.keyboard != keyboard_before
    }

    pub(super) fn waiting_scroll_to_focus_may_go_on_after(&self, event: &HostEvent) -> bool {
        let a_scroller_may_be_let_go = match &event.kind {
            HostEventKind::ScrollerMoved { motion, .. } => *motion != ScrollerMotion::Dragging,
            HostEventKind::Scroll(scroll) => scroll.phase != ScrollPhase::FingerMove,
            HostEventKind::Pointer(pointer) => {
                matches!(pointer.phase, PointerPhase::Up | PointerPhase::Cancel)
            }
            _ => false,
        };
        a_scroller_may_be_let_go && self.focus.scroll_to_focus_waits()
    }

    pub(super) fn scroll_to_moved_focus(&mut self, area: AppArea) {
        if !self.focus.take_scroll_to_focus_wanted() {
            return;
        }
        let mut outcome = self.scroll_to_focused_control();
        while outcome == ScrollOutcome::Moved {
            self.lay_out(area.size, area.scale.0);
            outcome = self.scroll_to_focused_control();
        }
        if outcome == ScrollOutcome::Waits {
            self.focus.let_scroll_to_focus_wait();
        }
    }

    pub(super) fn scroll_to_focus_moved_by_followers(&mut self, area: AppArea) {
        if self.focus.scroll_to_focus_wanted() {
            self.want_frame();
            self.scroll_to_moved_focus(area);
            self.follow_text_input();
        }
    }

    fn scroll_to_focused_control(&self) -> ScrollOutcome {
        let focused = self.focus.focused();
        let stops = || KeyboardFocus::stops(&self.describe_tree_and_overlays());
        (self.open_overlays_of_views().into_iter().rev())
            .chain(std::iter::once(&self.tree))
            .find_map(|views| views.scroll_to_control(focused, &stops))
            .map_or(ScrollOutcome::Nothing, |scrolled| scrolled.outcome)
    }
}
