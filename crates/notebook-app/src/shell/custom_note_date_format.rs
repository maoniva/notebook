use interface_kit::FieldEnd;
use notebook_editor::Action;
use notebook_model::{DatePattern, SettingValue};
use notebook_settings::{NOTE_DATE_FORMAT, SettingsHolder};

use super::NotebookShell;

impl NotebookShell {
    pub(super) fn choose_custom_note_date_format(&mut self) {
        if self.model.custom_note_date_format().is_none() {
            let pattern = self.note_date_pattern_in_settings_pane();
            self.edit_custom_note_date_format(pattern);
        }
    }

    pub(super) fn type_custom_note_date_format(&mut self, typed: String) {
        let reads = DatePattern::read(&typed).is_ok();
        self.edit_custom_note_date_format(Some(typed.clone()));
        if reads {
            let _ = self.apply_action(
                Action::SetSetting {
                    holder: SettingsHolder::Library,
                    setting: &NOTE_DATE_FORMAT,
                    value: SettingValue::Text(typed),
                    settled: true,
                },
                self.last_event_time,
            );
        }
    }

    pub(super) fn finish_custom_note_date_format(&mut self, end: FieldEnd) {
        if end == FieldEnd::Submitted {
            return;
        }
        let refused = self
            .model
            .custom_note_date_format()
            .is_some_and(|text| DatePattern::read(text).is_err());
        if refused {
            let pattern = self.note_date_pattern_in_settings_pane();
            self.edit_custom_note_date_format(pattern);
        } else {
            let _ = self.apply_action(Action::CloseSettingsPane, self.last_event_time);
        }
    }

    pub(super) fn end_custom_note_date_format(&mut self) {
        self.edit_custom_note_date_format(None);
    }

    pub(super) fn end_custom_note_date_format_over_another_pattern(
        &mut self,
        pattern_before: Option<&str>,
    ) {
        let pattern = self.note_date_pattern_in_settings_pane();
        if pattern.as_deref() != pattern_before
            && pattern.as_deref() != self.model.custom_note_date_format()
        {
            self.end_custom_note_date_format();
        }
    }

    pub(super) fn note_date_pattern_in_settings_pane(&self) -> Option<String> {
        let shown = self.settings_in_settings_pane()?;
        Some(shown.library.note_date_format.text().to_owned())
    }

    fn edit_custom_note_date_format(&mut self, text: Option<String>) {
        if self.model.custom_note_date_format() != text.as_deref() {
            let _ = self.apply_action(Action::EditCustomNoteDateFormat(text), self.last_event_time);
        }
    }
}
