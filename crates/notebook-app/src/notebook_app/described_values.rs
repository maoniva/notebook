use host_contract::KeyEvent;
use interface_kit::{ControlDescription, ControlDescriptions, View, column};
use part_timing::time_part;
use reactive_values::Reactive;

use super::{AppNews, WHOLE_AREA};
use crate::shell::{NotebookShell, control_used_by_key};

const NOTEBOOK_VIEW_DESCRIBED: &str = "notebook_view_described";
const NEW_NOTE_CONTROL_DESCRIBED: &str = "new_note_control_described";
const SIDEBARS_DESCRIBED: &str = "sidebars_described";
const INFO_SIDEBAR_DESCRIBED: &str = "info_sidebar_described";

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
        self.notebook_view
            .set(time_part(NOTEBOOK_VIEW_DESCRIBED, || {
                shell.notebook_view_described()
            }));
        self.new_note_control
            .set(time_part(NEW_NOTE_CONTROL_DESCRIBED, || {
                shell.new_note_control_described()
            }));
        self.sidebars
            .set(time_part(SIDEBARS_DESCRIBED, || shell.sidebars_described()));
        self.info_sidebar.set(time_part(INFO_SIDEBAR_DESCRIBED, || {
            shell.info_sidebar_described()
        }));
    }

    pub(super) fn notebook_view(self) -> View<AppNews> {
        described_view("notebook view described", self.notebook_view)
            .focused_at_start()
            .described_focused_with_window()
    }

    pub(super) fn new_note_control(self) -> View<AppNews> {
        described_view("new note control described", self.new_note_control)
    }

    pub(super) fn sidebars(self) -> View<AppNews> {
        described_view("sidebars described", self.sidebars)
    }

    pub(super) fn info_sidebar(self) -> View<AppNews> {
        described_view("info sidebar described", self.info_sidebar)
    }
}

fn control_used_by_key_news(described: &ControlDescription, key: &KeyEvent) -> Option<AppNews> {
    control_used_by_key(described, key).map(AppNews::ControlUsedByKey)
}

fn described_view(name: &'static str, described: Reactive<ControlDescriptions>) -> View<AppNews> {
    column(Vec::new())
        .named(name)
        .describe_from(described)
        .on_described_key(control_used_by_key_news)
        .style(WHOLE_AREA)
}
