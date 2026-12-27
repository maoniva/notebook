use notebook_model::{IgnoredWords, Time};

/// The words ignored: every one held, and those no save sent holds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HeldIgnoredWords {
    held: IgnoredWords,
    unsaved: IgnoredWords,
    last_ignored: Option<Time>,
}

impl HeldIgnoredWords {
    pub const fn held(&self) -> &IgnoredWords {
        &self.held
    }

    pub fn take_in(&mut self, stored: &IgnoredWords) {
        self.held.extend(stored.iter().map(str::to_owned));
    }

    pub fn ignore(&mut self, word: &str, time: Time) {
        if self.held.ignore(word) {
            self.unsaved.ignore(word);
            self.last_ignored = Some(time);
        }
    }

    pub fn last_unsaved(&self) -> Option<Time> {
        self.last_ignored.filter(|_| !self.unsaved.is_empty())
    }

    pub fn take_unsaved(&mut self) -> IgnoredWords {
        std::mem::take(&mut self.unsaved)
    }

    pub fn keep_unsaved_again(&mut self, refused: &IgnoredWords, sent_at: Time) {
        if self.unsaved.is_empty() && !refused.is_empty() {
            self.last_ignored = Some(sent_at);
        }
        self.unsaved.extend(refused.iter().map(str::to_owned));
    }
}
