use host_contract::{
    HostRequest, HostState, MenuAnchor, Menus, PlatformMenu, PlatformMenuButton, PlatformMenuEntry,
    PlatformMenuItem, ServiceRequest, ServiceResult,
};

use super::{MenuEvents, MenuFrom, MenuItem, MenuItemKey, MenuShown};
use crate::over_everything::{OnceClosed, ShownByPlatform, UntilClosed};
use crate::theme::Theme;

/// The menu `shown` as the platform of a host in `state` shows it, sending `events` once it closed.
pub fn platform_menu<K: MenuItemKey + 'static, A: 'static>(
    shown: &MenuShown<K>,
    events: MenuEvents<K, A>,
    state: &HostState,
) -> ShownByPlatform<A> {
    let mut keys = Vec::new();
    let menu = PlatformMenu {
        label: shown.content.label.clone(),
        entries: platform_entries(&shown.content.items, state.abilities.menus, &mut keys),
        anchor: platform_anchor(shown.from, f32::from(Theme::for_host(state).sizes.menu_gap)),
    };
    ShownByPlatform {
        service: ServiceRequest::ShowMenu(menu),
        until_closed: UntilClosed {
            close: HostRequest::CloseMenu,
            field_checked: None,
            once_closed: Box::new(move |result| OnceClosed {
                actions: chosen_among(&keys, result)
                    .map(events.chosen)
                    .into_iter()
                    .chain([(events.closed)()])
                    .collect(),
                shown_again_by: None,
            }),
        },
    }
}

fn chosen_among<K: MenuItemKey>(
    keys_in_the_order_the_reply_counts: &[K],
    result: &ServiceResult,
) -> Option<K> {
    match result {
        ServiceResult::MenuClosed { chosen } => {
            chosen.and_then(|place| keys_in_the_order_the_reply_counts.get(place).copied())
        }
        _ => None,
    }
}

const fn platform_anchor(from: MenuFrom, gap: f32) -> MenuAnchor {
    match from {
        MenuFrom::Control(rect) => MenuAnchor::Control { rect, gap },
        MenuFrom::Point(point) => MenuAnchor::Point(point),
        MenuFrom::PointOverText(point) | MenuFrom::PointOverWord { point, .. } => {
            MenuAnchor::PointOverText(point)
        }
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
