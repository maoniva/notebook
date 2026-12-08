use interface_kit::{ControlDescriptions, View, column};
use part_timing::time_part;
use reactive_values::Reactive;

use super::{AppNews, WHOLE_AREA};
use crate::shell::NotebookShell;

const NOTEBOOK_VIEW_DESCRIBED: &str = "notebook_view_described";

#[derive(Clone, Copy, Debug)]
pub(super) struct ShellDescriptionValues {
    notebook_view: Reactive<ControlDescriptions>,
}

impl ShellDescriptionValues {
    pub(super) fn of(shell: &NotebookShell) -> Self {
        Self {
            notebook_view: Reactive::new(
                "notebook view described",
                shell.notebook_view_described(),
            ),
        }
    }

    pub(super) fn stamp(self, shell: &NotebookShell) {
        self.notebook_view
            .set(time_part(NOTEBOOK_VIEW_DESCRIBED, || {
                shell.notebook_view_described()
            }));
    }

    pub(super) fn notebook_view(self) -> View<AppNews> {
        column(Vec::new())
            .named("notebook view described")
            .describe_from(self.notebook_view)
            .focused_at_start()
            .described_focused_with_window()
            .style(WHOLE_AREA)
    }
}
