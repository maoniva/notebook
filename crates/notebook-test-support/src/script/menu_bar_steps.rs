use host_contract::{MenuBarEntry, MenuBarItem, MenuBarItemEnabled, MenuBarKey, MenuBarMenu};

use crate::script::block_lines::quoted;
use crate::script::steps::{ReadStep, Step};
use crate::script::words::Values;

/// A step about the menu bar the app asks the host for: choosing an item, or what its menus hold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuBarStep {
    /// The person chooses the item that reads this label.
    Choose(String),
    /// A menu of the menu bar the app last asked for, with its items and separators in order.
    ExpectMenu(MenuBarMenu),
    /// Whether each item that reads a label can be chosen now, with what the clipboard holds.
    ExpectItems {
        /// What the items read.
        labels: Vec<String>,
        /// Whether they can be chosen.
        enabled: bool,
    },
    /// Whether the app asked for a menu bar since the last such expectation.
    ExpectAskedFor(bool),
}

/// The steps about the menu bar, read beside the others.
pub const MENU_BAR_STEPS: &[(&str, ReadStep)] = &[
    ("choose menu bar item", |values| {
        Ok(Step::MenuBar(MenuBarStep::Choose(quoted(values)?)))
    }),
    ("expect menu bar menu", read_expect_menu),
    ("expect menu bar items enabled", |values| {
        read_expect_items(values, true)
    }),
    ("expect menu bar items disabled", |values| {
        read_expect_items(values, false)
    }),
    ("expect menu bar asked for", |_| {
        Ok(Step::MenuBar(MenuBarStep::ExpectAskedFor(true)))
    }),
    ("expect menu bar not asked for", |_| {
        Ok(Step::MenuBar(MenuBarStep::ExpectAskedFor(false)))
    }),
];

fn read_expect_items(values: &mut Values, enabled: bool) -> Result<Step, String> {
    let labels = separated_by_commas(values, quoted)?;
    Ok(Step::MenuBar(MenuBarStep::ExpectItems { labels, enabled }))
}

fn read_expect_menu(values: &mut Values) -> Result<Step, String> {
    let title = quoted(values)?;
    values.exactly("holds")?;
    let entries = separated_by_commas(values, read_entry)?;
    Ok(Step::MenuBar(MenuBarStep::ExpectMenu(MenuBarMenu {
        title,
        entries,
    })))
}

fn separated_by_commas<T>(
    values: &mut Values,
    read: impl Fn(&mut Values) -> Result<T, String>,
) -> Result<Vec<T>, String> {
    let mut listed = vec![read(values)?];
    while values.next_is(",") {
        values.exactly(",")?;
        listed.push(read(values)?);
    }
    Ok(listed)
}

fn read_entry(values: &mut Values) -> Result<MenuBarEntry, String> {
    if values.next_is("separator") {
        values.exactly("separator")?;
        return Ok(MenuBarEntry::Separator);
    }
    let label = quoted(values)?;
    values.exactly("key")?;
    let key = read_key(values)?;
    values.exactly("for")?;
    let action = quoted(values)?;
    let enabled = read_enabled(values)?;
    Ok(MenuBarEntry::Item(MenuBarItem {
        label,
        key,
        action,
        enabled,
    }))
}

fn read_key(values: &mut Values) -> Result<Option<MenuBarKey>, String> {
    if values.next_is("none") {
        values.exactly("none")?;
        return Ok(None);
    }
    let mut holds = |modifier: &str| {
        let held = values.next_is(modifier);
        if held {
            values.exactly(modifier)?;
        }
        Ok::<bool, String>(held)
    };
    let alt = holds("alt")?;
    let shift = holds("shift")?;
    let typed = &values.word("a key, or none")?.text;
    let mut characters = typed.chars();
    match (characters.next(), characters.next()) {
        (Some(character), None) => Ok(Some(MenuBarKey {
            character,
            shift,
            alt,
        })),
        _ => Err(format!(
            "expected one character as the key, but found \"{typed}\""
        )),
    }
}

fn read_enabled(values: &mut Values) -> Result<MenuBarItemEnabled, String> {
    if values.next_is("disabled") {
        values.exactly("disabled")?;
        return Ok(MenuBarItemEnabled::Never);
    }
    if !values.next_is("while") {
        return Ok(MenuBarItemEnabled::Always);
    }
    for word in ["while", "clipboard", "holds"] {
        values.exactly(word)?;
    }
    let mut formats = vec![quoted(values)?];
    while values.next_is("or") {
        values.exactly("or")?;
        formats.push(quoted(values)?);
    }
    Ok(MenuBarItemEnabled::WhileClipboardHolds(formats))
}

/// A menu as a script writes it, after `expect menu bar menu`.
pub fn menu_words(menu: &MenuBarMenu) -> String {
    let entries: Vec<String> = menu.entries.iter().map(entry_words).collect();
    format!("\"{}\" holds {}", menu.title, entries.join(", "))
}

fn entry_words(entry: &MenuBarEntry) -> String {
    let MenuBarEntry::Item(item) = entry else {
        return "separator".to_owned();
    };
    let key = item.key.map_or_else(
        || "none".to_owned(),
        |key| {
            let alt = if key.alt { "alt " } else { "" };
            let shift = if key.shift { "shift " } else { "" };
            format!("{alt}{shift}{}", key.character)
        },
    );
    let enabled = match &item.enabled {
        MenuBarItemEnabled::Always => String::new(),
        MenuBarItemEnabled::Never => " disabled".to_owned(),
        MenuBarItemEnabled::WhileClipboardHolds(formats) => {
            let formats: Vec<String> = formats
                .iter()
                .map(|format| format!("\"{format}\""))
                .collect();
            format!(" while clipboard holds {}", formats.join(" or "))
        }
    };
    format!(
        "\"{}\" key {key} for \"{}\"{enabled}",
        item.label, item.action
    )
}
