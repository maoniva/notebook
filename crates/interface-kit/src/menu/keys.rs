use std::time::Duration;

use host_contract::{HostTime, Key, KeyEvent, KeyState, ModifierKey, NamedKey};

use super::{Menu, MenuItem, MenuItemKey, MenuResponse, Panel, TypedToFind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MenuKey {
    Next,
    Previous,
    First,
    Last,
    Choose,
    OpenSubmenu,
    CloseSubmenu,
    Close,
    Leave,
    Find,
}

fn stops<K: MenuItemKey>(panel: &Panel<K>) -> impl DoubleEndedIterator<Item = usize> + '_ {
    panel
        .items
        .iter()
        .enumerate()
        .filter(|(_, laid_out)| laid_out.item != MenuItem::Section)
        .map(|(index, _)| index)
}

pub fn first_stop<K: MenuItemKey>(panel: &Panel<K>) -> Option<usize> {
    stops(panel).next()
}

fn menu_key(key: &KeyEvent) -> Option<MenuKey> {
    let shortcut = key.modifiers.contains(ModifierKey::Command)
        || key.modifiers.contains(ModifierKey::Control)
        || key.modifiers.contains(ModifierKey::Alt);
    if shortcut {
        return None;
    }
    match &key.key {
        Key::Named(NamedKey::ArrowDown) => Some(MenuKey::Next),
        Key::Named(NamedKey::ArrowUp) => Some(MenuKey::Previous),
        Key::Named(NamedKey::Home) => Some(MenuKey::First),
        Key::Named(NamedKey::End) => Some(MenuKey::Last),
        Key::Named(NamedKey::Enter) => Some(MenuKey::Choose),
        Key::Named(NamedKey::ArrowRight) => Some(MenuKey::OpenSubmenu),
        Key::Named(NamedKey::ArrowLeft) => Some(MenuKey::CloseSubmenu),
        Key::Named(NamedKey::Escape) => Some(MenuKey::Close),
        Key::Named(NamedKey::Tab) => Some(MenuKey::Leave),
        Key::Character(text) if text == " " => Some(MenuKey::Choose),
        Key::Character(text) if text.chars().all(char::is_alphanumeric) => Some(MenuKey::Find),
        _ => None,
    }
}

impl<K: MenuItemKey> Menu<K> {
    pub(super) fn take_key(&mut self, key: &KeyEvent, time: HostTime) -> MenuResponse<K> {
        let Some(menu_key) = menu_key(key) else {
            return MenuResponse::default();
        };
        let taken = MenuResponse {
            taken: true,
            ..MenuResponse::default()
        };
        if key.state == KeyState::Released {
            return MenuResponse {
                taken: menu_key != MenuKey::Leave,
                ..MenuResponse::default()
            };
        }
        let top = self.top_panel();
        match menu_key {
            MenuKey::Next | MenuKey::Previous | MenuKey::First | MenuKey::Last => {
                self.move_highlight(top, menu_key);
            }
            MenuKey::Choose => return self.choose_highlighted(),
            MenuKey::OpenSubmenu => {
                if top == 0
                    && let Some(item) = self.panels[0].highlighted
                {
                    self.open_submenu(item, true);
                }
            }
            MenuKey::CloseSubmenu => self.close_submenu(),
            MenuKey::Close if self.submenu_is_open() => self.close_submenu(),
            MenuKey::Close => {
                return MenuResponse {
                    closed: true,
                    ..taken
                };
            }
            MenuKey::Leave => {
                return MenuResponse {
                    closed: true,
                    ..MenuResponse::default()
                };
            }
            MenuKey::Find => {
                if let Key::Character(text) = &key.key {
                    self.find_typed(top, text, time);
                }
            }
        }
        taken
    }

    fn move_highlight(&mut self, panel_index: usize, menu_key: MenuKey) {
        let panel = &self.panels[panel_index];
        let all: Vec<usize> = stops(panel).collect();
        let (Some(&first), Some(&last)) = (all.first(), all.last()) else {
            return;
        };
        let place = panel
            .highlighted
            .and_then(|highlighted| all.iter().position(|&stop| stop == highlighted));
        let to = match (menu_key, place) {
            (MenuKey::First, _) | (_, None)
                if menu_key != MenuKey::Previous && menu_key != MenuKey::Last =>
            {
                first
            }
            (MenuKey::Last, _) | (_, None) => last,
            (MenuKey::Next, Some(place)) => all.get(place + 1).copied().unwrap_or(first),
            (_, Some(place)) => place.checked_sub(1).map_or(last, |previous| all[previous]),
        };
        self.highlight(panel_index, to);
    }

    pub(super) fn highlight(&mut self, panel_index: usize, item: usize) {
        if panel_index == 0 && self.submenu_is_open() && self.panels[1].opened_from != Some(item) {
            self.close_submenu();
        }
        self.panels[panel_index].highlighted = Some(item);
    }

    fn choose_highlighted(&mut self) -> MenuResponse<K> {
        let top = self.top_panel();
        let taken = MenuResponse {
            taken: true,
            ..MenuResponse::default()
        };
        let Some(item) = self.panels[top].highlighted else {
            return taken;
        };
        match &self.panels[top].items[item].item {
            MenuItem::Item {
                key, enabled: true, ..
            } => MenuResponse {
                chosen: Some(*key),
                ..taken
            },
            MenuItem::Submenu { .. } => {
                self.open_submenu(item, true);
                taken
            }
            MenuItem::Item { .. } | MenuItem::Section => taken,
        }
    }

    fn find_typed(&mut self, panel_index: usize, text: &str, time: HostTime) {
        let window = Duration::from_millis(u64::from(self.theme.type_to_find_millis));
        let lower = text.to_lowercase();
        let (typed, from_highlighted) = match self.typed.take() {
            Some(before) if time.0.saturating_sub(before.at.0) <= window => {
                let repeated = before
                    .text
                    .chars()
                    .all(|letter| lower.chars().all(|typed| typed == letter));
                if repeated {
                    (lower, false)
                } else {
                    (before.text + &lower, true)
                }
            }
            _ => (lower, false),
        };
        let panel = &self.panels[panel_index];
        let count = panel.items.len();
        let start = match (panel.highlighted, from_highlighted) {
            (Some(highlighted), true) => highlighted,
            (Some(highlighted), false) => highlighted + 1,
            (None, _) => 0,
        };
        let found = (0..count)
            .map(|step| (start + step) % count)
            .find(|&index| {
                panel.items[index]
                    .item
                    .label()
                    .is_some_and(|label| label.to_lowercase().starts_with(&typed))
            });
        self.typed = Some(TypedToFind {
            text: typed,
            at: time,
        });
        if let Some(found) = found {
            self.highlight(panel_index, found);
        }
    }
}
