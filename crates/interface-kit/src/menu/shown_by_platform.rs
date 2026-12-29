use host_contract::{
    HostRequest, MenuAnchor, Menus, PlatformMenu, PlatformMenuButton, PlatformMenuEntry,
    PlatformMenuItem, RequestId, ServiceRequest, ServiceResult,
};

use super::{MenuContent, MenuFrom, MenuItem, MenuItemKey};

/// A menu the host's platform shows, from the view's mounting until the platform says it closed.
#[derive(Debug)]
pub enum MenuShownByPlatform<K> {
    /// Not yet asked for.
    ToAsk {
        content: MenuContent<K>,
        menus: Menus,
        anchor: MenuAnchor,
    },
    /// Asked for with this id, with the key of each item in the order the reply counts them.
    Asked { id: RequestId, keys: Vec<K> },
    /// Closed, or told to close.
    Closed,
}

/// What the platform said when a menu closed: the key of the item chosen, or none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClosedMenu<K> {
    pub chosen: Option<K>,
}

/// Where a platform's menu opens from, with `gap` between a control and its menu, or `None` for a menu from text, which
/// is the kit's on every host.
pub const fn platform_anchor(from: MenuFrom, gap: f32) -> Option<MenuAnchor> {
    match from {
        MenuFrom::Control(rect) => Some(MenuAnchor::Control { rect, gap }),
        MenuFrom::Point(point) => Some(MenuAnchor::Point(point)),
        MenuFrom::PointOverText(point) => Some(MenuAnchor::PointOverText(point)),
        MenuFrom::Text(_) => None,
    }
}

impl<K: MenuItemKey> MenuShownByPlatform<K> {
    pub const fn is_open(&self) -> bool {
        !matches!(self, Self::Closed)
    }

    pub fn ask(&mut self, ask: &mut dyn FnMut(ServiceRequest) -> RequestId) {
        let Self::ToAsk {
            content,
            menus,
            anchor,
        } = self
        else {
            return;
        };
        let mut keys = Vec::new();
        let menu = PlatformMenu {
            label: content.label.clone(),
            entries: platform_entries(&content.items, *menus, &mut keys),
            anchor: *anchor,
        };
        *self = Self::Asked {
            id: ask(ServiceRequest::ShowMenu(menu)),
            keys,
        };
    }

    pub fn close_unanswered(&mut self, requests: &mut Vec<HostRequest>) {
        if let Self::Asked { id, .. } = self {
            requests.push(HostRequest::CloseMenu(*id));
        }
        *self = Self::Closed;
    }

    /// Takes the reply to the menu it asked for, and gives how it closed, or `None` when `id` is not that menu's.
    pub fn closed_by_reply(
        &mut self,
        id: RequestId,
        result: &ServiceResult,
    ) -> Option<ClosedMenu<K>> {
        let Self::Asked { id: asked, keys } = self else {
            return None;
        };
        if *asked != id {
            return None;
        }
        let chosen = match result {
            ServiceResult::MenuClosed { chosen } => chosen.and_then(|place| keys.get(place)),
            _ => None,
        }
        .copied();
        *self = Self::Closed;
        Some(ClosedMenu { chosen })
    }
}

fn platform_entries<K: MenuItemKey>(
    items: &[MenuItem<K>],
    menus: Menus,
    keys: &mut Vec<K>,
) -> Vec<PlatformMenuEntry> {
    let mut entries = Vec::new();
    for item in items {
        match item {
            MenuItem::Item {
                key,
                label,
                second_line,
                picture,
                button,
                checked,
                enabled,
                destructive,
            } => {
                let button = button.as_ref().filter(|_| menus.have_button_rows());
                if button.is_none() && !item.is_in_a_list() {
                    continue;
                }
                keys.push(*key);
                let item = PlatformMenuItem {
                    label: label.clone(),
                    second_line: second_line.clone(),
                    picture: *picture,
                    checked: *checked,
                    enabled: *enabled,
                    destructive: *destructive
                        || button.is_some_and(|button| button.destructive_in_a_row),
                };
                match button {
                    Some(button) => push_in_row(
                        &mut entries,
                        PlatformMenuButton {
                            item,
                            short_label: button.short_label.clone(),
                        },
                    ),
                    None => entries.push(PlatformMenuEntry::Item(item)),
                }
            }
            MenuItem::Submenu { label, items } => entries.push(PlatformMenuEntry::Submenu {
                label: label.clone(),
                entries: platform_entries(items, menus, keys),
            }),
            MenuItem::Section => entries.push(PlatformMenuEntry::Separator),
        }
    }
    entries
}

fn push_in_row(entries: &mut Vec<PlatformMenuEntry>, button: PlatformMenuButton) {
    if let Some(PlatformMenuEntry::ButtonRow(row)) = entries.last_mut() {
        row.push(button);
    } else {
        entries.push(PlatformMenuEntry::ButtonRow(vec![button]));
    }
}
