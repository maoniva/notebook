use super::ScriptRun;
use crate::script::menu_bar_steps::{MenuBarStep, menu_words};

impl ScriptRun {
    pub(super) fn take_menu_bar_step(&mut self, step: &MenuBarStep) -> Result<(), String> {
        match step {
            MenuBarStep::Choose(label) => {
                let outcome = self.host.choose_menu_bar_item(label)?;
                self.last_outcome = Some(outcome);
                Ok(())
            }
            MenuBarStep::ExpectMenu(expected) => {
                let menus = &self.menu_bar;
                let found = menus.iter().find(|menu| menu.title == expected.title);
                match found {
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
    }
}
