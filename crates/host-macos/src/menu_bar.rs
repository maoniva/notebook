use host_contract::{MenuBarEntry, MenuBarItem, MenuBarKey, MenuBarMenu};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{MainThreadMarker, MainThreadOnly, sel};
use objc2_app_kit::{NSApplication, NSEventModifierFlags, NSMenu, NSMenuItem};
use objc2_foundation::NSString;

/// Shows the app's menus in the menu bar after the application's own menu, in place of those shown there before.
///
/// Menus that hold the same entries as those shown are changed in place, so that a menu the person has open stays, as
/// do the items `AppKit` adds to a menu titled Edit. Each item sends `menuBarItemChosen:` to `target`, with the item,
/// whose represented object is its action's name, and `AppKit` asks `target` whether it is enabled, through
/// `validateMenuItem:`, as its menu opens and as its key arrives.
///
/// # Safety
///
/// `target` must answer `menuBarItemChosen:` and `validateMenuItem:` with one argument, the item, on the main thread,
/// and outlive the menus.
pub unsafe fn show_app_menus(mtm: MainThreadMarker, menus: &[MenuBarMenu], target: &AnyObject) {
    let application = NSApplication::sharedApplication(mtm);
    let menu_bar = application.mainMenu().unwrap_or_else(|| {
        let menu_bar = NSMenu::new(mtm);
        menu_bar.addItem(&NSMenuItem::new(mtm));
        application.setMainMenu(Some(&menu_bar));
        menu_bar
    });
    if change_in_place(&menu_bar, menus) {
        return;
    }
    while menu_bar.numberOfItems() > 1 {
        menu_bar.removeItemAtIndex(menu_bar.numberOfItems() - 1);
    }
    for menu in menus {
        let menu_item = NSMenuItem::new(mtm);
        let submenu = NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str(&menu.title));
        for entry in &menu.entries {
            let made = match entry {
                // SAFETY: the target answers both selectors and outlives the menus, as the caller promises.
                MenuBarEntry::Item(item) => unsafe { new_item(mtm, item, target) },
                MenuBarEntry::Separator => NSMenuItem::separatorItem(mtm),
            };
            submenu.addItem(&made);
        }
        menu_item.setSubmenu(Some(&submenu));
        menu_bar.addItem(&menu_item);
    }
}

unsafe fn new_item(
    mtm: MainThreadMarker,
    item: &MenuBarItem,
    target: &AnyObject,
) -> Retained<NSMenuItem> {
    let made = NSMenuItem::new(mtm);
    // SAFETY: the target answers the selector with the item as its one argument, as the caller promises.
    unsafe { made.setAction(Some(sel!(menuBarItemChosen:))) };
    // SAFETY: the target outlives the menu, as the caller promises.
    unsafe { made.setTarget(Some(target)) };
    let action: Retained<AnyObject> = NSString::from_str(&item.action).into();
    // SAFETY: the represented object is an immutable string, which the item retains.
    unsafe { made.setRepresentedObject(Some(&action)) };
    show_label_and_key(&made, item);
    made
}

fn change_in_place(menu_bar: &NSMenu, menus: &[MenuBarMenu]) -> bool {
    let shown: Vec<Retained<NSMenu>> = (1..menu_bar.numberOfItems())
        .filter_map(|place| menu_bar.itemAtIndex(place)?.submenu())
        .collect();
    let holds_the_same = shown.len() == menus.len()
        && shown
            .iter()
            .zip(menus)
            .all(|(shown, menu)| shows_the_entries_of(shown, menu));
    if holds_the_same {
        for (shown, menu) in shown.iter().zip(menus) {
            for (shown_item, entry) in items_of(shown).iter().zip(&menu.entries) {
                if let MenuBarEntry::Item(item) = entry {
                    show_label_and_key(shown_item, item);
                }
            }
        }
    }
    holds_the_same
}

fn shows_the_entries_of(shown: &NSMenu, menu: &MenuBarMenu) -> bool {
    let items = items_of(shown);
    let (Some(of_the_app), Some(added_by_appkit)) = (
        items.get(..menu.entries.len()),
        items.get(menu.entries.len()..),
    ) else {
        return false;
    };
    shown.title().to_string() == menu.title
        && added_by_appkit.iter().all(|item| action_of(item).is_none())
        && of_the_app
            .iter()
            .zip(&menu.entries)
            .all(|(shown_item, entry)| match entry {
                MenuBarEntry::Item(item) => action_of(shown_item).as_ref() == Some(&item.action),
                MenuBarEntry::Separator => shown_item.isSeparatorItem(),
            })
}

fn items_of(menu: &NSMenu) -> Vec<Retained<NSMenuItem>> {
    (0..menu.numberOfItems())
        .filter_map(|place| menu.itemAtIndex(place))
        .collect()
}

fn show_label_and_key(shown: &NSMenuItem, item: &MenuBarItem) {
    shown.setTitle(&NSString::from_str(&item.label));
    let character = item.key.map(key_equivalent_of);
    shown.setKeyEquivalent(&NSString::from_str(&character.unwrap_or_default()));
    shown.setKeyEquivalentModifierMask(
        item.key
            .map_or(NSEventModifierFlags::Command, modifier_mask_of),
    );
}

fn key_equivalent_of(key: MenuBarKey) -> String {
    if key.shift {
        key.character.to_uppercase().to_string()
    } else {
        key.character.to_string()
    }
}

fn modifier_mask_of(key: MenuBarKey) -> NSEventModifierFlags {
    let mut held = NSEventModifierFlags::Command;
    if key.shift {
        held |= NSEventModifierFlags::Shift;
    }
    if key.alt {
        held |= NSEventModifierFlags::Option;
    }
    held
}

/// The name of the action an item of the app's menus names, as [`show_app_menus`] gave it.
pub fn action_of(item: &NSMenuItem) -> Option<String> {
    let action = item.representedObject()?;
    let action = action.downcast::<NSString>().ok()?;
    Some(action.to_string())
}
