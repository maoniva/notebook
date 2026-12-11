use interface_kit::{DialogContent, DialogEvents, View, dialog};
use reactive_values::Reactive;

use super::AppNews;
use crate::shell::NotebookShell;

#[derive(Clone, Copy, Debug)]
pub(super) struct WarmUpDialogValue {
    content: Reactive<Option<DialogContent>>,
}

impl WarmUpDialogValue {
    pub(super) fn new() -> Self {
        Self {
            content: Reactive::new("warm-up dialog", None),
        }
    }

    pub(super) fn stamp(self, shell: &NotebookShell) {
        self.content.set_when_changed(
            |held| held.as_ref() == shell.warm_up_dialog(),
            || shell.warm_up_dialog().cloned(),
        );
    }

    pub(super) fn dialog_over(self, root: View<AppNews>) -> View<AppNews> {
        root.overlay(
            self.content.map(Option::is_some),
            "warm-up dialog",
            self,
            warm_up_dialog,
        )
    }
}

fn warm_up_dialog(value: WarmUpDialogValue) -> View<AppNews> {
    dialog(
        value
            .content
            .map(|content| content.clone().unwrap_or_else(DialogContent::empty)),
        DialogEvents {
            answered: AppNews::NotesSidebarDialogAnswered,
        },
    )
}
