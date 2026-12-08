use part_timing::time_part;

use crate::view_tree::kit_app::KitApp;
use crate::view_tree::kit_app::timed_parts::STAMPING_VALUES;

impl<M, V: Copy, A: Clone + Send + std::fmt::Debug + 'static> KitApp<M, V, A> {
    /// Keeps a record of the actions applied for each frame from now on, for [`Self::actions_applied`].
    pub fn keep_actions_applied(&mut self) {
        self.actions_pending = Some(Vec::new());
    }

    /// The actions applied for the last frame, since the frame before it, in the order they were applied, each named
    /// by the store it went to, or `app` for the app's own, as `form: Done`, once [`Self::keep_actions_applied`] asked
    /// for them.
    #[must_use]
    pub fn actions_applied(&self) -> &[String] {
        &self.actions_applied
    }

    pub(super) fn apply_action(&mut self, action: A) {
        let model = self
            .model
            .take()
            .expect("the model is back once its action is applied");
        let model = (self.apply)(model, action);
        self.stamp_model(&model);
        self.model = Some(model);
    }

    pub(super) fn stamp(&self) {
        self.stamp_model(self.model());
    }

    fn stamp_model(&self, model: &M) {
        time_part(STAMPING_VALUES, || (self.stamp_values)(model, &self.values));
    }

    pub(super) fn apply_sent_actions(&mut self) {
        for sent in self.requests.take_actions() {
            if let Some(action) = sent.into_action(&mut self.actions_pending) {
                if let Some(record) = &mut self.actions_pending {
                    record.push(format!("app: {action:?}"));
                }
                self.apply_action(action);
            }
        }
    }
}
