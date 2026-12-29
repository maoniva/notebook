use interface_kit::{MenuEvents, MenuShown, View, menu};
use reactive_values::Reactive;

use super::AppNews;
use crate::shell::{ContextMenuItem, NotebookShell};

#[derive(Clone, Copy, Debug)]
pub(super) struct ContextMenuValue {
    shown: Reactive<Option<MenuShown<ContextMenuItem>>>,
}

impl ContextMenuValue {
    pub(super) fn new() -> Self {
        Self {
            shown: Reactive::new("context menu", None),
        }
    }

    pub(super) fn stamp(self, shell: &NotebookShell) {
        self.shown.set_when_changed(
            |held| held.as_ref() == shell.opened_context_menu(),
            || shell.opened_context_menu().cloned(),
        );
    }

    pub(super) fn menu_over(self, root: View<AppNews>) -> View<AppNews> {
        root.overlay(
            self.shown.map(Option::is_some),
            "context menu",
            self,
            context_menu,
        )
    }
}

fn context_menu(value: ContextMenuValue) -> View<AppNews> {
    menu(
        value
            .shown
            .map(|shown| shown.clone().unwrap_or_else(MenuShown::empty)),
        MenuEvents {
            chosen: AppNews::ContextMenuChose,
            closed: || AppNews::ContextMenuClosed,
        },
    )
}
