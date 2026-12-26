use interface_kit::{MenuEvents, MenuShown, View, menu};
use reactive_values::Reactive;

use super::AppNews;
use crate::shell::{NotebookShell, SpellingMenuItem};

#[derive(Clone, Copy, Debug)]
pub(super) struct SpellingMenuValue {
    shown: Reactive<Option<MenuShown<SpellingMenuItem>>>,
}

impl SpellingMenuValue {
    pub(super) fn new() -> Self {
        Self {
            shown: Reactive::new("spelling menu", None),
        }
    }

    pub(super) fn stamp(self, shell: &NotebookShell) {
        self.shown.set_when_changed(
            |held| held.as_ref() == shell.opened_spelling_menu(),
            || shell.opened_spelling_menu().cloned(),
        );
    }

    pub(super) fn menu_over(self, root: View<AppNews>) -> View<AppNews> {
        root.overlay(
            self.shown.map(Option::is_some),
            "spelling menu",
            self,
            spelling_menu,
        )
    }
}

fn spelling_menu(value: SpellingMenuValue) -> View<AppNews> {
    menu(
        value
            .shown
            .map(|shown| shown.clone().unwrap_or_else(MenuShown::empty)),
        MenuEvents {
            chosen: AppNews::SpellingMenuChose,
            closed: || AppNews::SpellingMenuClosed,
        },
    )
}
