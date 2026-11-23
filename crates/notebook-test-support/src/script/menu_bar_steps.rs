use host_contract::{MenuBarItem, MenuBarMenu};

use crate::script::block_lines::quoted;
use crate::script::steps::{ReadStep, Step};
use crate::script::words::Values;

/// A step about the menu bar the app asks the host for: choosing an item, or what its menus hold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuBarStep {
    /// The person chooses the item that reads this label.
    Choose(String),
    /// A menu of the menu bar the app last asked for, with its items in order.
    ExpectMenu(MenuBarMenu),
}

/// The steps about the menu bar, read beside the others.
pub const MENU_BAR_STEPS: &[(&str, ReadStep)] = &[
    ("choose menu bar item", |values| {
        Ok(Step::MenuBar(MenuBarStep::Choose(quoted(values)?)))
    }),
    ("expect menu bar menu", read_expect_menu),
];

fn read_expect_menu(values: &mut Values) -> Result<Step, String> {
    let title = quoted(values)?;
    values.exactly("holds")?;
    let mut items = Vec::new();
    loop {
        let label = quoted(values)?;
        values.exactly("key")?;
        let key = values.word("a key, or none")?.text.clone();
        let key = if key == "none" {
            None
        } else {
            let mut characters = key.chars();
            match (characters.next(), characters.next()) {
                (Some(key), None) => Some(key),
                _ => {
                    return Err(format!(
                        "expected one character as the key, but found \"{key}\""
                    ));
                }
            }
        };
        values.exactly("for")?;
        let action = quoted(values)?;
        items.push(MenuBarItem { label, key, action });
        if !values.next_is(",") {
            return Ok(Step::MenuBar(MenuBarStep::ExpectMenu(MenuBarMenu {
                title,
                items,
            })));
        }
        values.exactly(",")?;
    }
}

/// A menu as a script writes it, after `expect menu bar menu`.
pub fn menu_words(menu: &MenuBarMenu) -> String {
    let items: Vec<String> = menu
        .items
        .iter()
        .map(|item| {
            let key = item.key.map_or_else(|| "none".to_owned(), String::from);
            format!("\"{}\" key {key} for \"{}\"", item.label, item.action)
        })
        .collect();
    format!("\"{}\" holds {}", menu.title, items.join(", "))
}
