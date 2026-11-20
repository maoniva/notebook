use host_contract::{App, EventOutcome, RequestId, ServiceResult};

use super::DrivenWindow;

impl<A: App> DrivenWindow<A> {
    /// Tells the app the answer to its host service request `id`. A driven window answers none itself.
    pub fn answer_service(&mut self, id: RequestId, result: ServiceResult) -> EventOutcome {
        let outcome = self.parts.host.answer_service(id, result, self.parts.time);
        self.end_turn();
        outcome
    }

    /// Tells the app a thread woke it, if one did outside a call to the app since the last time, as the platform's
    /// wake of the event loop would. A wake made during a call is passed on when that call returns.
    pub fn pass_thread_wakes(&mut self) {
        self.parts.host.pass_thread_wakes(self.parts.time);
        self.end_turn();
    }
}
