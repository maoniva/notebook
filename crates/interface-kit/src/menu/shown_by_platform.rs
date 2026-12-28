use host_contract::{
    HostRequest, MenuAnchor, PlatformMenu, PlatformMenuEntry, PlatformMenuItem, RequestId,
    ServiceRequest, ServiceResult,
};

use super::{MenuFrom, MenuItem, MenuItemKey, MenuShown};

/// A menu the host's platform shows, from the view's mounting until the platform says it closed.
#[derive(Debug)]
pub enum MenuShownByPlatform<K> {
    /// Not yet asked for, with how far the theme keeps a menu from its control.
    ToAsk { shown: MenuShown<K>, gap: f32 },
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

impl<K: MenuItemKey> MenuShownByPlatform<K> {
    pub const fn is_open(&self) -> bool {
        !matches!(self, Self::Closed)
    }

    pub fn ask(&mut self, ask: &mut dyn FnMut(ServiceRequest) -> RequestId) {
        let Self::ToAsk { shown, gap } = self else {
            return;
        };
        let mut keys = Vec::new();
        let menu = PlatformMenu {
            label: shown.content.label.clone(),
            entries: platform_entries(&shown.content.items, &mut keys),
            anchor: match shown.from {
                MenuFrom::Control(rect) | MenuFrom::Text(rect) => {
                    MenuAnchor::Control { rect, gap: *gap }
                }
                MenuFrom::Point(point) => MenuAnchor::Point(point),
            },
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
    keys: &mut Vec<K>,
) -> Vec<PlatformMenuEntry> {
    items
        .iter()
        .map(|item| match item {
            MenuItem::Item {
                key,
                label,
                second_line,
                checked,
                enabled,
                destructive,
            } => {
                keys.push(*key);
                PlatformMenuEntry::Item(PlatformMenuItem {
                    label: label.clone(),
                    second_line: second_line.clone(),
                    checked: *checked,
                    enabled: *enabled,
                    destructive: *destructive,
                })
            }
            MenuItem::Submenu { label, items } => PlatformMenuEntry::Submenu {
                label: label.clone(),
                entries: platform_entries(items, keys),
            },
            MenuItem::Section => PlatformMenuEntry::Separator,
        })
        .collect()
}
