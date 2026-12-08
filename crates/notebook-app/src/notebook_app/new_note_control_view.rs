use interface_kit::{ControlDescriptions, View, column, presses_button};
use part_timing::time_part;
use reactive_values::Reactive;

use super::{AppNews, WHOLE_AREA};
use crate::shell::{ControlUsedByKey, NotebookShell};

const NEW_NOTE_CONTROL_DESCRIBED: &str = "new_note_control_described";

#[derive(Clone, Copy, Debug)]
pub(super) struct NewNoteControlValues {
    described: Reactive<ControlDescriptions>,
}

impl NewNoteControlValues {
    pub(super) fn of(shell: &NotebookShell) -> Self {
        Self {
            described: Reactive::new(
                "new note control described",
                shell.new_note_control_described(),
            ),
        }
    }

    pub(super) fn stamp(self, shell: &NotebookShell) {
        self.described
            .set(time_part(NEW_NOTE_CONTROL_DESCRIBED, || {
                shell.new_note_control_described()
            }));
    }

    pub(super) fn view(self) -> View<AppNews> {
        column(Vec::new())
            .named("new note control")
            .describe_from(self.described)
            .on_keys(
                presses_button,
                AppNews::ControlUsedByKey(ControlUsedByKey::NewNoteControl),
            )
            .style(WHOLE_AREA)
    }
}
