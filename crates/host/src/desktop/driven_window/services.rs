use host_contract::{App, EventOutcome, RequestId, ServiceResult};

use super::DrivenWindow;

impl<A: App> DrivenWindow<A> {
    /// Tells the app the answer to its host service request `id`. A driven window answers none itself.
    pub fn answer_service(&mut self, id: RequestId, result: ServiceResult) -> EventOutcome {
        let outcome = self.parts.host.answer_service(id, result, self.parts.time);
        self.end_turn();
        outcome
    }
}
