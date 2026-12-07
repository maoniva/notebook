use interface_kit::{ControlDescriptions, View, column};
use reactive_values::Reactive;

use super::{AppNews, WHOLE_AREA};
use crate::shell::{
    ControlUsedByKey, NotebookShell, info_sidebar_control_used, new_note_control_used,
    sidebars_control_used,
};

#[derive(Clone, Copy, Debug)]
pub(super) struct ShellDescriptionValues {
    notebook_view: Reactive<ControlDescriptions>,
    new_note_control: Reactive<ControlDescriptions>,
    sidebars: Reactive<ControlDescriptions>,
    info_sidebar: Reactive<ControlDescriptions>,
}

impl ShellDescriptionValues {
    pub(super) fn of(shell: &NotebookShell) -> Self {
        Self {
            notebook_view: Reactive::new(
                "notebook view described",
                shell.notebook_view_described(),
            ),
            new_note_control: Reactive::new(
                "new note control described",
                shell.new_note_control_described(),
            ),
            sidebars: Reactive::new("sidebars described", shell.sidebars_described()),
            info_sidebar: Reactive::new("info sidebar described", shell.info_sidebar_described()),
        }
    }

    pub(super) fn stamp(self, shell: &NotebookShell) {
        self.notebook_view.set(shell.notebook_view_described());
        self.new_note_control
            .set(shell.new_note_control_described());
        self.sidebars.set(shell.sidebars_described());
        self.info_sidebar.set(shell.info_sidebar_described());
    }

    pub(super) fn notebook_view(self) -> View<AppNews> {
        described_view("notebook view described", self.notebook_view)
    }

    pub(super) fn new_note_control(self) -> View<AppNews> {
        described_view("new note control described", self.new_note_control)
            .on_described_key(|described, key| sent(new_note_control_used(described, key)))
    }

    pub(super) fn sidebars(self) -> View<AppNews> {
        described_view("sidebars described", self.sidebars)
            .on_described_key(|described, key| sent(sidebars_control_used(described, key)))
    }

    pub(super) fn info_sidebar(self) -> View<AppNews> {
        described_view("info sidebar described", self.info_sidebar)
            .on_described_key(|described, key| sent(info_sidebar_control_used(described, key)))
    }
}

fn sent(used: Option<ControlUsedByKey>) -> Option<AppNews> {
    used.map(AppNews::UsedByKey)
}

fn described_view(name: &'static str, described: Reactive<ControlDescriptions>) -> View<AppNews> {
    column(Vec::new())
        .named(name)
        .describe_from(described)
        .style(WHOLE_AREA)
}
