use host_contract::{MenuBarItem, MenuBarMenu};

use super::ScriptRun;
use crate::script::menu_bar_steps::{MenuBarStep, items_words, menu_words};

impl ScriptRun {
    pub(super) fn take_menu_bar_step(&mut self, step: &MenuBarStep) -> Result<(), String> {
        match step {
            MenuBarStep::Choose(label) => {
                self.check_menu_bar_item_enabled(label, true)?;
                let outcome = self.host.choose_menu_bar_item(label)?;
                self.last_outcome = Some(outcome);
                Ok(())
            }
            MenuBarStep::ExpectMenu(expected) => self.check_menu_bar_menu(expected),
            MenuBarStep::ExpectApplicationMenu(expected) => {
                let items = &self.menu_bar.application_menu;
                if items == expected {
                    return Ok(());
                }
                Err(format!(
                    "expected the application menu to hold {}, but it holds {}",
                    items_words(expected),
                    items_words(items)
                ))
            }
            MenuBarStep::ExpectItems { labels, enabled } => labels
                .iter()
                .try_for_each(|label| self.check_menu_bar_item_enabled(label, *enabled)),
            MenuBarStep::ExpectItemsChecked { labels, checked } => labels
                .iter()
                .try_for_each(|label| self.check_menu_bar_item_checked(label, *checked)),
            MenuBarStep::ExpectAskedFor(expected) => {
                let asked = std::mem::take(&mut self.menu_bar_asked_for);
                match (expected, asked) {
                    (true, false) => {
                        Err("expected the app to ask for a menu bar, but it did not".to_owned())
                    }
                    (false, true) => {
                        Err("expected the app to ask for no menu bar, but it did".to_owned())
                    }
                    _ => Ok(()),
                }
            }
        }
    }

    fn menu_bar_item(&self, label: &str) -> Result<&MenuBarItem, String> {
        self.menu_bar
            .items()
            .find(|item| item.label == label)
            .ok_or_else(|| format!("no item of the menu bar reads \"{label}\""))
    }

    fn check_menu_bar_item_checked(&self, label: &str, expected: bool) -> Result<(), String> {
        let checked = self.menu_bar_item(label)?.checked;
        if checked == expected {
            return Ok(());
        }
        let words = |checked| if checked { "checked" } else { "unchecked" };
        Err(format!(
            "expected the menu bar item \"{label}\" to be {}, but it is {}",
            words(expected),
            words(checked)
        ))
    }

    fn check_menu_bar_item_enabled(&self, label: &str, expected: bool) -> Result<(), String> {
        let item = self.menu_bar_item(label)?;
        let enabled = item
            .enabled
            .is_enabled_now(|formats| self.clipboard.holds(formats));
        if enabled == expected {
            return Ok(());
        }
        let words = |enabled| if enabled { "enabled" } else { "disabled" };
        Err(format!(
            "expected the menu bar item \"{label}\" to be {}, but it is {}",
            words(expected),
            words(enabled)
        ))
    }

    fn check_menu_bar_menu(&self, expected: &MenuBarMenu) -> Result<(), String> {
        let menus = &self.menu_bar.menus;
        match menus.iter().find(|menu| menu.title == expected.title) {
            Some(menu) if menu == expected => Ok(()),
            Some(menu) => Err(format!(
                "expected the menu bar menu {}, but it is {}",
                menu_words(expected),
                menu_words(menu)
            )),
            None => Err(format!(
                "expected the menu bar menu {}, but the menu bar holds {}",
                menu_words(expected),
                menus
                    .iter()
                    .map(|menu| format!("\"{}\"", menu.title))
                    .collect::<Vec<_>>()
                    .join(", ")
            )),
        }
    }
}
