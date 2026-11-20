use host_contract::{InputOffset, InputRange, TextInputDocument};

use super::ScriptRun;

impl ScriptRun {
    pub(super) fn check_composing_range(&self, expected: Option<InputRange>) -> Result<(), String> {
        let said = |range: Option<InputRange>| {
            range.map_or_else(
                || "no composing range".to_owned(),
                |range| format!("the composing range {} to {}", range.start.0, range.end.0),
            )
        };
        let composing_range = self.host.app().composing_range();
        if composing_range == expected {
            return Ok(());
        }
        Err(format!(
            "expected {}, but there is {}",
            said(expected),
            said(composing_range)
        ))
    }

    pub(super) fn check_input_text(&self, expected: &str) -> Result<(), String> {
        let app = self.host.app();
        let input_text = app.text_in_range(InputRange {
            start: InputOffset(0),
            end: app.text_len(),
        });
        if input_text == expected {
            return Ok(());
        }
        Err(format!(
            "expected the input text {expected:?}, but it is {input_text:?}"
        ))
    }
}
