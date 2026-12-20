use notebook_model::BlockId;

use super::Saving;

impl Saving {
    /// Whether the last change to `block` that is unsaved, or sent and not answered yet, removes it.
    pub fn removes(&self, block: BlockId) -> bool {
        self.change_of(block).is_some_and(Option::is_none)
    }

    /// Whether a save that removes `block` is sent and not answered yet, so that storage may no longer hold it.
    pub fn has_sent_removal(&self, block: BlockId) -> bool {
        (self.sent.iter()).any(|(_, sent)| matches!(sent.changes.change_of(block), Some(None)))
    }
}
