use host_contract::{HostEvent, HostEventKind, HostRequest, HostTime};

use crate::view_tree::kit_app::KitApp;

/// The wakes the kit asks the host for. The host keeps only the last it is asked for, so the kit asks for the earliest
/// of its leaves' and scrollers' and of the fingers' it waits on, and again for what is left once one has come.
#[derive(Clone, Copy, Debug, Default)]
pub struct WakesAsked {
    by_leaves: Option<HostTime>,
    of_host: Option<HostTime>,
}

impl WakesAsked {
    pub(super) fn follow_wake(&mut self, event: &HostEvent) {
        if event.kind == HostEventKind::Wake {
            self.of_host = None;
            self.by_leaves = self.by_leaves.filter(|at| *at > event.time);
        }
    }
}

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    pub(super) fn ask_for_the_earliest_wake(&mut self, newly_asked_by_leaves: Option<HostTime>) {
        self.requests.wakes_asked.by_leaves =
            newly_asked_by_leaves.or(self.requests.wakes_asked.by_leaves);
        let earliest = [
            self.requests.wakes_asked.by_leaves,
            self.finger_on_held_row().map(|finger| finger.until),
            self.finger_resting_on_a_menu_button()
                .map(|finger| finger.until),
        ]
        .into_iter()
        .flatten()
        .min();
        if let Some(at) = earliest
            && (newly_asked_by_leaves.is_some() || earliest != self.requests.wakes_asked.of_host)
        {
            self.requests.wakes_asked.of_host = earliest;
            self.requests.request(HostRequest::WakeAt(at));
        }
    }
}
