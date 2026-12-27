use host_contract::{Capitalize, HostRequest, InputContentType, ReturnKey, TextInputRequest};
use notebook_settings::CapitalsInEffect;

use crate::shell::NotebookShell;

const fn note_text(capitalize: Capitalize) -> InputContentType {
    InputContentType {
        multiline: true,
        autocorrect: true,
        spellcheck: true,
        capitalize,
        return_key: ReturnKey::NewLine,
    }
}

impl NotebookShell {
    pub(super) fn ask_for_text_input(&mut self) {
        let chose_off = self
            .settings
            .capitals_in_effect()
            .is_some_and(CapitalsInEffect::person_chose_off);
        let capitalize = if chose_off {
            Capitalize::None
        } else {
            Capitalize::Sentences
        };
        self.requests
            .push(HostRequest::TextInput(TextInputRequest::Start {
                content_type: note_text(capitalize),
                scroller: Some(crate::shell::notebook_view_scrolling::NOTEBOOK_SCROLLER),
            }));
    }

    pub(in crate::shell) fn tell_text_input_of_the_capitals_chosen(&mut self) {
        if self.text_input_started {
            self.ask_for_text_input();
        }
    }
}
