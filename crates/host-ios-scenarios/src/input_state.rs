use std::fmt::Write as _;

use host_apple::Utf16Range;

use super::hooks::documents;
use super::json_text::quoted;

/// What a text input holds, for a scenario to read.
pub struct InputState {
    /// All its text.
    pub text: String,
    /// What is selected.
    pub selection: Utf16Range,
    /// What is being composed, if anything.
    pub marked: Option<Utf16Range>,
}

/// Writes `state` to `Documents/state.json` in the app's container.
pub fn write_state(state: &InputState) {
    let mut json = String::from("{");
    if let Some(marked) = state.marked {
        let _ = write!(json, "\"marked\": [{}, {}], ", marked.start, marked.end);
    }
    let _ = write!(
        json,
        "\"selection\": [{}, {}], \"text\": {}}}",
        state.selection.start,
        state.selection.end,
        quoted(&state.text)
    );
    let _ = std::fs::write(documents().join("state.json"), json);
}
