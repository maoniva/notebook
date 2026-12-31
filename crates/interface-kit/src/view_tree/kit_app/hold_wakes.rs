use host_contract::{HostEvent, HostEventKind, HostRequest, HostTime};

use crate::view_tree::kit_app::KitApp;

/// The wakes the kit asks the host for. The host keeps only the last it is asked for, so the kit asks for the earliest
/// of the one its leaves and scrollers asked for last and those of the fingers it waits on, and again for what is left
/// once one has come. A new ask of the leaves and scrollers replaces their last.
#[derive(Clone, Copy, Debug, Default)]
pub struct WakesAsked {
    by_leaves_and_scrollers: Option<HostTime>,
    last_asked_of_the_host: Option<HostTime>,
}

impl WakesAsked {
    pub(super) fn follow_wake(&mut self, event: &HostEvent) {
        if event.kind == HostEventKind::Wake {
            self.last_asked_of_the_host = None;
            self.by_leaves_and_scrollers =
                self.by_leaves_and_scrollers.filter(|at| *at > event.time);
        }
    }
}

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) fn ask_for_the_earliest_wake(
        &mut self,
        newly_asked_by_leaves_and_scrollers: Option<HostTime>,
    ) {
        self.requests.wakes_asked.by_leaves_and_scrollers = newly_asked_by_leaves_and_scrollers
            .or(self.requests.wakes_asked.by_leaves_and_scrollers);
        let earliest = [
            self.requests.wakes_asked.by_leaves_and_scrollers,
            self.finger_waiting_for_a_row_s_menu()
                .map(|finger| finger.opens_menu_at),
            self.finger_resting_on_a_menu_button()
                .map(|finger| finger.opens_menu_at),
            self.contests_ask_again_at(),
        ]
        .into_iter()
        .flatten()
        .min();
        if let Some(at) = earliest
            && (newly_asked_by_leaves_and_scrollers.is_some()
                || earliest != self.requests.wakes_asked.last_asked_of_the_host)
        {
            self.requests.wakes_asked.last_asked_of_the_host = earliest;
            self.requests.request(HostRequest::WakeAt(at));
        }
    }
}
